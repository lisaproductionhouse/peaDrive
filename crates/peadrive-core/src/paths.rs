//! Tên app, thư mục dữ liệu và "nơi thường dùng" — giữ ĐÚNG vị trí bản Tauri đã dùng (`app_data_dir()` của Tauri cũng là
//! `dirs::data_dir()` + `identifier`), để người dùng cũ không mất tài khoản, cài đặt và hàng đợi dở khi sang giao diện mới.

use std::path::PathBuf;

/// Tên hiển thị (tiêu đề cửa sổ).
#[cfg(not(feature = "full-drive"))]
pub const APP_NAME: &str = "peaDrive";
#[cfg(feature = "full-drive")]
pub const APP_NAME: &str = "peaDrive Personal";

/// `identifier` của bản cũ (tauri.conf.json / tauri.personal.conf.json). KHÔNG đổi.
#[cfg(not(feature = "full-drive"))]
pub const APP_IDENTIFIER: &str = "app.peadrive.desktop";
#[cfg(feature = "full-drive")]
pub const APP_IDENTIFIER: &str = "app.peadrive.personal";

/// `%APPDATA%\<identifier>` (Windows), `~/Library/Application Support/<identifier>` (macOS):
/// accounts.json, settings.json, jobs.json, ui.json.
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join(APP_IDENTIFIER))
}

/// Nơi lưu mặc định: Downloads, không có thì thư mục người dùng.
pub fn default_download_dir() -> PathBuf {
    dirs::download_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("."))
}

/// "Nơi thường dùng" ở trang Máy tính (đường dẫn không tồn tại sẽ bị ẩn khi liệt kê).
pub fn places() -> Vec<(String, PathBuf)> {
    [
        ("Desktop", dirs::desktop_dir()),
        ("Documents", dirs::document_dir()),
        ("Downloads", dirs::download_dir()),
        ("Pictures", dirs::picture_dir()),
        ("Music", dirs::audio_dir()),
        ("Videos", dirs::video_dir()),
        ("Home", dirs::home_dir()),
    ]
    .into_iter()
    .filter_map(|(name, path)| path.map(|p| (name.to_string(), p)))
    .collect()
}
