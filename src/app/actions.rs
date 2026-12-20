//! Thao tác file trên dữ liệu giả lập: tạo thư mục, đổi tên, chia sẻ link, thùng rác,
//! khôi phục, xóa vĩnh viễn, tải xuống / tải lên (đưa vào hàng đợi), chọn theo danh sách tên.
//!
//! Mỗi `action_*` quyết định mở hộp thoại nào (xem `ui/dialogs.rs`) và việc cần làm khi người dùng
//! xác nhận. Khi nối Drive thật chỉ cần thay phần ghi vào `self.data` bằng lời gọi API.

use std::rc::Rc;

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::{Direction, TaskStatus, TransferTask};
use crate::i18n::{Key, fallback_desc, fallback_title, import_result, items, queued_to, t, tf};
use crate::rows::{Row, name_matches};
use crate::state::{DriveArea, PaneKind};
use crate::ui::dialogs::{ConfirmFn, NameSubmit};

/// Nơi một lượt tải xuống sẽ ghi.
pub(crate) struct DownloadTarget {
    /// Đường dẫn / tên thư mục hiển thị trong hộp thoại và thông báo.
    pub label: String,
    /// Có quyền ghi không? `false` => hỏi chuyển sang thư mục riêng của app.
    pub writable: bool,
}

/// Ký tự không hợp lệ trong tên tệp / thư mục trên máy tính (Windows).
const INVALID_LOCAL_CHARS: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

impl PeaDriveApp {
    // ── Tạo thư mục ───────────────────────────────────────────────────────

    pub(crate) fn action_new_folder(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == PaneKind::Drive && self.link_mode {
            return;
        }
        let lang = self.lang;
        let submit: NameSubmit = Rc::new(
            move |this: &mut PeaDriveApp,
                  name: String,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>|
                  -> bool { this.create_folder(kind, name, window, cx) },
        );
        self.open_name_dialog(
            window,
            cx,
            t(lang, Key::NewFolder).to_string(),
            None,
            t(lang, Key::Create),
            t(lang, Key::Cancel),
            t(lang, Key::DefaultFolderName).to_string(),
            submit,
        );
    }

    fn create_folder(
        &mut self,
        kind: PaneKind,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let lang = self.lang;
        let name = name.trim().to_string();
        if let Err(message) = self.check_name(kind, &name, None) {
            window.push_notification(Notification::error(message), cx);
            return false;
        }
        match kind {
            PaneKind::Drive => {
                let parent = self.current_drive_path().last().copied();
                self.data.create_drive_folder(parent, name.clone());
            }
            PaneKind::Local => {
                let parent = self.local_path.last().copied();
                self.data
                    .create_local_folder(self.local_volume, parent, name.clone());
            }
        }
        let message = tf(lang, Key::ToastFolderCreated, &name);
        window.push_notification(Notification::success(message), cx);
        cx.notify();
        true
    }

    // ── Đổi tên ───────────────────────────────────────────────────────────

    pub(crate) fn action_rename(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == PaneKind::Drive && self.link_mode {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(kind, cx);
        let Some(row) = rows.first() else {
            return;
        };
        if rows.len() != 1 || !row.can_modify {
            return;
        }
        let id = row.id;
        let current = row.name.clone();
        let submit: NameSubmit = Rc::new(
            move |this: &mut PeaDriveApp,
                  name: String,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>|
                  -> bool { this.rename_item(kind, id, name, window, cx) },
        );
        self.open_name_dialog(
            window,
            cx,
            t(lang, Key::Rename).to_string(),
            None,
            t(lang, Key::Save),
            t(lang, Key::Cancel),
            current,
            submit,
        );
    }

    fn rename_item(
        &mut self,
        kind: PaneKind,
        id: u32,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let lang = self.lang;
        let name = name.trim().to_string();
        if let Err(message) = self.check_name(kind, &name, Some(id)) {
            window.push_notification(Notification::error(message), cx);
            return false;
        }
        match kind {
            PaneKind::Drive => self.data.rename_drive_item(id, name.clone()),
            PaneKind::Local => self.data.rename_local_entry(id, name.clone()),
        }
        let message = tf(lang, Key::ToastRenamed, &name);
        window.push_notification(Notification::success(message), cx);
        cx.notify();
        true
    }

    /// Kiểm tra tên hợp lệ. Drive cho phép trùng tên; máy tính thì không (và cấm ký tự đặc biệt).
    fn check_name(
        &self,
        kind: PaneKind,
        name: &str,
        exclude: Option<u32>,
    ) -> Result<(), &'static str> {
        let lang = self.lang;
        if name.is_empty() {
            return Err(t(lang, Key::ErrEmptyName));
        }
        if kind == PaneKind::Local {
            if name.chars().any(|c| INVALID_LOCAL_CHARS.contains(&c)) {
                return Err(t(lang, Key::ErrInvalidName));
            }
            let parent = self.local_path.last().copied();
            if self
                .data
                .local_name_exists(self.local_volume, parent, name, exclude)
            {
                return Err(t(lang, Key::ErrNameExists));
            }
        }
        Ok(())
    }

    // ── Chia sẻ link ──────────────────────────────────────────────────────

    pub(crate) fn action_share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_mode {
            return;
        }
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() || rows.iter().any(|r| !r.can_modify) {
            return;
        }
        let links: Vec<(String, String)> = rows
            .iter()
            .map(|r| (r.name.clone(), mock_share_link(r)))
            .collect();
        self.open_share_dialog(links, window, cx);
    }

    // ── Thùng rác ─────────────────────────────────────────────────────────

    pub(crate) fn action_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_mode {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() || rows.iter().any(|r| !r.can_modify) {
            return;
        }
        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        let count = items(lang, ids.len());

        let on_ok: ConfirmFn = Rc::new({
            let count = count.clone();
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                this.data.set_trashed(&ids, true);
                this.drive_list.selected.clear();
                let message = tf(this.lang, Key::ToastTrashed, &count);
                window.push_notification(Notification::success(message), cx);
                cx.notify();
            }
        });
        self.open_confirm_dialog(
            window,
            cx,
            tf(lang, Key::ConfirmTrashTitle, &count),
            t(lang, Key::ConfirmTrashDesc).to_string(),
            t(lang, Key::MoveToTrash),
            t(lang, Key::Cancel),
            false,
            on_ok,
        );
    }

    pub(crate) fn action_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_mode {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() {
            return;
        }
        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        self.data.set_trashed(&ids, false);
        self.drive_list.selected.clear();
        let message = tf(lang, Key::ToastRestored, &items(lang, ids.len()));
        window.push_notification(Notification::success(message), cx);
        cx.notify();
    }

    pub(crate) fn action_delete_forever(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_mode {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() {
            return;
        }
        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        let count = items(lang, ids.len());

        let on_ok: ConfirmFn = Rc::new({
            let count = count.clone();
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                this.data.delete_drive_items(&ids);
                this.drive_list.selected.clear();
                let message = tf(this.lang, Key::ToastDeleted, &count);
                window.push_notification(Notification::success(message), cx);
                cx.notify();
            }
        });
        self.open_confirm_dialog(
            window,
            cx,
            tf(lang, Key::ConfirmDeleteTitle, &count),
            t(lang, Key::ConfirmDeleteDesc).to_string(),
            t(lang, Key::DeleteForever),
            t(lang, Key::Cancel),
            true,
            on_ok,
        );
    }

    // ── Tải xuống / tải lên (đưa vào hàng đợi) ────────────────────────────

    /// Tải các mục Drive đang chọn về máy: vào thư mục đang mở ở khung Máy tính (chế độ 2 cột)
    /// hoặc thư mục tải về mặc định (chế độ 1 cột).
    pub(crate) fn action_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() {
            return;
        }
        let target = self.download_target();
        self.begin_download(rows, target, window, cx);
    }

    /// Nơi nút "Tải xuống" sẽ ghi.
    pub(crate) fn download_target(&self) -> DownloadTarget {
        if self.layout.is_dual() && !self.local_show_drives {
            DownloadTarget {
                label: self.local_dest_name(None),
                writable: self.local_folder_writable(self.local_path.last().copied()),
            }
        } else {
            DownloadTarget {
                label: self.data.download_dir.clone(),
                writable: self.download_dir_writable(),
            }
        }
    }

    /// Thư mục cục bộ (mock) có quyền ghi không? Gốc ổ đĩa coi như ghi được.
    pub(crate) fn local_folder_writable(&self, folder: Option<u32>) -> bool {
        match folder {
            Some(id) => self
                .data
                .local_entry(id)
                .map(|entry| entry.writable)
                .unwrap_or(true),
            None => true,
        }
    }

    /// Bắt đầu một lượt tải xuống. Ghi được thì đưa vào hàng đợi ngay; không có quyền ghi thì mở
    /// Modal xác nhận: lưu vào thư mục riêng của app (thư mục dự phòng) hay hủy.
    pub(crate) fn begin_download(
        &mut self,
        rows: Vec<Row>,
        target: DownloadTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if target.writable {
            self.enqueue_downloads(&rows, &target.label, window, cx);
            return;
        }

        let lang = self.lang;
        let fallback = self.data.fallback_dir.clone();
        let on_ok: ConfirmFn = Rc::new({
            let fallback = fallback.clone();
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                this.enqueue_downloads(&rows, &fallback, window, cx);
            }
        });
        self.open_confirm_dialog(
            window,
            cx,
            fallback_title(lang, &target.label),
            fallback_desc(lang, &fallback),
            t(lang, Key::FallbackUse),
            t(lang, Key::Cancel),
            false,
            on_ok,
        );
    }

    /// Thêm một tác vụ tải xuống cho mỗi mục và báo lại nơi đến.
    fn enqueue_downloads(
        &mut self,
        rows: &[Row],
        dest_label: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let account = self.data.active_account().email.clone();
        for row in rows {
            let total = if row.is_folder() {
                self.drive_folder_total(row.id)
            } else {
                row.size.unwrap_or(0)
            };
            self.enqueue(row.name.clone(), Direction::Download, account.clone(), total);
        }
        let message = queued_to(lang, &items(lang, rows.len()), dest_label);
        window.push_notification(Notification::success(message), cx);
        cx.notify();
    }

    /// Tải các mục đang chọn ở khung Máy tính lên thư mục Drive đang mở.
    pub(crate) fn action_upload_local(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drive_area_is_editable() {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(PaneKind::Local, cx);
        if rows.is_empty() {
            return;
        }
        let account = self.data.active_account().email.clone();
        for row in &rows {
            let total = if row.is_folder() {
                self.data.local_folder_size(row.id)
            } else {
                row.size.unwrap_or(0)
            };
            self.enqueue(row.name.clone(), Direction::Upload, account.clone(), total);
        }
        let message = tf(lang, Key::ToastQueued, &items(lang, rows.len()));
        window.push_notification(Notification::success(message), cx);
        cx.notify();
    }

    pub(crate) fn enqueue(&mut self, name: String, direction: Direction, account: String, total: u64) {
        let id = self.data.next_task_id();
        self.data.tasks.push(TransferTask {
            id,
            name,
            direction,
            account,
            total,
            done: 0,
            speed: 0,
            status: TaskStatus::Queued,
        });
    }

    // ── Chọn theo danh sách tên (.txt) ────────────────────────────────────

    pub(crate) fn action_import_list(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_import_dialog(kind, String::new(), window, cx);
    }

    /// Nút "Chọn tệp .txt…" trong hộp thoại.
    /// MOCK: giả lập việc đã chọn một tệp .txt bằng vài tên đang hiển thị + một tên không tồn tại.
    /// Bản thật: mở hộp thoại chọn tệp của hệ điều hành, đọc nội dung rồi truyền vào `open_import_dialog`.
    pub(crate) fn action_import_pick(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.rows(kind, cx);
        let mut lines: Vec<String> = rows
            .iter()
            .filter(|r| !r.is_folder())
            .take(3)
            .map(|r| r.name.clone())
            .collect();
        lines.push("missing_take_07.MOV".to_string());
        self.open_import_dialog(kind, lines.join("\n"), window, cx);
    }

    /// Tick các dòng có tên khớp danh sách. Trả về `false` (giữ hộp thoại mở) nếu danh sách rỗng.
    pub(crate) fn apply_name_list(
        &mut self,
        kind: PaneKind,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let lang = self.lang;

        let mut wanted: Vec<String> = Vec::new();
        for line in text.lines() {
            let name = line.trim();
            if !name.is_empty() && !wanted.iter().any(|w| w.eq_ignore_ascii_case(name)) {
                wanted.push(name.to_string());
            }
        }
        if wanted.is_empty() {
            window.push_notification(Notification::warning(t(lang, Key::ToastImportEmpty)), cx);
            return false;
        }

        let rows = self.rows(kind, cx);
        let mut matched_ids: Vec<u32> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        for name in &wanted {
            let hits: Vec<u32> = rows
                .iter()
                .filter(|r| name_matches(&r.name, name))
                .map(|r| r.id)
                .collect();
            if hits.is_empty() {
                missing.push(name.clone());
            } else {
                matched_ids.extend(hits);
            }
        }

        let list = self.pane_list_mut(kind);
        list.selected = matched_ids.iter().copied().collect();
        list.anchor = matched_ids.first().copied();

        let message = import_result(lang, wanted.len() - missing.len(), wanted.len(), &missing);
        let note = if missing.is_empty() {
            Notification::success(message)
        } else {
            Notification::warning(message)
        };
        window.push_notification(note, cx);
        cx.notify();
        true
    }

    /// Khung Drive có cho tạo thư mục / tải lên không? Không ở Chế độ Link và đang ở "Drive của tôi".
    pub(crate) fn drive_area_is_editable(&self) -> bool {
        !self.link_mode && self.area == DriveArea::MyDrive
    }

    /// Tổng dung lượng một thư mục của khung Drive (nội dung link hoặc Drive của tài khoản).
    pub(crate) fn drive_folder_total(&self, id: u32) -> u64 {
        match &self.link {
            Some(link) => link.folder_size(id),
            None => self.data.folder_size(id),
        }
    }

    /// Dọn sạch thùng rác (xác nhận trước).
    pub(crate) fn action_empty_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_mode {
            return;
        }
        let lang = self.lang;
        let ids = self.data.trashed_ids();
        if ids.is_empty() {
            return;
        }

        let on_ok: ConfirmFn = Rc::new(
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                this.data.delete_drive_items(&ids);
                this.drive_list.selected.clear();
                let message = t(this.lang, Key::ToastTrashEmptied);
                window.push_notification(Notification::success(message), cx);
                cx.notify();
            },
        );
        self.open_confirm_dialog(
            window,
            cx,
            t(lang, Key::ConfirmEmptyTitle).to_string(),
            t(lang, Key::ConfirmDeleteDesc).to_string(),
            t(lang, Key::EmptyTrash),
            t(lang, Key::Cancel),
            true,
            on_ok,
        );
    }
}

/// Link chia sẻ giả lập (định dạng giống link Drive thật).
fn mock_share_link(row: &Row) -> String {
    let token = format!(
        "1pea{:08X}Kq{:04x}",
        row.id.wrapping_mul(2_654_435_761),
        row.id
    );
    if row.is_folder() {
        format!("https://drive.google.com/drive/folders/{token}?usp=sharing")
    } else {
        format!("https://drive.google.com/file/d/{token}/view?usp=sharing")
    }
}
