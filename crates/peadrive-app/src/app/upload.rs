//! Tải lên: từ hộp chọn tệp / thư mục, từ khung Máy tính, hoặc kéo-thả. Lõi tự quét thư mục,
//! bỏ qua tệp đã có trên Drive, và trả `needs_fallback` khi thư mục đích không do peaDrive tạo
//! (quyền `drive.file`) để hỏi người dùng trước.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use peadrive_core::engine::UploadStarted;

use super::PeaDriveApp;
use crate::i18n::{Key, items, queued_to, t, tf, upload_fallback_desc};
use crate::ui::dialogs::ConfirmFn;

impl PeaDriveApp {
    /// Lý do không tải lên được vào `folder`. Khác "Thư mục mới": thư mục chỉ xem vẫn nhận tệp,
    /// vì lõi sẽ hỏi rồi tải vào thư mục thay thế.
    pub(crate) fn drive_upload_block(&self, folder: Option<u32>) -> Option<Key> {
        self.drive_add_block(folder)
            .filter(|key| !matches!(key, Key::DropBlockedViewOnly))
    }

    pub(crate) fn drive_can_upload(&self) -> bool {
        self.drive_upload_block(self.drive_folder()).is_none()
    }

    /// Id Drive của thư mục đích (`None` = thư mục đang mở). Không tải vào được thì báo lý do.
    pub(crate) fn upload_target(
        &mut self,
        folder: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let folder = folder.or_else(|| self.drive_folder());
        if let Some(key) = self.drive_upload_block(folder) {
            window.push_notification(Notification::warning(t(self.lang, key)), cx);
            return None;
        }
        Some(
            folder
                .and_then(|id| self.data.drive_item(id))
                .map(|item| item.drive_id.clone())
                .unwrap_or_else(|| "root".to_string()),
        )
    }

    pub(crate) fn upload_paths(
        &mut self,
        paths: Vec<PathBuf>,
        folder_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let paths = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        self.send_upload(folder_id, paths, false, window, cx);
    }

    fn send_upload(
        &mut self,
        folder_id: String,
        paths: Vec<String>,
        use_fallback: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Lõi quét thư mục và đối chiếu tệp trên Drive trước khi xếp hàng: báo trên thanh trạng thái.
        self.scanning += 1;
        cx.notify();
        self.call_app(
            window,
            cx,
            move |s| async move {
                let started = s.upload(&folder_id, paths.clone(), use_fallback).await?;
                Ok((started, folder_id, paths))
            },
            |this, result, window, cx| {
                this.scanning = this.scanning.saturating_sub(1);
                match result {
                    Ok((started, folder_id, paths)) if started.needs_fallback => {
                        this.confirm_upload_fallback(started, folder_id, paths, window, cx);
                    }
                    Ok((started, ..)) => this.report_upload(started, window, cx),
                    Err(err) => this.notify_error(&err, window, cx),
                }
            },
        );
    }

    fn confirm_upload_fallback(
        &mut self,
        started: UploadStarted,
        folder_id: String,
        paths: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let on_ok: ConfirmFn = Rc::new(
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                this.send_upload(folder_id.clone(), paths.clone(), true, window, cx);
            },
        );
        self.open_confirm_dialog(
            window,
            cx,
            t(lang, Key::FallbackUploadTitle).to_string(),
            upload_fallback_desc(lang, &started.blocked_name, &started.destination),
            t(lang, Key::FallbackUploadBtn),
            t(lang, Key::Cancel),
            false,
            on_ok,
        );
    }

    fn report_upload(
        &mut self,
        started: UploadStarted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let message = match (started.queued, started.skipped) {
            (0, 0) => tf(lang, Key::ToastFoldersMade, &started.folders.to_string()),
            (0, skipped) => tf(lang, Key::ToastAllOnDrive, &skipped.to_string()),
            (queued, skipped) => {
                let mut message = queued_to(lang, &items(lang, queued), &started.destination);
                if skipped > 0 {
                    message.push_str(" · ");
                    message.push_str(&tf(lang, Key::ToastUploadSkipped, &skipped.to_string()));
                }
                message
            }
        };
        window.push_notification(Notification::success(message), cx);
        for warning in started.warnings.into_iter().take(3) {
            window.push_notification(Notification::warning(warning), cx);
        }
        // Thư mục con vừa được tạo đã có trên Drive.
        if started.folders > 0 {
            self.refresh_listing(window, cx);
        }
    }
}
