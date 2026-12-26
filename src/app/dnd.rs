//! Kéo-thả: thả tệp / thư mục từ File Explorer / Finder vào khung Drive, và kéo các mục đã chọn
//! qua lại giữa khung Drive và khung Máy tính (chế độ 2 cột).
//!
//! Cả hai quy về việc thêm tác vụ vào hàng đợi (Phần 5 làm hàng đợi chạy thật).
//! Bản thật chỉ cần thay `enqueue(..)` bằng lời gọi bộ truyền tải.

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::actions::DownloadTarget;
use super::{PeaDriveApp, picked_paths};
use crate::data::Direction;
use crate::i18n::{Key, items, queued_to, t};
use crate::rows::Row;
use crate::state::{DriveArea, PaneKind};
use crate::ui::drag::DragPayload;

/// Số mục tối đa duyệt khi tính dung lượng những gì được thả vào.
const FS_SCAN_LIMIT: u32 = 1_000_000;

impl PeaDriveApp {
    // ── Điều kiện thả ─────────────────────────────────────────────────────

    /// Lý do khung Drive không nhận tải lên vào thư mục đang mở (None = nhận được).
    /// Cũng dùng cho lớp phủ phản hồi.
    pub(crate) fn drive_drop_block_reason(&self) -> Option<&'static str> {
        self.drive_drop_block_reason_for(None)
    }

    /// Như trên, nhưng `dest` là dòng thư mục được thả lên (None = thư mục đang mở).
    pub(crate) fn drive_drop_block_reason_for(&self, dest: Option<u32>) -> Option<&'static str> {
        let lang = self.lang;
        if self.link_mode {
            Some(t(lang, Key::DropBlockedLink))
        } else if self.area != DriveArea::MyDrive {
            Some(t(lang, Key::DropBlockedArea))
        } else if !self
            .drive_folder_writable(dest.or_else(|| self.current_drive_path().last().copied()))
        {
            Some(t(lang, Key::DropBlockedViewOnly))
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
            PaneKind::Drive => !self.in_trash(),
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
        if !self.drive_can_add() {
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
            let outcome = picked_paths(prompt.await);
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(Some(paths)) => this.drop_external_files(paths, None, window, cx),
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
        if let Some(reason) = self.drive_drop_block_reason_for(dest_folder) {
            window.push_notification(Notification::warning(reason), cx);
            return;
        }
        if paths.is_empty() {
            return;
        }

        // Chốt tài khoản và nơi đến ngay lúc thả: người dùng có thể đi chỗ khác trong lúc quét.
        let account = self.data.active_account().email.clone();
        let dest = self.drive_dest_name(dest_folder);
        self.scanning += 1;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { scan_paths(&paths, FS_SCAN_LIMIT) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.scanning -= 1;
                cx.notify();
                // Tài khoản bị gỡ trong lúc quét thì bỏ.
                if !this.data.has_account(&account) {
                    return;
                }
                for (name, size) in &found {
                    this.data
                        .enqueue(name.clone(), Direction::Upload, account.clone(), *size);
                }
                let message = queued_to(this.lang, &items(this.lang, found.len()), &dest);
                window.push_notification(Notification::success(message), cx);
            });
        })
        .detach();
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
                let target = DownloadTarget {
                    label: self.local_dest_name(dest_folder),
                    writable: self.local_folder_writable(folder),
                };
                self.begin_download(rows, target, window, cx);
            }
            PaneKind::Drive => {
                if let Some(reason) = self.drive_drop_block_reason_for(dest_folder) {
                    window.push_notification(Notification::warning(reason), cx);
                    return;
                }
                let account = self.data.active_account().email.clone();
                for row in &rows {
                    let total = if row.is_folder() {
                        self.data.local_folder_size(row.id)
                    } else {
                        row.size.unwrap_or(0)
                    };
                    self.data
                        .enqueue(row.name.clone(), Direction::Upload, account.clone(), total);
                }
                let dest = self.drive_dest_name(dest_folder);
                let message = queued_to(lang, &items(lang, rows.len()), &dest);
                window.push_notification(Notification::success(message), cx);
            }
        }
        cx.notify();
    }
}

/// Tên + dung lượng của từng mục được thả vào; `limit` là tổng số mục con được duyệt.
fn scan_paths(paths: &[PathBuf], mut limit: u32) -> Vec<(String, u64)> {
    paths
        .iter()
        .map(|path| {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned();
            (name, fs_size(path, &mut limit))
        })
        .collect()
}

/// Tổng dung lượng một tệp / thư mục thật trên máy. Liên kết tượng trưng BÊN TRONG thư mục không
/// được đi theo (tránh đếm lặp và vòng lặp vô tận).
fn fs_size(root: &Path, limit: &mut u32) -> u64 {
    let Ok(meta) = std::fs::metadata(root) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    let mut total = 0u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if *limit == 0 {
                return total;
            }
            *limit -= 1;
            // `file_type` / `metadata` của `DirEntry` không đi theo liên kết tượng trưng.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                total += entry.metadata().map_or(0, |m| m.len());
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::scan_paths;

    #[test]
    fn scanning_adds_up_nested_files_and_skips_links() {
        let root = std::env::temp_dir().join(format!("peadrive-scan-{}", std::process::id()));
        let nested = root.join("day 1").join("cam a");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(root.join("notes.txt"), [0u8; 10]).unwrap();
        std::fs::write(nested.join("clip.mov"), [0u8; 1000]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&root, nested.join("loop")).unwrap();

        let found = scan_paths(&[root.clone(), root.join("notes.txt")], 100);
        assert_eq!(found[0].1, 1010);
        assert_eq!(found[1], ("notes.txt".to_string(), 10));
        // Hết hạn mức thì dừng, không lỗi.
        assert!(scan_paths(std::slice::from_ref(&root), 1)[0].1 <= 10);

        std::fs::remove_dir_all(&root).unwrap();
    }
}
