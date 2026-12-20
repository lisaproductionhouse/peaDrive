//! Cài đặt hiệu năng, thư mục tải về mặc định (Đổi / Mở) và kiểm tra quyền ghi thư mục.

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::i18n::{Key, download_dir_changed, t};
use crate::state::AppSettings;

impl PeaDriveApp {
    /// Bấm "Lưu" trong Modal Cài đặt. `parallel_files` áp dụng ngay cho hàng đợi.
    pub(crate) fn save_settings(
        &mut self,
        values: AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings = values;
        window.push_notification(
            Notification::success(t(self.lang, Key::ToastSettingsSaved)),
            cx,
        );
        cx.notify();
    }

    // ── Thư mục tải về mặc định (chế độ 1 cột) ────────────────────────────

    /// Nút "Đổi thư mục": hộp thoại chọn thư mục của hệ điều hành.
    pub(crate) fn action_change_download_dir(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.await {
                if let Some(path) = paths.into_iter().next() {
                    let dir = path.display().to_string();
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.set_download_dir(dir, window, cx);
                    });
                }
            }
        })
        .detach();
    }

    fn set_download_dir(&mut self, dir: String, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang;
        let writable = dir_is_writable(&dir);
        window.push_notification(
            Notification::success(download_dir_changed(lang, &dir)),
            cx,
        );
        // Vẫn nhận thư mục không ghi được, nhưng báo trước: lúc tải về sẽ hỏi chuyển sang thư mục của app.
        if !writable {
            window.push_notification(
                Notification::warning(t(lang, Key::WarnDirNotWritable)),
                cx,
            );
        }
        self.data.download_dir = dir;
        cx.notify();
    }

    /// Nút "Mở thư mục": mở thư mục tải về trong File Explorer / Finder.
    pub(crate) fn action_open_download_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = PathBuf::from(&self.data.download_dir);
        if path.is_dir() {
            cx.reveal_path(&path);
        } else {
            window.push_notification(
                Notification::warning(t(self.lang, Key::ErrFolderMissing)),
                cx,
            );
        }
    }

    /// Thư mục tải về mặc định có ghi được không?
    pub(crate) fn download_dir_writable(&self) -> bool {
        dir_is_writable(&self.data.download_dir)
    }
}

/// Kiểm tra quyền ghi. Thư mục có thật: thử tạo một tệp tạm rồi xóa. Đường dẫn mock không có thật
/// (dữ liệu giả lập): coi các thư mục hệ thống (Windows, Program Files) là không ghi được.
pub(crate) fn dir_is_writable(path: &str) -> bool {
    let dir = Path::new(path);
    if dir.is_dir() {
        let probe = dir.join(".peadrive-write-test");
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
        {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
                true
            }
            // Chỉ coi là "không ghi được" khi bị từ chối quyền; lỗi khác (ví dụ tệp tạm đã tồn tại) thì bỏ qua.
            Err(err) => err.kind() != std::io::ErrorKind::PermissionDenied,
        }
    } else {
        let lower = path.to_lowercase();
        !(lower.contains("\\windows") || lower.contains("program files"))
    }
}
