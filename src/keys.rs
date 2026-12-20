//! Phím tắt toàn cục. Các phím tắt khác (mở thư mục, xóa, đổi tên...) để Phần 8.

use gpui_kit::*;

// Hành động: mở Modal Cài đặt.
gpui_kit::actions!(peadrive, [OpenSettings]);

/// Ngữ cảnh phím của view gốc; hành động chỉ nhận khi tiêu điểm nằm trong view này.
pub const APP_KEY_CONTEXT: &str = "PeaDrive";

/// Đăng ký phím tắt: Ctrl+, (Windows / Linux) và Cmd+, (macOS) mở Cài đặt.
pub fn bind_keys(cx: &mut App) {
    let settings = if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    };
    cx.bind_keys([KeyBinding::new(settings, OpenSettings, Some(APP_KEY_CONTEXT))]);
}
