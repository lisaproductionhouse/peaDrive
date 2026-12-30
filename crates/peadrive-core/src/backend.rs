//! Chạy lõi trên một runtime Tokio riêng, để giao diện GPUI (executor riêng, không phải Tokio) gọi được.
//!
//! ```ignore
//! let backend = Arc::new(Backend::start(env!("CARGO_PKG_VERSION"))?);
//! // Hàm async của `Service`: chạy trên runtime của lõi, chờ được từ executor bất kỳ.
//! let task = backend.call(|s| async move { s.list_drive(Location::My, "", None).await });
//! cx.spawn(async move |view, cx| { let items = task.await; /* … */ }).detach();
//! // Hàm đồng bộ gọi thẳng, từ luồng nào cũng được.
//! backend.service().pause_all()?;
//! ```

use std::future::Future;
use std::sync::Arc;

use tokio::runtime::{Builder, Runtime};

use crate::auth::{open_in_browser, Auth, Endpoints, KeyringStore};
use crate::config::{version_api, APP_SLUG, UPDATE_URL};
use crate::drive::ClientPool;
use crate::engine::Manager;
use crate::error::Error;
use crate::service::{load_oauth, load_settings, Result, Service, ServiceConfig, ServiceError};
use crate::{paths, util};

pub struct Backend {
    runtime: Runtime,
    service: Arc<Service>,
}

impl Backend {
    /// Khởi động như vỏ Tauri cũ: thư mục dữ liệu, tài khoản trong keychain, khôi phục hàng đợi, kiểm tra phiên bản.
    pub fn start(version: &str) -> crate::Result<Self> {
        let data_dir = paths::data_dir().ok_or_else(|| Error::other("không xác định được thư mục dữ liệu ứng dụng"))?;
        std::fs::create_dir_all(&data_dir)?;
        let version = version.to_string();
        Self::build(move || {
            // Nhiều tài khoản Google: danh sách ở accounts.json, token từng tài khoản trong keychain của hệ điều hành.
            let auth = Auth::open(load_oauth(), Arc::new(KeyringStore::new()), Some(data_dir.join("accounts.json")), Endpoints::default())?;
            let pool = ClientPool::new(auth.clone());
            let manager = Manager::new(pool.clone(), data_dir.clone(), load_settings(&data_dir));
            Service::new(
                auth,
                pool,
                manager,
                ServiceConfig {
                    data_dir,
                    default_dir: paths::default_download_dir(),
                    places: paths::places(),
                    version,
                    opener: Arc::new(open_in_browser),
                    reveal: Arc::new(util::reveal_in_file_manager),
                    version_api: version_api(),
                    app_slug: APP_SLUG.to_string(),
                    update_url: UPDATE_URL.to_string(),
                },
            )
        })
    }

    /// Tạo runtime rồi dựng dịch vụ BÊN TRONG runtime đó (`Manager` và `Service` cần Tokio khi khởi tạo), sau đó hỏi
    /// ngay máy chủ phiên bản. Dùng [`Backend::start`] cho app thật; hàm này để kiểm thử với máy chủ giả.
    pub fn build(make: impl FnOnce() -> crate::Result<Arc<Service>>) -> crate::Result<Self> {
        let runtime = Builder::new_multi_thread().enable_all().thread_name("peadrive").build()?;
        let service = {
            let _guard = runtime.enter();
            make()?
        };
        let checker = service.clone();
        runtime.spawn(async move { checker.startup_check().await });
        Ok(Self { runtime, service })
    }

    pub fn service(&self) -> &Arc<Service> {
        &self.service
    }

    /// Chạy một hàm `async` của [`Service`] trên runtime của lõi. Future trả về chờ được từ bất kỳ executor nào; bỏ
    /// future thì việc đang chạy vẫn chạy tiếp.
    pub fn call<T, Fut>(&self, f: impl FnOnce(Arc<Service>) -> Fut) -> impl Future<Output = Result<T>> + Send + 'static
    where
        Fut: Future<Output = Result<T>> + Send + 'static,
        T: Send + 'static,
    {
        let task = self.runtime.spawn(f(self.service.clone()));
        async move { task.await.unwrap_or_else(|e| Err(ServiceError::Message(format!("tác vụ nền gặp lỗi: {e}")))) }
    }

    /// Gọi khi thoát app: tạm dừng mọi tác vụ, lưu manifest và `jobs.json`. CHẶN luồng gọi tối đa ~5 giây.
    ///
    /// Với GPUI: gọi ngay trong thân callback `on_app_quit` (đừng trả future cho GPUI chờ: GPUI chỉ chờ 200 ms).
    /// Không được gọi từ bên trong runtime Tokio.
    pub fn shutdown(&self) {
        self.runtime.block_on(self.service.shutdown());
    }
}
