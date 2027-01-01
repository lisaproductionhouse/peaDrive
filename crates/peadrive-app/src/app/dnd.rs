//! Kéo-thả: thả tệp / thư mục từ File Explorer / Finder vào khung Drive, và kéo các mục đã chọn
//! qua lại giữa khung Drive và khung Máy tính (chế độ 2 cột).
//!
//! Cả hai quy về việc thêm tác vụ vào hàng đợi (Phần 5 làm hàng đợi chạy thật).
//! Bản thật chỉ cần thay `enqueue(..)` bằng lời gọi bộ truyền tải.

use std::path::PathBuf;

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::actions::DownloadTarget;
use super::{PeaDriveApp, picked_paths};
use super::settings::dir_is_writable;
use crate::i18n::{Key, t};
use crate::rows::Row;
use crate::state::PaneKind;
use crate::ui::drag::DragPayload;

impl PeaDriveApp {
    // ── Điều kiện thả ─────────────────────────────────────────────────────

    /// Lý do khung Drive không nhận tải lên vào thư mục đang mở (None = nhận được).
    /// Cũng dùng cho lớp phủ phản hồi.
    pub(crate) fn drive_drop_block_reason(&self) -> Option<&'static str> {
        self.drive_drop_block_reason_for(None)
    }

    /// Như trên, nhưng `dest` là dòng thư mục được thả lên (None = thư mục đang mở).
    pub(crate) fn drive_drop_block_reason_for(&self, dest: Option<u32>) -> Option<&'static str> {
        self.drive_upload_block(dest.or_else(|| self.drive_folder()))
            .map(|key| t(self.lang, key))
    }

    /// Đường dẫn trên máy của các dòng được chọn ở khung Máy tính.
    pub(crate) fn local_paths(&self, rows: &[Row]) -> Vec<PathBuf> {
        rows.iter()
            .filter_map(|r| self.data.local_entry(r.id))
            .map(|e| PathBuf::from(&e.path))
            .collect()
    }

    /// Có cho bắt đầu kéo các dòng của khung này không? Chỉ ở chế độ 2 cột (có nơi để thả);
    /// mục trong thùng rác không tải về được.
    pub(crate) fn can_drag_from(&self, kind: PaneKind) -> bool {
        if !self.layout.is_dual() {
            return false;
        }
        match kind {
            PaneKind::Drive => !self.in_trash(),
            PaneKind::Local => true,
        }
    }

    // ── Tên nơi đến (hiện trong lớp phủ và thông báo) ─────────────────────

    /// Tên thư mục Drive nhận tệp: `folder` (thả lên một dòng thư mục) hoặc thư mục đang mở.
    pub(crate) fn drive_dest_name(&self, folder: Option<u32>) -> String {
        let id = folder.or_else(|| self.drive_folder());
        match id {
            Some(id) => self
                .data
                .drive_item(id)
                .map(|i| i.name.clone())
                .unwrap_or_default(),
            None => t(self.lang, self.area.label_key()).to_string(),
        }
    }

    /// Tên thư mục trên máy nhận tệp (hoặc nhãn ổ đĩa nếu đang ở gốc ổ đĩa).
    pub(crate) fn local_dest_name(&self, folder: Option<u32>) -> String {
        let id = folder.or_else(|| self.local_path.last().copied());
        match id {
            Some(id) => self
                .data
                .local_entry(id)
                .map(|e| e.name.clone())
                .unwrap_or_default(),
            None => self
                .data
                .local_volumes
                .get(self.local_volume)
                .map(|v| format!("{} ({})", v.label, v.mount))
                .unwrap_or_default(),
        }
    }

    // ── Nút Tải lên (hộp thoại chọn của hệ điều hành) ─────────────────────

    /// Nút "Tải lên" / "Tải thư mục lên": mở hộp thoại chọn của hệ điều hành rồi đi cùng luồng với thả tệp.
    /// Tách hai nút vì trên Windows hộp thoại không chọn lẫn tệp và thư mục trong một lần.
    pub(crate) fn action_upload(
        &mut self,
        folders: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Chốt thư mục đích ngay lúc bấm: người dùng có thể chuyển chỗ khác khi hộp chọn đang mở.
        let Some(folder_id) = self.upload_target(None, window, cx) else {
            return;
        };
        let lang = self.lang;
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: !folders,
            directories: folders,
            multiple: true,
            prompt: Some(t(lang, if folders { Key::UploadFolder } else { Key::Upload }).into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let outcome = picked_paths(prompt.await);
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(Some(paths)) => this.upload_paths(paths, folder_id, window, cx),
                Ok(None) => {}
                Err(()) => {
                    let message = t(this.lang, Key::ErrPicker);
                    window.push_notification(Notification::error(message), cx);
                }
            });
        })
        .detach();
    }

    // ── Thả tệp từ hệ điều hành ───────────────────────────────────────────

    /// Tệp / thư mục kéo từ File Explorer / Finder thả vào khung Drive (hoặc lên một dòng thư mục).
    /// Mỗi mục thành một tác vụ tải lên; dung lượng lấy thật từ hệ thống tệp (quét ở luồng nền
    /// nên thư mục lớn không làm treo giao diện).
    pub(crate) fn drop_external_files(
        &mut self,
        paths: Vec<PathBuf>,
        dest_folder: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(folder_id) = self.upload_target(dest_folder, window, cx) {
            self.upload_paths(paths, folder_id, window, cx);
        }
    }

    // ── Kéo giữa hai khung ────────────────────────────────────────────────

    /// Các mục kéo từ khung kia thả vào khung `target`:
    /// Drive -> Máy tính = tải xuống; Máy tính -> Drive = tải lên.
    pub(crate) fn drop_internal(
        &mut self,
        payload: &DragPayload,
        target: PaneKind,
        dest_folder: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if payload.source == target {
            return; // thả lại vào chính khung đã kéo ra: không làm gì
        }
        let lang = self.lang;

        // Chỉ lấy các dòng đang hiển thị trong khung nguồn có id nằm trong gói kéo.
        let rows: Vec<Row> = self
            .rows(payload.source, cx)
            .iter()
            .filter(|r| payload.ids.contains(&r.id))
            .cloned()
            .collect();
        if rows.is_empty() {
            return;
        }

        match target {
            PaneKind::Local => {
                if self.local_show_drives {
                    window.push_notification(
                        Notification::warning(t(lang, Key::DropNeedFolder)),
                        cx,
                    );
                    return;
                }
                // Thả lên một dòng thư mục => tải vào thư mục đó; thả lên cả khung => thư mục đang mở.
                let folder = dest_folder.or_else(|| self.local_path.last().copied());
                let path = self
                    .data
                    .local_folder_id(self.local_volume, folder)
                    .and_then(|folder| self.data.local_path_of(folder))
                    .unwrap_or_else(|| self.data.download_dir.clone());
                let target = DownloadTarget {
                    label: self.local_dest_name(dest_folder),
                    writable: self.local_folder_writable(folder) && dir_is_writable(&path),
                    path,
                };
                self.begin_download(rows, target, window, cx);
            }
            PaneKind::Drive => {
                let paths = self.local_paths(&rows);
                self.drop_external_files(paths, dest_folder, window, cx);
            }
        }
        cx.notify();
    }
}
