//! Cài đặt hiệu năng, thư mục tải về mặc định (Đổi / Mở) và kiểm tra quyền ghi thư mục.

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use peadrive_core::config::Settings;

use super::{PeaDriveApp, picked_paths};
use crate::i18n::{Key, download_dir_changed, t};
use crate::state::AppSettings;

impl PeaDriveApp {
    /// Bấm "Lưu" trong Modal Cài đặt. `parallel_files` áp dụng ngay cho hàng đợi.
    /// Đọc cài đặt đang dùng của lõi (`settings.json`).
    pub(crate) fn load_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.call_app(
            window,
            cx,
            |s| async move { s.settings() },
            |this, result, _, _| {
                if let Ok(view) = result {
                    this.settings = from_core(&view.settings);
                }
            },
        );
    }

    pub(crate) fn save_settings(
        &mut self,
        values: AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.call_app(
            window,
            cx,
            move |s| async move {
                // Đọc trước để không mất các khoá giao diện không hiện (số lần thử lại...).
                let mut settings = s.settings()?.settings;
                write_into(&values, &mut settings);
                s.save_settings(settings)
            },
            |this, result, window, cx| match result {
                Ok(view) => {
                    this.settings = from_core(&view.settings);
                    let message = t(this.lang, Key::ToastSettingsSaved);
                    window.push_notification(Notification::success(message), cx);
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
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
            let outcome = picked_paths(prompt.await);
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(paths) => {
                    if let Some(path) = paths.and_then(|p| p.into_iter().next()) {
                        this.set_download_dir(path.display().to_string(), window, cx);
                    }
                }
                Err(()) => {
                    let message = t(this.lang, Key::ErrPicker);
                    window.push_notification(Notification::error(message), cx);
                }
            });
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
        self.custom_download_dir = Some(dir.clone());
        self.data.download_dir = dir;
        self.save_prefs();
        cx.notify();
    }

    /// Nút "Mở thư mục": mở thư mục tải về trong File Explorer / Finder.
    pub(crate) fn action_open_download_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = PathBuf::from(&self.data.download_dir);
        if path.is_dir() {
            cx.open_with_system(&path);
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
fn from_core(settings: &Settings) -> AppSettings {
    AppSettings {
        workers_per_file: settings.workers as u32,
        chunk_mib: settings.chunk_mib as u32,
        ring_buffer_mib: settings.file_ring_mib as u32,
        parallel_files: settings.parallel_files as u32,
        copy_fallback: settings.copy_fallback,
        keep_copy: settings.keep_copy,
        verify_md5: settings.verify_md5,
        auto_resume: settings.auto_resume,
    }
}

fn write_into(values: &AppSettings, settings: &mut Settings) {
    settings.workers = values.workers_per_file as usize;
    settings.chunk_mib = values.chunk_mib.into();
    settings.file_ring_mib = values.ring_buffer_mib as usize;
    settings.parallel_files = values.parallel_files as usize;
    settings.copy_fallback = values.copy_fallback;
    settings.keep_copy = values.keep_copy;
    settings.verify_md5 = values.verify_md5;
    settings.auto_resume = values.auto_resume;
}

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
