//! Kéo-thả: thả tệp / thư mục từ File Explorer / Finder vào khung Drive, và kéo các mục đã chọn
//! qua lại giữa khung Drive và khung Máy tính (chế độ 2 cột).
//!
//! Cả hai quy về việc thêm tác vụ vào hàng đợi (Phần 5 làm hàng đợi chạy thật).
//! Bản thật chỉ cần thay `enqueue(..)` bằng lời gọi bộ truyền tải.

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::Direction;
use crate::i18n::{Key, items, queued_to, t};
use crate::rows::Row;
use crate::state::{DriveArea, PaneKind};
use crate::ui::drag::DragPayload;

/// Số mục tối đa duyệt khi tính dung lượng một thư mục được thả vào (tránh làm treo giao diện).
const FS_SCAN_BUDGET: u32 = 20_000;

impl PeaDriveApp {
    // ── Điều kiện thả ─────────────────────────────────────────────────────

    /// Lý do khung Drive không nhận tải lên (None = nhận được). Cũng dùng cho lớp phủ phản hồi.
    pub(crate) fn drive_drop_block_reason(&self) -> Option<&'static str> {
        let lang = self.lang;
        if self.link_mode {
            Some(t(lang, Key::DropBlockedLink))
        } else if self.area != DriveArea::MyDrive {
            Some(t(lang, Key::DropBlockedArea))
        } else {
            None
        }
    }

    /// Có cho bắt đầu kéo các dòng của khung này không? Chỉ ở chế độ 2 cột (có nơi để thả);
    /// mục trong thùng rác không tải về được.
    pub(crate) fn can_drag_from(&self, kind: PaneKind) -> bool {
        if !self.layout.is_dual() {
            return false;
        }
        match kind {
            PaneKind::Drive => self.link.is_some() || self.area != DriveArea::Trash,
            PaneKind::Local => true,
        }
    }

    // ── Tên nơi đến (hiện trong lớp phủ và thông báo) ─────────────────────

    /// Tên thư mục Drive nhận tệp: `folder` (thả lên một dòng thư mục) hoặc thư mục đang mở.
    pub(crate) fn drive_dest_name(&self, folder: Option<u32>) -> String {
        let id = folder.or_else(|| self.current_drive_path().last().copied());
        match id {
            Some(id) => {
                let name = match &self.link {
                    Some(link) => link.item(id).map(|i| i.name.clone()),
                    None => self.data.drive_item(id).map(|i| i.name.clone()),
                };
                name.unwrap_or_default()
            }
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
        if !self.drive_area_is_editable() {
            return;
        }
        let lang = self.lang;
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: !folders,
            directories: folders,
            multiple: true,
            prompt: Some(t(lang, if folders { Key::UploadFolder } else { Key::Upload }).into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = prompt.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(Ok(Some(paths))) = picked {
                    this.drop_external_files(paths, None, window, cx);
                }
            });
        })
        .detach();
    }

    // ── Thả tệp từ hệ điều hành ───────────────────────────────────────────

    /// Tệp / thư mục kéo từ File Explorer / Finder thả vào khung Drive (hoặc lên một dòng thư mục).
    /// Mỗi mục thành một tác vụ tải lên; dung lượng lấy thật từ hệ thống tệp.
    pub(crate) fn drop_external_files(
        &mut self,
        paths: Vec<PathBuf>,
        dest_folder: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        if let Some(reason) = self.drive_drop_block_reason() {
            window.push_notification(Notification::warning(reason), cx);
            return;
        }
        if paths.is_empty() {
            return;
        }

        let account = self.data.active_account().email.clone();
        for path in &paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string_lossy().to_string());
            let mut budget = FS_SCAN_BUDGET;
            let total = fs_size(path, &mut budget);
            self.enqueue(name, Direction::Upload, account.clone(), total);
        }

        let dest = self.drive_dest_name(dest_folder);
        let message = queued_to(lang, &items(lang, paths.len()), &dest);
        window.push_notification(Notification::success(message), cx);
        cx.notify();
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
            .into_iter()
            .filter(|r| payload.ids.contains(&r.id))
            .collect();
        if rows.is_empty() {
            return;
        }
        let account = self.data.active_account().email.clone();

        match target {
            PaneKind::Local => {
                if self.local_show_drives {
                    window.push_notification(
                        Notification::warning(t(lang, Key::DropNeedFolder)),
                        cx,
                    );
                    return;
                }
                for row in &rows {
                    let total = if row.is_folder() {
                        self.drive_folder_total(row.id)
                    } else {
                        row.size.unwrap_or(0)
                    };
                    self.enqueue(row.name.clone(), Direction::Download, account.clone(), total);
                }
                let dest = self.local_dest_name(dest_folder);
                let message = queued_to(lang, &items(lang, rows.len()), &dest);
                window.push_notification(Notification::success(message), cx);
            }
            PaneKind::Drive => {
                if let Some(reason) = self.drive_drop_block_reason() {
                    window.push_notification(Notification::warning(reason), cx);
                    return;
                }
                for row in &rows {
                    let total = if row.is_folder() {
                        self.data.local_folder_size(row.id)
                    } else {
                        row.size.unwrap_or(0)
                    };
                    self.enqueue(row.name.clone(), Direction::Upload, account.clone(), total);
                }
                let dest = self.drive_dest_name(dest_folder);
                let message = queued_to(lang, &items(lang, rows.len()), &dest);
                window.push_notification(Notification::success(message), cx);
            }
        }
        cx.notify();
    }
}

/// Tổng dung lượng một tệp / thư mục thật trên máy. `budget` giới hạn số mục được duyệt.
fn fs_size(path: &Path, budget: &mut u32) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        total += fs_size(&entry.path(), budget);
    }
    total
}
