use std::path::Path;

use serde::{de::DeserializeOwned, Deserialize, Serialize};

pub const MIB: u64 = 1024 * 1024;

/// Xem và tải xuống MỌI file Drive: duyệt, liệt kê, tải về, export, đọc dung lượng. **RESTRICTED** theo phân loại của Google.
pub const SCOPE_DRIVE_READONLY: &str = "https://www.googleapis.com/auth/drive.readonly";
/// Tạo file/thư mục mới; sửa, xoá, chia sẻ, copy CHỈ những mục do chính peaDrive tạo (hoặc người dùng mở bằng app).
/// Non-sensitive theo phân loại của Google.
pub const SCOPE_DRIVE_FILE: &str = "https://www.googleapis.com/auth/drive.file";
/// Toàn quyền Drive (**RESTRICTED**): xem, tạo, sửa, xoá, chia sẻ MỌI file. Chỉ bản build `full-drive` (cá nhân) xin scope
/// này; bản mặc định không xin, và dùng hằng này để nhận ra phiên đăng nhập có toàn quyền (xem `auth::Grants`).
pub const SCOPE_DRIVE: &str = "https://www.googleapis.com/auth/drive";

/// Các scope peaDrive xin lúc đăng nhập — **điểm khác biệt duy nhất về quyền giữa hai bản build** (xem docs/FLAVORS.md):
/// - mặc định ("public"): `drive.readonly` + `drive.file` — đọc mọi file, chỉ ghi vào mục do chính app tạo;
/// - `--features full-drive` ("personal"): `drive` — toàn quyền; dành cho bản dùng cá nhân, không phát hành rộng rãi.
///
/// Phải khớp từng chữ với danh sách scope khai báo ở Google Cloud Console → OAuth consent screen → Data Access của
/// project tương ứng; thiếu/thừa sẽ làm hiện cảnh báo "chưa xác minh".
#[cfg(not(feature = "full-drive"))]
pub const OAUTH_SCOPES: &[&str] = &[SCOPE_DRIVE_READONLY, SCOPE_DRIVE_FILE];
#[cfg(feature = "full-drive")]
pub const OAUTH_SCOPES: &[&str] = &[SCOPE_DRIVE];

pub fn default_scopes() -> Vec<String> {
    OAUTH_SCOPES.iter().map(|s| s.to_string()).collect()
}

/// API kiểm tra phiên bản trên máy chủ của bạn (`app-api/check_version.php`) — cố định trong mã nguồn. Muốn trỏ một bản
/// build sang máy chủ khác (thử nghiệm) thì đặt biến môi trường `PEADRIVE_VERSION_API` LÚC BUILD; lúc chạy không đọc
/// biến môi trường nên người dùng cuối không đổi được.
pub const DEFAULT_VERSION_API: &str = "https://www.peamark.com/app-api/check_version.php";
/// Slug của app trong `app_config.json`.
pub const APP_SLUG: &str = "peadrive";
/// Liên kết TẢI THẲNG bản mới (thay cho trang thông tin chung của app): nút "Cập nhật ngay" / "Tải về" mở liên kết này
/// bằng trình duyệt mặc định. `app` khớp [`APP_SLUG`]; `os` chọn bản cài đặt theo hệ điều hành của bản đang chạy:
/// `win` (Windows) hoặc `mac` (macOS). Phải là `https` — route mở link chỉ chấp nhận https.
#[cfg(not(target_os = "macos"))]
pub const UPDATE_URL: &str = "https://www.peamark.com/app-api/download.php?app=peadrive&os=win";
#[cfg(target_os = "macos")]
pub const UPDATE_URL: &str = "https://www.peamark.com/app-api/download.php?app=peadrive&os=mac";

pub fn version_api() -> String {
    option_env!("PEADRIVE_VERSION_API")
        .map(str::to_string)
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_VERSION_API.to_string())
}

/// Thiết lập hiệu năng – người dùng chỉnh được trong UI.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Số worker tải chunk song song cho MỖI file (1..=32).
    pub workers: usize,
    /// Kích thước chunk (MiB, 1..=256).
    pub chunk_mib: u64,
    /// Bộ đệm giữa mạng và đĩa cho MỖI file (MiB, 8..=1024), chia đều cho các worker.
    /// RAM tối đa ≈ file_ring_mib × parallel_files.
    pub file_ring_mib: usize,
    /// Khoá của bản cũ (bộ đệm mỗi worker): chỉ đọc một lần để đổi sang `file_ring_mib`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring_mib: Option<usize>,
    /// Số file tải đồng thời.
    pub parallel_files: usize,
    /// Số lần thử lại tối đa cho một chunk khi không có tiến triển.
    pub max_retries: u32,
    /// Tính MD5 sau khi tải xong và so với md5Checksum của Drive.
    pub verify_md5: bool,
    /// Khi file hết quota tải (downloadQuotaExceeded): copy vào Drive cá nhân rồi tải bản copy.
    pub copy_fallback: bool,
    /// Giữ lại bản copy trong Drive cá nhân sau khi tải xong (mặc định: xoá).
    pub keep_copy: bool,
    /// Mở lại app là tự chạy tiếp các tác vụ dở dang (không hỏi).
    pub auto_resume: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            workers: 4,
            chunk_mib: 16,
            file_ring_mib: 64,
            ring_mib: None,
            parallel_files: 3,
            max_retries: 8,
            verify_md5: false,
            copy_fallback: true,
            keep_copy: false,
            auto_resume: false,
        }
    }
}

impl Settings {
    /// Ép các giá trị về khoảng hợp lệ.
    pub fn sanitized(mut self) -> Self {
        self.workers = self.workers.clamp(1, 32);
        // Đổi giá trị của bản cũ: giữ nguyên lượng RAM mỗi file đã dùng.
        if let Some(per_worker) = self.ring_mib.take() {
            self.file_ring_mib = per_worker.saturating_mul(self.workers);
        }
        self.chunk_mib = self.chunk_mib.clamp(1, 256);
        self.file_ring_mib = self.file_ring_mib.clamp(8, 1024);
        self.parallel_files = self.parallel_files.clamp(1, 10);
        self.max_retries = self.max_retries.clamp(1, 30);
        self
    }

    pub fn chunk_size(&self) -> u64 {
        self.chunk_mib * MIB
    }

    /// Bộ đệm của mỗi worker: phần chia của bộ đệm file, làm tròn XUỐNG luỹ thừa 2
    /// (`ring::channel` làm tròn lên) để tổng không vượt mức đã chọn.
    pub fn ring_bytes(&self) -> usize {
        let share = self.file_ring_mib * MIB as usize / self.workers.max(1);
        1 << share.max(64 * 1024).ilog2()
    }
}

/// OAuth client "Desktop app" của peaDrive — **khoá cứng lúc build**: người dùng không nhập và không đổi được.
///
/// Giá trị đến từ file theo flavor ở gốc workspace — `.env.public` (mặc định) hoặc `.env.personal` (cờ `full-drive`) —
/// do `build.rs` đọc và nhúng; không đọc từ file lúc chạy, biến môi trường hay Cài đặt (xem docs/FLAVORS.md).
/// Với client loại Desktop, Google vẫn yêu cầu `client_secret` khi đổi code nhưng không coi nó là bí mật thật sự.
/// Endpoint OAuth (`auth`, `token`, `revoke`) cố định ở `auth::Endpoints::default()`.
#[derive(Clone, Debug)]
pub struct OAuthConfig {
    pub client_id: String,
    pub client_secret: String,
    /// Luôn là `OAUTH_SCOPES` của bản build đang chạy.
    pub scopes: Vec<String>,
}

impl Default for OAuthConfig {
    fn default() -> Self {
        Self { client_id: String::new(), client_secret: String::new(), scopes: default_scopes() }
    }
}

impl OAuthConfig {
    /// OAuth client nhúng lúc build (xem `build.rs`). Rỗng nếu `.env.<flavor>` thiếu hoặc chưa điền: khi đó đăng nhập
    /// báo lỗi "chưa nhúng Client ID" (bản phát hành thì `build.rs` đã dừng build từ trước).
    pub fn builtin() -> Self {
        Self {
            client_id: option_env!("PEADRIVE_EMBEDDED_CLIENT_ID").unwrap_or_default().to_string(),
            client_secret: option_env!("PEADRIVE_EMBEDDED_CLIENT_SECRET").unwrap_or_default().to_string(),
            ..Self::default()
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.client_id.trim().is_empty()
    }
}

/// Đọc JSON; thiếu file hoặc hỏng thì trả `None`.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Ghi JSON an toàn: ghi file tạm rồi rename.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

/// Bộ đọc `.env.<flavor>` của `build.rs`, nạp lại ở đây (chỉ khi test) để kiểm thử: xem `build_env.rs`.
#[cfg(test)]
#[path = "../build_env.rs"]
mod build_env;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_is_per_file_and_the_old_per_worker_value_is_converted() {
        // `settings.json` của bản cũ (khoá camelCase): 8 worker × 4 MiB = 32 MiB mỗi file.
        let old: Settings = serde_json::from_str(r#"{"workers":8,"ringMib":4}"#).unwrap();
        let settings = old.sanitized();
        assert_eq!((settings.file_ring_mib, settings.ring_mib), (32, None));
        assert_eq!(settings.ring_bytes(), 4 * 1024 * 1024);
        assert!(!serde_json::to_string(&settings).unwrap().contains("\"ringMib\""));
        // Chia lẻ thì làm tròn xuống: 6 worker × 8 MiB không vượt 64 MiB.
        let odd = Settings { workers: 6, ..Settings::default() };
        assert_eq!(odd.ring_bytes(), 8 * 1024 * 1024);
    }

    #[cfg(not(feature = "full-drive"))]
    #[test]
    fn default_scopes_are_readonly_plus_file_and_never_full_drive() {
        let s = default_scopes();
        assert_eq!(s, vec![SCOPE_DRIVE_READONLY.to_string(), SCOPE_DRIVE_FILE.to_string()]);
        assert!(!s.iter().any(|x| x == SCOPE_DRIVE), "bản mặc định không được xin scope `drive` toàn quyền");
        assert_eq!(OAuthConfig::default().scopes, s);
    }

    #[cfg(feature = "full-drive")]
    #[test]
    fn full_drive_build_asks_only_for_the_full_drive_scope() {
        let s = default_scopes();
        assert_eq!(s, vec![SCOPE_DRIVE.to_string()]);
        assert_eq!(OAuthConfig::default().scopes, s);
    }

    #[test]
    fn builtin_client_comes_from_the_flavors_env_file() {
        // Khớp build.rs: bản `full-drive` đọc `.env.personal`, bản mặc định đọc `.env.public`; không nguồn nào khác.
        let name = if cfg!(feature = "full-drive") { ".env.personal" } else { ".env.public" };
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(name);
        let pairs = std::fs::read_to_string(&path).map(|t| build_env::parse(&t)).unwrap_or_default();
        let want_id = build_env::get(&pairs, "PEADRIVE_CLIENT_ID").unwrap_or("");
        let want_secret = build_env::get(&pairs, "PEADRIVE_CLIENT_SECRET").unwrap_or("");
        let got = OAuthConfig::builtin();
        if want_id.is_empty() || want_secret.is_empty() {
            assert!(!got.is_configured(), "{name} thiếu/chưa điền thì không được nhúng client nào (kể cả từ biến môi trường)");
            assert!(got.client_secret.is_empty());
        } else {
            assert_eq!((got.client_id.as_str(), got.client_secret.as_str()), (want_id, want_secret), "client nhúng phải là của {name}");
        }
        assert_eq!(got.scopes, default_scopes());
    }

    #[test]
    fn update_url_is_the_direct_download_link() {
        let u = url::Url::parse(UPDATE_URL).expect("UPDATE_URL phải là URL hợp lệ");
        assert_eq!(u.scheme(), "https", "route mở link chỉ chấp nhận https");
        assert_eq!(u.path(), "/app-api/download.php");
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q.get("app").map(String::as_str), Some(APP_SLUG), "app= phải khớp APP_SLUG");
        let os = if cfg!(target_os = "macos") { "mac" } else { "win" };
        assert_eq!(q.get("os").map(String::as_str), Some(os), "os= theo hệ điều hành của bản đang chạy");
    }
}
