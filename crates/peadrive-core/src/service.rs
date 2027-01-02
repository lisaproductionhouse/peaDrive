//! Mặt cắt nghiệp vụ mà giao diện gọi trực tiếp (không còn lớp "HTTP giả" `/api/*` của bản Tauri).
//!
//! * Đầu vào / đầu ra là kiểu Rust; lỗi là [`ServiceError`] mang thông báo tiếng Việt cho người dùng.
//! * **Đa tài khoản:** `switch_account` là tức thì; tác vụ gắn với tài khoản tạo ra nó.
//! * **Link Mode:** `open_link` phân giải link (kèm `my_drive` nếu link nằm trong Drive của tôi) rồi
//!   `list_drive(Location::Link, …)`.
//! * **Kiểm tra phiên bản:** nếu máy chủ báo `force_update` thì mọi hàm (trừ `status`, `check_update` và mở đúng trang cập
//!   nhật) trả [`ServiceError::Outdated`] và các tác vụ bị tạm dừng — việc chặn không phụ thuộc vào giao diện.
//! * Giao diện không chạy trên Tokio (GPUI) gọi các hàm qua [`crate::backend::Backend`].

use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::auth::{AccountInfo, AccountList, Auth};
use crate::config::{load_json, save_json, OAuthConfig, Settings};
use crate::drive::model::{export_target, About, FolderNode};
use crate::drive::{ClientPool, DriveClient, DriveFile, DriveRef};
use crate::engine::{
    EnqueueResult, Manager, QueueView, SessionInfo, SmartRequest, SmartStarted, UploadRequest, UploadStarted, WatchInfo,
};
use crate::error::Error;
use crate::local::{self, LocalListing};
use crate::update::{self, VersionStatus};

/// Mở URL bằng trình duyệt mặc định của hệ điều hành.
pub type Opener = Arc<dyn Fn(&str) -> crate::Result<()> + Send + Sync>;
/// Mở Explorer / Finder và chọn sẵn một file.
pub type Reveal = Arc<dyn Fn(&Path) -> std::io::Result<()> + Send + Sync>;

pub const OUTDATED_MSG: &str = "Phiên bản ứng dụng của bạn đã cũ. Vui lòng cập nhật lên phiên bản mới nhất để tiếp tục sử dụng.";
pub const OAUTH_CONFIG_MSG: &str = "Bản cài đặt này chưa được nhúng Google OAuth Client ID. Hãy liên hệ nhà phát triển.";

/// Lỗi trả cho giao diện. `to_string()` là câu hiển thị được ngay (toast / hộp thoại).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    /// Phiên bản bị máy chủ yêu cầu cập nhật bắt buộc → giao diện hiện lớp chặn.
    Outdated,
    /// Bản build thiếu Google OAuth Client ID.
    OAuthNotConfigured,
    /// Chưa đăng nhập / phiên hết hạn → giao diện nên nạp lại [`Service::status`].
    SignedOut(String),
    Message(String),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outdated => f.write_str(OUTDATED_MSG),
            Self::OAuthNotConfigured => f.write_str(OAUTH_CONFIG_MSG),
            Self::SignedOut(m) | Self::Message(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ServiceError {}

impl From<Error> for ServiceError {
    fn from(e: Error) -> Self {
        match e {
            Error::NotSignedIn | Error::Auth(_) => Self::SignedOut(e.to_string()),
            e => Self::Message(e.to_string()),
        }
    }
}

pub type Result<T, E = ServiceError> = std::result::Result<T, E>;

fn msg(m: impl Into<String>) -> ServiceError {
    ServiceError::Message(m.into())
}

pub struct ServiceConfig {
    /// Thư mục dữ liệu ứng dụng (settings.json, jobs.json, accounts.json).
    pub data_dir: PathBuf,
    /// Thư mục tải mặc định (Downloads).
    pub default_dir: PathBuf,
    /// "Nơi thường dùng" ở trang Máy tính: (tên hiển thị, đường dẫn).
    pub places: Vec<(String, PathBuf)>,
    /// Phiên bản app đang chạy, vd. `0.0.1` (gửi lên máy chủ kiểm tra phiên bản).
    pub version: String,
    pub opener: Opener,
    pub reveal: Reveal,
    /// URL `check_version.php` trên máy chủ của bạn.
    pub version_api: String,
    /// Slug app trong `app_config.json`, vd. `peadrive`.
    pub app_slug: String,
    /// Liên kết tải thẳng bản mới (nút "Cập nhật ngay" / "Tải về").
    pub update_url: String,
}

// ───────────────────────── kiểu trả về ─────────────────────────

/// "Sẵn sàng" cho chấm trạng thái ở thanh dưới: đã đăng nhập Google Drive VÀ liên lạc được với Google.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    NotSignedIn,
    Offline,
}

#[derive(Debug, Clone)]
pub struct Status {
    pub version: String,
    pub oauth_configured: bool,
    pub accounts: Vec<AccountInfo>,
    /// ID tài khoản đang dùng; `None` = chưa kết nối.
    pub active: Option<String>,
    pub blocked: bool,
    pub update_url: String,
    pub readiness: Readiness,
}

impl Status {
    pub fn connected(&self) -> bool {
        self.active.is_some()
    }

    pub fn account(&self) -> Option<&AccountInfo> {
        let id = self.active.as_deref()?;
        self.accounts.iter().find(|a| a.id == id)
    }
}

#[derive(Debug, Clone)]
pub enum SwitchOutcome {
    Switched(AccountInfo),
    /// Phiên của tài khoản đó đã mất: giao diện mở đăng nhập lại.
    ReloginRequired,
}

/// Vị trí ở thanh bên của khung Drive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Location {
    #[default]
    My,
    Shared,
    Starred,
    Trash,
    /// "Bộ nhớ": file của tôi, lớn nhất trước.
    Storage,
    /// Bộ nhớ dùng chung (Shared Drive). Lõi hỗ trợ nhưng giao diện chủ ý không hiện.
    SharedDrives,
    /// Nội dung của một link đã dán (Link Mode).
    Link,
}

impl Location {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::My => "my",
            Self::Shared => "shared",
            Self::Starred => "starred",
            Self::Trash => "trash",
            Self::Storage => "storage",
            Self::SharedDrives => "team",
            Self::Link => "link",
        }
    }
}

/// Một dòng của khung Drive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriveEntry {
    pub id: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified_time: Option<String>,
    pub is_google_doc: bool,
    /// Đuôi file khi tải file Google (docx/xlsx/pptx/pdf); `None` = không phải file Google, hoặc loại không xuất được.
    pub export_ext: Option<&'static str>,
    /// `false` khi chủ file tắt quyền tải xuống.
    pub can_download: bool,
    pub web_view_link: Option<String>,
    pub resource_key: Option<String>,
    /// Sửa / xoá / chia sẻ được không (quyền `drive.file`: chỉ mục do peaDrive tạo).
    pub can_modify: bool,
    /// `None` = Drive không báo (vd. mục trong Shared Drive).
    pub owned_by_me: Option<bool>,
    /// "Tên (email)" của chủ sở hữu.
    pub owner: Option<String>,
}

impl DriveEntry {
    /// Chọn tải về được không: file Google chỉ tải được nếu xuất được sang Office / PDF.
    pub fn downloadable(&self) -> bool {
        self.can_download && (!self.is_google_doc || self.export_ext.is_some())
    }

    fn from_file(f: &DriveFile, can_modify: bool) -> Self {
        Self {
            id: f.id.clone(),
            name: f.name.clone(),
            is_dir: f.is_folder(),
            size: f.size.unwrap_or(0),
            modified_time: f.modified_time.clone(),
            is_google_doc: f.is_google_doc(),
            export_ext: export_target(&f.mime_type).map(|(_, ext)| ext),
            can_download: f.can_download(),
            web_view_link: f.web_view_link.clone(),
            resource_key: f.resource_key.clone(),
            can_modify,
            owned_by_me: f.owned_by_me,
            owner: f.owner_label(),
        }
    }
}

/// Một mắt xích của thanh đường dẫn (breadcrumb) Drive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Crumb {
    pub id: String,
    pub name: String,
    /// Link cũ cần kèm resourcekey của thư mục đang mở.
    pub resource_key: Option<String>,
}

/// Vị trí của một link nằm trong "Drive của tôi" của tài khoản đang dùng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyDriveSpot {
    pub crumbs: Vec<Crumb>,
    /// Link tới một tệp: chọn tệp này sau khi mở thư mục chứa.
    pub select: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LinkTarget {
    pub entry: DriveEntry,
    /// Có → mở thẳng trong Drive của tôi; không → Link Mode.
    pub my_drive: Option<MyDriveSpot>,
}

/// Mục cần tải (kèm resourcekey khi đến từ link cũ).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadRequest {
    pub id: String,
    pub resource_key: Option<String>,
}

impl From<&DriveEntry> for DownloadRequest {
    fn from(e: &DriveEntry) -> Self {
        Self { id: e.id.clone(), resource_key: e.resource_key.clone() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enqueued {
    pub added: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDownload {
    pub name: String,
    pub is_dir: bool,
    pub dest_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub available: bool,
    pub force: bool,
    /// Bản mới nhất; `None` = không liên lạc được máy chủ.
    pub version: Option<String>,
    /// vd. `v0.0.1`
    pub current: String,
    pub min_required: Option<String>,
    /// `force_update` | `update_available` | `up_to_date` | `unknown`
    pub status: String,
    pub url: String,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct QueueSnapshot {
    pub queue: QueueView,
    /// Gửi kèm vì giao diện hỏi hàng đợi mỗi 0,5 giây: chấm trạng thái đổi màu gần như tức thì.
    pub readiness: Readiness,
}

#[derive(Debug, Clone)]
pub struct SettingsView {
    pub settings: Settings,
    pub data_dir: PathBuf,
}

/// Trả lời hộp thoại "Tiếp tục phiên làm việc trước?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAction {
    Resume,
    Discard,
    Later,
}

/// Kết quả của một lần đăng nhập. `None` = đã bị một lần đăng nhập mới hơn thay thế.
#[derive(Debug)]
pub struct LoginTask(oneshot::Receiver<Result<AccountInfo>>);

impl Future for LoginTask {
    type Output = Option<Result<AccountInfo>>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(cx).map(|r| r.ok())
    }
}

// ───────────────────────── dịch vụ ─────────────────────────

/// OAuth client của app: khoá cứng lúc build từ `.env.public` / `.env.personal` (xem `build.rs`), không đọc từ file
/// (`oauth.json` cũ nếu còn thì bị bỏ qua), biến môi trường hay Cài đặt lúc chạy.
pub fn load_oauth() -> OAuthConfig {
    OAuthConfig::builtin()
}

pub fn load_settings(dir: &Path) -> Settings {
    load_json(&dir.join("settings.json")).unwrap_or_default()
}

/// ID Drive chỉ gồm chữ, số, `-`, `_` (hoặc `root`). Chặn mọi thứ có thể chen vào đường dẫn URL.
fn check_id(id: &str) -> Result<&str> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Ok(id)
    } else {
        Err(msg(format!("ID không hợp lệ: {id}")))
    }
}

/// resourcekey của link Drive cũ, vd. `0-AbC_d`.
fn check_rk(k: &str) -> Result<&str> {
    if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Ok(k)
    } else {
        Err(msg("resourcekey không hợp lệ"))
    }
}

fn check_job_id(id: &str) -> Result<u64> {
    id.parse().map_err(|_| msg("ID tác vụ không hợp lệ"))
}

/// Thư mục đích trên Drive: rỗng = gốc.
fn drive_folder(id: &str) -> Result<&str> {
    if id.is_empty() {
        Ok("root")
    } else {
        check_id(id)
    }
}

/// peaDrive sửa/xoá/chia sẻ được mục này không. Toàn quyền (`write_all`): luôn được. Còn lại (`drive.file`): chỉ mục do app tạo;
/// shortcut thì không, vì thao tác sẽ rơi vào file đích (xem `resolved_shortcut`) vốn không do app tạo.
fn can_modify(f: &DriveFile, write_all: bool) -> bool {
    write_all || (!f.is_shortcut() && f.app_may_write())
}

pub struct Service {
    auth: Arc<Auth>,
    pool: Arc<ClientPool>,
    manager: Manager,
    cfg: ServiceConfig,
    rt: Handle,
    login: Mutex<Option<JoinHandle<()>>>,
    http: reqwest::Client,
    update: tokio::sync::Mutex<Option<VersionStatus>>,
    blocked: AtomicBool,
}

impl Service {
    /// Phải gọi trong ngữ cảnh Tokio runtime (giữ lại handle để `login` chạy nền).
    pub fn new(auth: Arc<Auth>, pool: Arc<ClientPool>, manager: Manager, cfg: ServiceConfig) -> crate::Result<Arc<Self>> {
        Ok(Arc::new(Self {
            auth,
            pool,
            manager,
            cfg,
            rt: Handle::current(),
            login: Mutex::new(None),
            http: update::http_client()?,
            update: tokio::sync::Mutex::new(None),
            blocked: AtomicBool::new(false),
        }))
    }

    pub fn manager(&self) -> &Manager {
        &self.manager
    }

    pub fn is_blocked(&self) -> bool {
        self.blocked.load(Ordering::SeqCst)
    }

    /// Bị chặn do phiên bản quá cũ: chỉ còn trạng thái, kiểm tra cập nhật và mở đúng trang cập nhật.
    fn gate(&self) -> Result<()> {
        if self.is_blocked() {
            Err(ServiceError::Outdated)
        } else {
            Ok(())
        }
    }

    // ───────── phiên bản ─────────

    /// Gọi ngay khi app khởi động: hỏi máy chủ phiên bản; nếu bắt buộc cập nhật thì chặn app.
    pub async fn startup_check(&self) {
        let _ = self.version_status(false).await;
    }

    /// `None` = không liên lạc được máy chủ (không chặn app: chỉ chặn khi máy chủ nói rõ là phiên bản đã cũ).
    async fn version_status(&self, refresh: bool) -> Option<VersionStatus> {
        let mut cache = self.update.lock().await;
        if !refresh {
            if let Some(v) = cache.as_ref() {
                return Some(v.clone());
            }
        }
        match update::check(&self.http, &self.cfg.version_api, &self.cfg.app_slug, &self.cfg.version).await {
            Ok(v) => {
                *cache = Some(v.clone());
                if v.force_update {
                    self.block();
                }
                Some(v)
            }
            Err(e) => {
                tracing::warn!("không kiểm tra được phiên bản: {e}");
                None
            }
        }
    }

    fn block(&self) {
        if !self.blocked.swap(true, Ordering::SeqCst) {
            self.manager.pause_all();
        }
    }

    /// Luôn gọi được, kể cả khi app đang bị chặn.
    pub async fn check_update(&self, refresh: bool) -> Result<UpdateInfo> {
        let current = format!("v{}", self.cfg.version);
        let url = self.cfg.update_url.clone();
        Ok(match self.version_status(refresh).await {
            Some(v) => UpdateInfo {
                available: v.update_available || v.force_update,
                force: v.force_update,
                version: Some(v.latest),
                current,
                min_required: Some(v.min_required),
                status: v.status,
                url,
                notes: String::new(),
            },
            None => UpdateInfo {
                available: false,
                force: false,
                version: None,
                current,
                min_required: None,
                status: "unknown".into(),
                url,
                notes: String::new(),
            },
        })
    }

    /// Mở liên kết `https` bằng trình duyệt mặc định. Khi bị chặn chỉ mở được đúng trang cập nhật.
    pub fn open_url(&self, url: &str) -> Result<()> {
        if url != self.cfg.update_url {
            self.gate()?;
        }
        if !url.starts_with("https://") {
            return Err(msg("Chỉ mở được liên kết https"));
        }
        Ok((self.cfg.opener)(url)?)
    }

    // ───────── trạng thái & tài khoản ─────────

    /// Luôn gọi được, kể cả khi app đang bị chặn.
    pub async fn status(&self) -> Result<Status> {
        let list = self.auth.accounts().await;
        Ok(Status {
            version: self.cfg.version.clone(),
            oauth_configured: self.auth.config().is_configured(),
            accounts: list.accounts,
            active: list.active,
            blocked: self.is_blocked(),
            update_url: self.cfg.update_url.clone(),
            readiness: self.readiness().await,
        })
    }

    async fn readiness(&self) -> Readiness {
        match self.pool.active().await {
            Ok((_, client)) if client.reachable().await => Readiness::Ready,
            Ok(_) => Readiness::Offline,
            Err(_) => Readiness::NotSignedIn,
        }
    }

    pub async fn accounts(&self) -> Result<AccountList> {
        self.gate()?;
        Ok(self.auth.accounts().await)
    }

    pub async fn switch_account(&self, id: &str) -> Result<SwitchOutcome> {
        self.gate()?;
        match self.auth.switch(id).await {
            Ok(info) => Ok(SwitchOutcome::Switched(info)),
            Err(Error::NotSignedIn) => Ok(SwitchOutcome::ReloginRequired),
            Err(e) => Err(e.into()),
        }
    }

    /// Gỡ một tài khoản (`None` = tài khoản đang dùng). Tác vụ của nó được tạm dừng; nếu còn tài khoản khác thì chuyển
    /// sang tài khoản đó.
    pub async fn remove_account(&self, id: Option<&str>) -> Result<AccountList> {
        self.gate()?;
        let id = match id {
            Some(id) if !id.is_empty() => id.to_string(),
            _ => self.auth.active_id().await.ok_or_else(|| msg("Chưa đăng nhập tài khoản nào"))?,
        };
        self.manager.pause_account(&id);
        let list = self.auth.remove(&id).await?;
        self.pool.forget(&id);
        Ok(list)
    }

    /// MỞ trình duyệt và trả về ngay; `await` kết quả để biết khi nào xong. Gọi lại lần nữa sẽ huỷ lần chờ trước.
    /// Tài khoản mới được thêm vào danh sách và trở thành tài khoản đang dùng.
    /// Huỷ lượt đăng nhập đang chờ trình duyệt (đóng cổng loopback).
    pub fn cancel_login(&self) {
        if let Some(task) = self.login.lock().unwrap().take() {
            task.abort();
        }
    }

    pub fn login(&self) -> Result<LoginTask> {
        self.gate()?;
        if !self.auth.config().is_configured() {
            return Err(ServiceError::OAuthNotConfigured);
        }
        let mut current = self.login.lock().unwrap();
        if let Some(t) = current.take() {
            t.abort(); // đóng socket loopback của lần chờ trước
        }
        let (tx, rx) = oneshot::channel();
        let (auth, opener) = (self.auth.clone(), self.cfg.opener.clone());
        *current = Some(self.rt.spawn(async move {
            let result = auth.sign_in(|url| opener(url)).await.map_err(|e| msg(e.to_string()));
            let _ = tx.send(result);
        }));
        Ok(LoginTask(rx))
    }

    // ───────── Drive ─────────

    async fn client(&self) -> Result<Arc<DriveClient>> {
        Ok(self.pool.active().await?.1)
    }

    pub async fn about(&self) -> Result<About> {
        self.gate()?;
        Ok(self.client().await?.about().await?)
    }

    /// `folder_id` rỗng = gốc của `location`.
    pub async fn list_drive(&self, location: Location, folder_id: &str, resource_key: Option<&str>) -> Result<Vec<DriveEntry>> {
        self.gate()?;
        let folder = if folder_id.is_empty() { "root" } else { folder_id };
        let rk = resource_key.filter(|k| !k.is_empty()).map(check_rk).transpose()?;
        let c = self.client().await?;
        let files = c.list_location(location.as_str(), folder, rk).await?;
        let write_all = c.grants().await.write_all;
        Ok(files
            .into_iter()
            .map(|f| {
                let can = can_modify(&f, write_all);
                DriveEntry::from_file(&f.resolved_shortcut(), can)
            })
            .collect())
    }

    /// Phân giải link người dùng dán (file hoặc thư mục, kể cả link cũ có resourcekey).
    pub async fn open_link(&self, link: &str) -> Result<LinkTarget> {
        self.gate()?;
        let link = link.trim();
        if link.is_empty() {
            return Err(msg("Chưa nhập link Google Drive"));
        }
        let meta = self.manager.resolve(link).await?;
        let c = self.client().await?;
        let entry = DriveEntry::from_file(&meta, can_modify(&meta, c.grants().await.write_all));
        // Link nằm trong "Drive của tôi" của tài khoản đang dùng → báo vị trí để mở thẳng tới đó. Không xác định được (link
        // ngoài, được chia sẻ, Shared Drive, lỗi mạng…) thì bỏ qua và link xử lý như thường (Link Mode).
        let my_drive = c
            .locate_in_my_drive(&DriveRef { id: meta.id.clone(), resource_key: meta.resource_key.clone() })
            .await
            .map(|spot| MyDriveSpot {
                crumbs: spot.folders.iter().map(|(id, name)| Crumb { id: id.clone(), name: name.clone(), resource_key: None }).collect(),
                select: (!spot.is_folder).then(|| meta.id.clone()),
            });
        Ok(LinkTarget { entry, my_drive })
    }

    pub async fn mkdir(&self, name: &str, parent_id: &str) -> Result<Crumb> {
        self.gate()?;
        let name = name.trim();
        if name.is_empty() {
            return Err(msg("Tên thư mục trống"));
        }
        let parent = check_id(parent_id)?;
        let f = self.client().await?.mkdir(name, parent).await?;
        Ok(Crumb { id: f.id, name: f.name, resource_key: None })
    }

    pub async fn rename(&self, file_id: &str, name: &str) -> Result<()> {
        self.gate()?;
        let name = name.trim();
        if name.is_empty() {
            return Err(msg("Tên mới trống"));
        }
        let id = check_id(file_id)?;
        Ok(self.client().await?.rename(id, name).await?)
    }

    /// Chuyển vào thùng rác, hoặc xoá vĩnh viễn khi `permanent`. Trả về số mục.
    /// Đưa các mục ra khỏi thùng rác.
    pub async fn restore(&self, file_ids: &[String]) -> Result<usize> {
        self.gate()?;
        let c = self.client().await?;
        for id in file_ids {
            c.untrash(check_id(id)?).await?;
        }
        Ok(file_ids.len())
    }

    /// Chuỗi thư mục từ gốc "Drive của tôi" tới mục `file_id` (gồm cả nó nếu là thư mục).
    /// `None` = mục không nằm trong Drive của tôi.
    pub async fn locate(&self, file_id: &str) -> Result<Option<Vec<Crumb>>> {
        self.gate()?;
        let c = self.client().await?;
        let r = DriveRef { id: check_id(file_id)?.to_string(), resource_key: None };
        Ok(c.locate_in_my_drive(&r).await.map(|spot| {
            spot.folders.into_iter().map(|(id, name)| Crumb { id, name, resource_key: None }).collect()
        }))
    }

    /// Tạo thư mục trên máy, trả đường dẫn mới.
    pub async fn local_mkdir(&self, parent: &str, name: &str) -> Result<String> {
        self.gate()?;
        let (parent, name) = (parent.to_string(), name.to_string());
        local_task(move || local::mkdir(&parent, &name)).await
    }

    /// Đổi tên một tệp / thư mục trên máy, trả đường dẫn mới. Không ghi đè mục đã có.
    pub async fn local_rename(&self, path: &str, name: &str) -> Result<String> {
        self.gate()?;
        let (path, name) = (path.to_string(), name.to_string());
        local_task(move || local::rename(&path, &name)).await
    }

    pub async fn delete(&self, file_ids: &[String], permanent: bool) -> Result<usize> {
        self.gate()?;
        let c = self.client().await?;
        for id in file_ids {
            let id = check_id(id)?;
            if permanent {
                c.delete_file(id).await?;
            } else {
                c.trash(id).await?;
            }
        }
        Ok(file_ids.len())
    }

    /// Các thư mục ghi được (chọn đích Smart Upload), kèm đường dẫn từ gốc.
    pub async fn writable_folders(&self) -> Result<Vec<FolderChoice>> {
        self.gate()?;
        let c = self.client().await?;
        let write_all = c.grants().await.write_all;
        let root = c.get_file(&DriveRef { id: "root".into(), resource_key: None }).await?.id;
        let folders = c.list_folders(MAX_FOLDERS).await?;
        Ok(folder_paths(&folders, &root, write_all))
    }

    /// Bật chia sẻ "ai có link đều xem được" và trả về link.
    pub async fn share(&self, file_id: &str) -> Result<String> {
        self.gate()?;
        let id = check_id(file_id)?;
        Ok(self.client().await?.share_link(id).await?)
    }

    // ───────── trên máy ─────────

    /// `path` rỗng → thư mục tải mặc định; [`local::DRIVES`] → trang Máy tính.
    pub async fn list_local(&self, path: &str) -> Result<LocalListing> {
        self.gate()?;
        let (path, default_dir, places) = (path.to_string(), self.cfg.default_dir.clone(), self.cfg.places.clone());
        tokio::task::spawn_blocking(move || local::list(&path, &default_dir, &places))
            .await
            .map_err(|e| msg(format!("tác vụ nền gặp lỗi: {e}")))?
            .map_err(msg)
    }

    pub fn reveal(&self, path: &Path) -> Result<()> {
        self.gate()?;
        (self.cfg.reveal)(path).map_err(|e| msg(e.to_string()))
    }

    // ───────── truyền file ─────────

    fn dest_dir(&self, dest: &str) -> Result<PathBuf> {
        match dest.trim() {
            "" => Ok(self.cfg.default_dir.clone()),
            d if d == local::DRIVES => Err(msg("Hãy mở một thư mục trên máy làm nơi lưu")),
            d => Ok(PathBuf::from(d)),
        }
    }

    /// Toàn bộ mục bị loại (trùng, lỗi…) → báo lỗi; còn lại → báo số mục đã thêm.
    fn enqueued(r: EnqueueResult) -> Result<Enqueued> {
        if r.jobs.is_empty() && !r.warnings.is_empty() {
            return Err(msg(r.warnings.join("\n")));
        }
        Ok(Enqueued { added: r.jobs.len(), warnings: r.warnings })
    }

    pub async fn download(&self, items: &[DownloadRequest], dest_dir: &str) -> Result<Enqueued> {
        self.gate()?;
        if items.is_empty() {
            return Err(msg("Chưa chọn mục nào để tải"));
        }
        let dest = self.dest_dir(dest_dir)?;
        let mut inputs = Vec::with_capacity(items.len());
        for i in items {
            let id = check_id(&i.id)?;
            inputs.push(match i.resource_key.as_deref().filter(|k| !k.is_empty()) {
                Some(k) => format!("https://drive.google.com/open?id={id}&resourcekey={}", check_rk(k)?),
                None => id.to_string(),
            });
        }
        Self::enqueued(self.manager.enqueue(&inputs, &dest).await?)
    }

    /// Tải cả một link Drive về `dest_dir` (rỗng → thư mục mặc định).
    pub async fn download_link(&self, link: &str, dest_dir: &str) -> Result<LinkDownload> {
        self.gate()?;
        let dest = self.dest_dir(dest_dir)?;
        let meta = self.manager.resolve(link).await?;
        let link = link.to_string();
        Self::enqueued(self.manager.enqueue(std::slice::from_ref(&link), &dest).await?)?;
        Ok(LinkDownload { name: meta.name.clone(), is_dir: meta.is_folder(), dest_dir: dest })
    }

    /// Tải lên thủ công: quét phần đã chọn một lần rồi xếp hàng (xem `engine::manual`). Khi kết quả có
    /// `needs_fallback` thì CHƯA làm gì: hỏi người dùng rồi gọi lại với `use_fallback = true`.
    pub async fn upload(&self, folder_id: &str, paths: Vec<String>, use_fallback: bool) -> Result<UploadStarted> {
        self.gate()?;
        let folder_id = drive_folder(folder_id)?.to_string();
        Ok(self.manager.upload_start(UploadRequest { folder_id, paths, use_fallback }).await?)
    }

    /// Smart Upload: worker nền theo dõi thư mục, chỉ tải file đã "yên" ≥ 2 phút (xem `engine::smart`).
    pub async fn smart_start(&self, folder_id: &str, paths: Vec<String>, extensions: Vec<String>) -> Result<SmartStarted> {
        self.gate()?;
        let folder_id = drive_folder(folder_id)?.to_string();
        Ok(self.manager.smart_start(SmartRequest { folder_id, paths, extensions }).await?)
    }

    pub fn smart_list(&self) -> Result<Vec<WatchInfo>> {
        self.gate()?;
        Ok(self.manager.smart_list())
    }

    /// Dừng theo dõi một thư mục, hoặc tất cả khi `None`. Trả về số thư mục đã dừng.
    pub fn smart_stop(&self, id: Option<&str>) -> Result<usize> {
        self.gate()?;
        let id = match id {
            None | Some("") => None,
            Some(id) => Some(id.parse::<u64>().map_err(|_| msg("ID Smart Upload không hợp lệ"))?),
        };
        Ok(self.manager.smart_stop(id))
    }

    // ───────── hàng đợi ─────────

    pub async fn queue(&self) -> Result<QueueSnapshot> {
        self.gate()?;
        Ok(QueueSnapshot { queue: self.manager.queue_view(), readiness: self.readiness().await })
    }

    /// Nút ✕ của một dòng (huỷ nếu còn dang dở, gỡ khỏi danh sách nếu đã kết thúc); `None` = huỷ tất cả.
    pub fn cancel(&self, id: Option<&str>) -> Result<()> {
        self.gate()?;
        match id {
            None | Some("") => self.manager.cancel_all(),
            Some(id) => self.manager.dismiss(check_job_id(id)?),
        }
        Ok(())
    }

    /// Thử lại / tiếp tục một tác vụ.
    /// Tạm dừng riêng một tác vụ.
    pub fn pause(&self, id: &str) -> Result<()> {
        self.gate()?;
        self.manager.pause(check_job_id(id)?);
        Ok(())
    }

    /// Huỷ một tác vụ nhưng giữ lại trong hàng đợi (chạy lại được bằng `retry`).
    pub fn stop(&self, id: &str) -> Result<()> {
        self.gate()?;
        self.manager.cancel(check_job_id(id)?);
        Ok(())
    }

    pub fn retry(&self, id: &str) -> Result<()> {
        self.gate()?;
        self.manager.resume(check_job_id(id)?);
        Ok(())
    }

    pub fn pause_all(&self) -> Result<()> {
        self.gate()?;
        self.manager.pause_all();
        Ok(())
    }

    pub fn resume_all(&self) -> Result<()> {
        self.gate()?;
        self.manager.resume_all();
        Ok(())
    }

    pub fn clear_finished(&self) -> Result<usize> {
        self.gate()?;
        Ok(self.manager.clear_finished().len())
    }

    // ───────── phiên làm việc & cài đặt ─────────

    pub fn session_info(&self) -> Result<SessionInfo> {
        self.gate()?;
        Ok(self.manager.session_info())
    }

    pub fn session_action(&self, action: SessionAction) -> Result<()> {
        self.gate()?;
        self.manager.session_action(match action {
            SessionAction::Resume => "resume",
            SessionAction::Discard => "discard",
            SessionAction::Later => "later",
        });
        Ok(())
    }

    /// "Tự tiếp tục khi mở app".
    pub fn set_auto_resume(&self, on: bool) -> Result<()> {
        self.gate()?;
        let mut st = self.manager.settings();
        st.auto_resume = on;
        self.write_settings(st)
    }

    pub fn settings(&self) -> Result<SettingsView> {
        self.gate()?;
        Ok(SettingsView { settings: self.manager.settings(), data_dir: self.cfg.data_dir.clone() })
    }

    pub fn save_settings(&self, st: Settings) -> Result<SettingsView> {
        self.gate()?;
        self.write_settings(st)?;
        self.settings()
    }

    fn write_settings(&self, st: Settings) -> Result<()> {
        let st = st.sanitized();
        save_json(&self.cfg.data_dir.join("settings.json"), &st).map_err(|e| msg(e.to_string()))?;
        self.manager.set_settings(st);
        Ok(())
    }

    /// Gọi khi thoát app: tạm dừng mọi tác vụ, lưu manifest và `jobs.json` (chờ tối đa ~5 giây).
    pub async fn shutdown(&self) {
        self.manager.shutdown().await;
    }
}

/// Giới hạn số thư mục đọc về khi lập danh sách đích.
const MAX_FOLDERS: usize = 5000;

/// Một thư mục đích: đường dẫn tên từ gốc, và có nằm trong Drive của tôi không.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderChoice {
    pub id: String,
    pub names: Vec<String>,
    pub mine: bool,
}

fn folder_paths(folders: &[FolderNode], root: &str, write_all: bool) -> Vec<FolderChoice> {
    let by_id: std::collections::HashMap<&str, &FolderNode> =
        folders.iter().map(|f| (f.id.as_str(), f)).collect();
    let mut out: Vec<FolderChoice> = folders
        .iter()
        // Bản public (scope drive.file) chỉ ghi được vào thư mục do app tạo.
        .filter(|f| write_all || f.is_app_authorized != Some(false))
        .map(|f| {
            let mut names = vec![f.name.clone()];
            let mut parent = f.parents.first();
            let mine = loop {
                match parent {
                    Some(p) if p == root => break true,
                    // Giới hạn độ sâu để dữ liệu vòng lặp không treo.
                    Some(p) if names.len() < 32 => match by_id.get(p.as_str()) {
                        Some(node) => {
                            names.push(node.name.clone());
                            parent = node.parents.first();
                        }
                        None => break false,
                    },
                    _ => break false,
                }
            };
            names.reverse();
            FolderChoice { id: f.id.clone(), names, mine }
        })
        .collect();
    out.sort_by(|a, b| b.mine.cmp(&a.mine).then_with(|| a.names.cmp(&b.names)));
    out
}

/// Chạy việc đĩa đồng bộ ngoài luồng async.
async fn local_task(f: impl FnOnce() -> std::result::Result<std::path::PathBuf, String> + Send + 'static) -> Result<String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| msg(format!("tác vụ nền gặp lỗi: {e}")))?
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_paths_follow_parents_and_respect_write_access() {
        let node = |id: &str, parent: &str, writable: bool| FolderNode {
            id: id.into(),
            name: id.to_uppercase(),
            parents: vec![parent.into()],
            is_app_authorized: Some(writable),
        };
        let folders = [node("a", "root-id", false), node("b", "a", true), node("c", "elsewhere", true)];
        let public = folder_paths(&folders, "root-id", false);
        assert_eq!(public.len(), 2, "chỉ thư mục do app tạo");
        assert_eq!((public[0].names.join("/"), public[0].mine), ("A/B".to_string(), true));
        assert_eq!((public[1].names.join("/"), public[1].mine), ("C".to_string(), false));
        assert_eq!(folder_paths(&folders, "root-id", true).len(), 3);
    }

    fn item(authorized: Option<bool>, mime: &str) -> DriveFile {
        DriveFile { mime_type: mime.into(), is_app_authorized: authorized, ..Default::default() }
    }

    #[test]
    fn only_items_the_app_may_write_are_modifiable_under_drive_file() {
        let plain = "application/pdf";
        assert!(can_modify(&item(None, plain), false), "thiếu thông tin ⇒ coi là sửa được");
        assert!(can_modify(&item(Some(true), plain), false), "mục do app tạo");
        assert!(!can_modify(&item(Some(false), plain), false), "mục của người dùng");
        assert!(can_modify(&item(Some(false), plain), true), "toàn quyền ⇒ luôn được");
        // Shortcut: thao tác rơi vào file đích (không do app tạo) nên không sửa được dù bản thân shortcut do app tạo.
        let shortcut = "application/vnd.google-apps.shortcut";
        assert!(!can_modify(&item(Some(true), shortcut), false));
        assert!(can_modify(&item(Some(true), shortcut), true));
    }

    #[test]
    fn google_files_are_downloadable_only_when_they_can_be_exported() {
        let entry = |mime: &str| DriveEntry::from_file(&item(None, mime), true);
        for (kind, ext) in [("document", "docx"), ("spreadsheet", "xlsx"), ("presentation", "pptx"), ("drawing", "pdf")] {
            let e = entry(&format!("application/vnd.google-apps.{kind}"));
            assert_eq!((e.is_google_doc, e.export_ext, e.downloadable()), (true, Some(ext), true), "{kind}");
        }
        for kind in ["form", "site", "script"] {
            assert!(!entry(&format!("application/vnd.google-apps.{kind}")).downloadable(), "{kind}");
        }
        assert!(entry("application/pdf").downloadable());
        assert!(entry("application/vnd.google-apps.folder").downloadable());
    }
}
