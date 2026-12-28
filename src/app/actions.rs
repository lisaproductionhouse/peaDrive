//! Thao tác file trên dữ liệu giả lập: tạo thư mục, đổi tên, chia sẻ link, thùng rác,
//! khôi phục, xóa vĩnh viễn, tải xuống / tải lên (đưa vào hàng đợi), chọn theo danh sách tên.
//!
//! Mỗi `action_*` tự kiểm tra điều kiện (khu vực, quyền) vì có thể được gọi từ nút, phím tắt hoặc menu
//! chuột phải; thiếu quyền thì báo cho người dùng. Đủ điều kiện mới mở hộp thoại (xem `ui/dialogs.rs`) hoặc ghi vào
//! `self.data`. Khi nối Drive thật chỉ cần thay phần ghi vào `self.data` bằng lời gọi API.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::input::TextareaState;
use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::{Direction, ItemKind};
use crate::i18n::{
    Key, fallback_desc, fallback_title, import_result, items, queued_to, restored, t, tf,
};
use crate::rows::{NameIndex, Row, split_name_list};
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

/// Tệp danh sách tên lớn hơn mức này bị từ chối (một tệp `.txt` bình thường chỉ vài KB).
const MAX_LIST_BYTES: u64 = 2 * 1024 * 1024;

impl PeaDriveApp {
    // ── Điều kiện ─────────────────────────────────────────────────────────

    /// Thư mục Drive này có nhận mục mới không? (`None` = gốc "Drive của tôi").
    pub(crate) fn drive_folder_writable(&self, folder: Option<u32>) -> bool {
        folder.is_none_or(|id| {
            self.data
                .drive_item(id)
                .is_none_or(|item| item.access.can_modify())
        })
    }

    /// Vì sao không thêm được mục (tạo thư mục / tải lên) vào thư mục Drive `folder`? `None` = thêm được.
    /// Thêm được ở "Drive của tôi", link tới thư mục và thư mục trong "Được chia sẻ với tôi", miễn là
    /// có quyền sửa ở đó.
    pub(crate) fn drive_add_block(&self, folder: Option<u32>) -> Option<Key> {
        if self.link_mode {
            match &self.link {
                None => return Some(Key::DropBlockedNoLink),
                Some(link) if !link.is_folder => return Some(Key::DropBlockedFileLink),
                Some(_) => {}
            }
        } else {
            match self.area {
                DriveArea::MyDrive => {}
                DriveArea::SharedWithMe if folder.is_some() => {}
                // Gốc "Được chia sẻ với tôi" chỉ là danh sách, không phải thư mục chứa được tệp.
                DriveArea::SharedWithMe => return Some(Key::DropBlockedSharedRoot),
                _ => return Some(Key::DropBlockedArea),
            }
        }
        (!self.drive_folder_writable(folder)).then_some(Key::DropBlockedViewOnly)
    }

    /// Tạo thư mục / tải lên được vào thư mục Drive đang mở?
    pub(crate) fn drive_can_add(&self) -> bool {
        self.drive_add_block(self.drive_folder()).is_none()
    }

    /// Phím tắt tạo / tải lên bị từ chối: báo lý do nếu là do quyền (link, thư mục được chia sẻ).
    pub(crate) fn explain_add_block(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(
            key @ (Key::DropBlockedViewOnly
            | Key::DropBlockedFileLink
            | Key::DropBlockedSharedRoot),
        ) = self.drive_add_block(self.drive_folder())
        {
            window.push_notification(Notification::warning(t(self.lang, key)), cx);
        }
    }

    /// Các mục đang chọn ở khung Drive có mục chỉ được xem => báo và trả về `true`.
    fn deny_view_only(&self, rows: &[Row], window: &mut Window, cx: &mut Context<Self>) -> bool {
        let denied = rows.iter().any(|r| !r.can_modify);
        if denied {
            let message = t(self.lang, Key::ToastViewOnlyItem);
            window.push_notification(Notification::warning(message), cx);
        }
        denied
    }

    /// Tạo thư mục được trong thư mục máy tính đang mở?
    pub(crate) fn local_can_add(&self) -> bool {
        !self.local_show_drives && self.local_folder_writable(self.local_path.last().copied())
    }

    /// Đang xem thùng rác?
    pub(crate) fn in_trash(&self) -> bool {
        !self.link_mode && self.area == DriveArea::Trash
    }

    // ── Tạo thư mục ───────────────────────────────────────────────────────

    pub(crate) fn action_new_folder(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let allowed = match kind {
            PaneKind::Drive => self.drive_can_add(),
            PaneKind::Local => self.local_can_add(),
        };
        if !allowed {
            if kind == PaneKind::Drive {
                self.explain_add_block(window, cx);
            }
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
        let default_name = t(lang, Key::DefaultFolderName).to_string();
        let select_to = default_name.len();
        self.open_name_dialog(
            window,
            cx,
            t(lang, Key::NewFolder).to_string(),
            None,
            t(lang, Key::Create),
            t(lang, Key::Cancel),
            default_name,
            select_to,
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
                let parent = self.drive_folder();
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
        let allowed = match kind {
            PaneKind::Drive => !self.in_trash(),
            PaneKind::Local => !self.local_show_drives,
        };
        if !allowed {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(kind, cx);
        let [row] = rows.as_slice() else {
            return;
        };
        match kind {
            PaneKind::Drive => {
                if self.deny_view_only(&rows, window, cx) {
                    return;
                }
            }
            PaneKind::Local if !row.can_modify => return,
            PaneKind::Local => {}
        }
        let id = row.id;
        let current = row.name.clone();
        // Với tệp chỉ bôi đen phần tên, giữ nguyên đuôi (như Explorer / Finder).
        let select_to = match row.kind {
            ItemKind::Folder => current.len(),
            _ => current
                .rfind('.')
                .filter(|&dot| dot > 0)
                .unwrap_or(current.len()),
        };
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
            select_to,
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
        // Giữ nguyên tên thì chỉ đóng hộp thoại, không báo "đã đổi tên".
        let unchanged = match kind {
            PaneKind::Drive => self.data.drive_item(id).is_some_and(|i| i.name == name),
            PaneKind::Local => self.data.local_entry(id).is_some_and(|e| e.name == name),
        };
        if unchanged {
            return true;
        }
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
    ) -> std::result::Result<(), &'static str> {
        let lang = self.lang;
        if let Some(key) = name_error(kind, name) {
            return Err(t(lang, key));
        }
        if kind == PaneKind::Local {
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
        if self.in_trash() {
            return;
        }
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() || self.deny_view_only(&rows, window, cx) {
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
        if self.in_trash() {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() || self.deny_view_only(&rows, window, cx) {
            return;
        }
        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        let count = items(lang, ids.len());

        let on_ok: ConfirmFn = Rc::new({
            let count = count.clone();
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                this.data.trash_drive_items(&ids);
                this.drive_list.selected.clear();
                this.prune_paths();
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
        if !self.in_trash() {
            return;
        }
        let lang = self.lang;
        let rows = self.selected_rows(PaneKind::Drive, cx);
        if rows.is_empty() {
            return;
        }
        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        let moved = self.data.restore_drive_items(&ids);
        self.drive_list.selected.clear();
        let message = restored(lang, &items(lang, ids.len()), moved);
        window.push_notification(Notification::success(message), cx);
        cx.notify();
    }

    pub(crate) fn action_delete_forever(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.in_trash() {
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
                this.prune_paths();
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

    /// Dọn sạch thùng rác (xác nhận trước).
    pub(crate) fn action_empty_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.in_trash() {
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
                this.prune_paths();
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

    /// Sau khi xóa / bỏ vào thùng rác: đường dẫn đang mở không được trỏ vào thư mục không còn nữa.
    fn prune_paths(&mut self) {
        let mine = self.data.live_path_len(&self.my_path);
        self.my_path.truncate(mine);
        let shared = self.data.live_path_len(&self.shared_path);
        self.shared_path.truncate(shared);
        if let Some(link) = self.link.as_mut() {
            let live = self.data.live_path_len(&link.path);
            link.path.truncate(live);
        }
    }

    // ── Tải xuống / tải lên (đưa vào hàng đợi) ────────────────────────────

    /// Tải các mục Drive đang chọn về máy: vào thư mục đang mở ở khung Máy tính (chế độ 2 cột)
    /// hoặc thư mục tải về mặc định (chế độ 1 cột).
    pub(crate) fn action_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash() {
            return;
        }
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
        folder.is_none_or(|id| {
            self.data
                .local_entry(id)
                .is_none_or(|entry| entry.writable)
        })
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
                self.data.folder_size(row.id)
            } else {
                row.size.unwrap_or(0)
            };
            self.data
                .enqueue(row.name.clone(), Direction::Download, account.clone(), total);
        }
        let message = queued_to(lang, &items(lang, rows.len()), dest_label);
        window.push_notification(Notification::success(message), cx);
        cx.notify();
    }

    /// Tải các mục đang chọn ở khung Máy tính lên thư mục Drive đang mở.
    pub(crate) fn action_upload_local(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Chỉ khi cả hai khung đang hiện: vùng chọn của khung đã ẩn không được tác động.
        if !self.layout.is_dual() || self.local_show_drives {
            return;
        }
        if !self.drive_can_add() {
            self.explain_add_block(window, cx);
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
            self.data
                .enqueue(row.name.clone(), Direction::Upload, account.clone(), total);
        }
        let message = tf(lang, Key::ToastQueued, &items(lang, rows.len()));
        window.push_notification(Notification::success(message), cx);
        cx.notify();
    }

    // ── Chọn theo danh sách tên (.txt) ────────────────────────────────────

    pub(crate) fn action_import_list(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == PaneKind::Local && self.local_show_drives {
            return;
        }
        self.open_import_dialog(kind, window, cx);
    }

    /// Nút "Chọn tệp .txt…" trong hộp thoại: đọc tệp (chạy nền) rồi đổ nội dung vào ô nhập.
    pub(crate) fn action_import_pick(
        &mut self,
        state: Entity<TextareaState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t(lang, Key::PickTxt).into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let outcome = match picked_paths(prompt.await) {
                Ok(paths) => {
                    let Some(path) = paths.and_then(|p| p.into_iter().next()) else {
                        return;
                    };
                    cx.background_executor()
                        .spawn(async move { read_name_list(&path) })
                        .await
                }
                Err(()) => Err(Key::ErrPicker),
            };
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(text) => state.update(cx, |state, cx| state.set_value(text, window, cx)),
                Err(key) => {
                    window.push_notification(Notification::error(t(this.lang, key)), cx);
                }
            });
        })
        .detach();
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
        let wanted = split_name_list(text);
        if wanted.is_empty() {
            window.push_notification(Notification::warning(t(lang, Key::ToastImportEmpty)), cx);
            return false;
        }

        let rows = self.rows(kind, cx);
        let index = NameIndex::new(&rows);
        let mut matched: Vec<u32> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        for name in &wanted {
            let hits = index.find(name);
            if hits.is_empty() {
                missing.push(name.clone());
            } else {
                matched.extend(hits);
            }
        }

        let total = wanted.len();
        let list = self.pane_list_mut(kind);
        list.selected = matched.into_iter().collect();
        // Cuộn tới dòng khớp đầu tiên để người dùng thấy kết quả ngay.
        let first = rows.iter().position(|r| list.selected.contains(&r.id));
        list.anchor = first.map(|ix| rows[ix].id);
        list.cursor = list.anchor;
        if let Some(ix) = first {
            list.scroll.scroll_to_item(ix, ScrollStrategy::Center);
        }

        let message = import_result(lang, total - missing.len(), total, &missing);
        let note = if missing.is_empty() {
            Notification::success(message)
        } else {
            Notification::warning(message)
        };
        window.push_notification(note, cx);
        cx.notify();
        true
    }
}

/// Lỗi của một tên mới (chưa xét trùng tên).
fn name_error(kind: PaneKind, name: &str) -> Option<Key> {
    if name.is_empty() {
        return Some(Key::ErrEmptyName);
    }
    if name == "." || name == ".." {
        return Some(Key::ErrDotName);
    }
    if name.chars().any(char::is_control) {
        return Some(Key::ErrInvalidName);
    }
    if kind == PaneKind::Local {
        if name.chars().any(|c| INVALID_LOCAL_CHARS.contains(&c)) {
            return Some(Key::ErrInvalidName);
        }
        // Windows tự bỏ dấu chấm ở cuối tên.
        if name.ends_with('.') {
            return Some(Key::ErrDotName);
        }
    }
    None
}

/// Kết quả của `cx.prompt_for_paths`: `Ok(None)` = người dùng bấm Hủy,
/// `Err` = không mở được hộp thoại của hệ điều hành.
pub(crate) fn picked_paths<E, F>(
    outcome: std::result::Result<std::result::Result<Option<Vec<PathBuf>>, F>, E>,
) -> std::result::Result<Option<Vec<PathBuf>>, ()> {
    match outcome {
        Ok(Ok(paths)) => Ok(paths),
        _ => Err(()),
    }
}

fn read_name_list(path: &Path) -> std::result::Result<String, Key> {
    let file = std::fs::File::open(path).map_err(|_| Key::ErrReadFile)?;
    let mut bytes = Vec::new();
    file.take(MAX_LIST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Key::ErrReadFile)?;
    if bytes.len() as u64 > MAX_LIST_BYTES {
        return Err(Key::ErrFileTooLarge);
    }
    decode_text(&bytes).ok_or(Key::ErrReadFile)
}

/// UTF-8 (có hoặc không BOM) hoặc UTF-16 có BOM (kiểu "Unicode" của Notepad).
fn decode_text(bytes: &[u8]) -> Option<String> {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => decode_utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => decode_utf16(rest, u16::from_be_bytes),
        _ => {
            let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            std::str::from_utf8(body).ok().map(str::to_string)
        }
    }
}

fn decode_utf16(bytes: &[u8], word: fn([u8; 2]) -> u16) -> Option<String> {
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| word([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units).ok()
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

#[cfg(test)]
mod tests {
    // Không `use super::*`: `gpui_kit::*` kéo theo macro `test` của GPUI, che mất `#[test]` chuẩn.
    use super::{Key, PaneKind, decode_text, name_error};

    #[test]
    fn names_are_checked_per_pane() {
        assert_eq!(name_error(PaneKind::Drive, ""), Some(Key::ErrEmptyName));
        assert_eq!(name_error(PaneKind::Drive, ".."), Some(Key::ErrDotName));
        assert_eq!(name_error(PaneKind::Drive, "a\nb"), Some(Key::ErrInvalidName));
        // Drive cho phép ký tự mà Windows cấm.
        assert_eq!(name_error(PaneKind::Drive, "Ngày 1/3: nháp."), None);
        assert_eq!(name_error(PaneKind::Local, "a/b"), Some(Key::ErrInvalidName));
        assert_eq!(name_error(PaneKind::Local, "nháp."), Some(Key::ErrDotName));
        assert_eq!(name_error(PaneKind::Local, "Nháp 2.txt"), None);
    }

    #[test]
    fn list_files_may_be_utf8_or_utf16() {
        let text = "Cảnh 1.mov\nCảnh 2.mov";
        let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
        utf8_bom.extend_from_slice(text.as_bytes());
        let mut utf16le = vec![0xFF, 0xFE];
        utf16le.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let mut utf16be = vec![0xFE, 0xFF];
        utf16be.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
        for bytes in [text.as_bytes().to_vec(), utf8_bom, utf16le, utf16be] {
            assert_eq!(decode_text(&bytes).as_deref(), Some(text));
        }
        // Tệp nhị phân và UTF-16 bị cụt đều bị từ chối.
        assert_eq!(decode_text(&[0x50, 0x4B, 0x03, 0x04, 0xC3]), None);
        assert_eq!(decode_text(&[0xFF, 0xFE, 0x41]), None);
    }
}
