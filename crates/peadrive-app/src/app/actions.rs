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

use peadrive_core::service::DownloadRequest;

use super::PeaDriveApp;
use super::settings::dir_is_writable;
use crate::data::ItemKind;
use crate::i18n::{
    Key, fallback_desc, fallback_title, import_result, items, restored, t, tf, queued_to,
};
use crate::rows::{NameIndex, Row, split_name_list};
use crate::state::{DriveArea, PaneKind};
use crate::ui::dialogs::{ConfirmFn, NameSubmit};

#[derive(Clone, Copy)]
enum FileOp {
    /// Bỏ vào thùng rác.
    Trash,
    Restore,
    /// Xoá vĩnh viễn.
    Delete,
}

/// Nơi một lượt tải xuống sẽ ghi.
pub(crate) struct DownloadTarget {
    /// Đường dẫn trên máy sẽ lưu vào.
    pub(crate) path: String,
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
            // Bản public chỉ sửa được tệp do chính peaDrive tạo (scope `drive.file`), như bản cũ.
            let key = if cfg!(feature = "full-drive") {
                Key::ToastViewOnlyItem
            } else {
                Key::ToastAppOnly
            };
            let message = t(self.lang, key);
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
        let created = tf(lang, Key::ToastFolderCreated, &name);
        match kind {
            PaneKind::Drive => {
                let parent = self
                    .drive_folder()
                    .and_then(|id| self.data.drive_item(id))
                    .map(|item| item.drive_id.clone())
                    .unwrap_or_else(|| "root".to_string());
                self.call_account(
                    window,
                    cx,
                    move |s| async move { s.mkdir(&name, &parent).await },
                    move |this, result, window, cx| match result {
                        Ok(_) => {
                            window.push_notification(Notification::success(created), cx);
                            this.refresh_listing(window, cx);
                        }
                        Err(err) => this.notify_error(&err, window, cx),
                    },
                );
            }
            PaneKind::Local => {
                let Some(parent) = self
                    .data
                    .local_folder_id(self.local_volume, self.local_path.last().copied())
                    .and_then(|folder| self.data.local_path_of(folder))
                else {
                    return false;
                };
                self.call_app(
                    window,
                    cx,
                    move |s| async move { s.local_mkdir(&parent, &name).await },
                    move |this, result, window, cx| match result {
                        Ok(_) => {
                            window.push_notification(Notification::success(created), cx);
                            this.refresh_local(window, cx);
                        }
                        Err(err) => this.notify_error(&err, window, cx),
                    },
                );
            }
        }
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
        let renamed = tf(lang, Key::ToastRenamed, &name);
        match kind {
            PaneKind::Drive => {
                let Some(drive_id) = self.data.drive_item(id).map(|i| i.drive_id.clone()) else {
                    return true;
                };
                self.call_account(
                    window,
                    cx,
                    move |s| async move { s.rename(&drive_id, &name).await.map(|()| name) },
                    move |this, result, window, cx| match result {
                        Ok(name) => {
                            this.data.rename_drive_item(id, &name);
                            window.push_notification(Notification::success(renamed), cx);
                            this.refresh_listing(window, cx);
                        }
                        Err(err) => this.notify_error(&err, window, cx),
                    },
                );
            }
            PaneKind::Local => {
                let Some(path) = self.data.local_entry(id).map(|e| e.path.clone()) else {
                    return true;
                };
                self.call_app(
                    window,
                    cx,
                    move |s| async move { s.local_rename(&path, &name).await },
                    move |this, result, window, cx| match result {
                        Ok(_) => {
                            window.push_notification(Notification::success(renamed), cx);
                            this.refresh_local(window, cx);
                        }
                        Err(err) => this.notify_error(&err, window, cx),
                    },
                );
            }
        }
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
        let targets: Vec<(String, String)> = rows
            .iter()
            .filter_map(|r| {
                let item = self.data.drive_item(r.id)?;
                Some((r.name.clone(), item.drive_id.clone()))
            })
            .collect();
        let lang = self.lang;
        let what = match targets.as_slice() {
            [(name, _)] => format!("“{name}”"),
            _ => items(lang, targets.len()),
        };
        // Như bản cũ: hỏi trước, vì tạo link là cho bất kỳ ai có link đều xem được.
        let on_ok: ConfirmFn = Rc::new(
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                let targets = targets.clone();
                this.call_account(
                    window,
                    cx,
                    move |s| async move {
                        let mut links = Vec::with_capacity(targets.len());
                        for (name, id) in targets {
                            links.push((name, s.share(&id).await?));
                        }
                        Ok(links)
                    },
                    |this, result, window, cx| match result {
                        Ok(links) => this.open_share_dialog(links, window, cx),
                        Err(err) => this.notify_error(&err, window, cx),
                    },
                );
            },
        );
        self.open_confirm_dialog(
            window,
            cx,
            t(lang, Key::ConfirmShareTitle).to_string(),
            tf(lang, Key::ConfirmShareDesc, &what),
            t(lang, Key::CreateLink),
            t(lang, Key::Cancel),
            false,
            on_ok,
        );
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
                let message = tf(this.lang, Key::ToastTrashed, &count);
                this.run_file_op(FileOp::Trash, ids.clone(), message, window, cx);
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
        let message = restored(lang, &items(lang, ids.len()), 0);
        self.run_file_op(FileOp::Restore, ids, message, window, cx);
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
                let message = tf(this.lang, Key::ToastDeleted, &count);
                this.run_file_op(FileOp::Delete, ids.clone(), message, window, cx);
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
                let message = t(this.lang, Key::ToastTrashEmptied).to_string();
                this.run_file_op(FileOp::Delete, ids.clone(), message, window, cx);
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
    fn prune_paths(&mut self, removed: &[u32]) {
        let cut = |path: &mut Vec<u32>| {
            if let Some(ix) = path.iter().position(|id| removed.contains(id)) {
                path.truncate(ix);
            }
        };
        cut(&mut self.my_path);
        cut(&mut self.shared_path);
        if let Some(link) = self.link.as_mut() {
            cut(&mut link.path);
        }
    }

    /// Chạy một thao tác cho từng mục: mục hỏng (vd không đủ quyền) không chặn các mục còn lại.
    fn run_file_op(
        &mut self,
        op: FileOp,
        ids: Vec<u32>,
        success: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let targets: Vec<(u32, String)> = ids
            .iter()
            .filter_map(|&id| Some((id, self.data.drive_item(id)?.drive_id.clone())))
            .collect();
        self.drive_list.selected.clear();
        self.call_account(
            window,
            cx,
            move |s| async move {
                let mut done = Vec::with_capacity(targets.len());
                let mut failure = None;
                for (id, drive_id) in targets {
                    let one = [drive_id];
                    let result = match op {
                        FileOp::Trash => s.delete(&one, false).await,
                        FileOp::Restore => s.restore(&one).await,
                        FileOp::Delete => s.delete(&one, true).await,
                    };
                    match result {
                        Ok(_) => done.push(id),
                        Err(err) => {
                            failure.get_or_insert(err);
                        }
                    }
                }
                Ok((done, failure))
            },
            move |this, result, window, cx| {
                let (done, failure) = match result {
                    Ok(outcome) => outcome,
                    Err(err) => return this.notify_error(&err, window, cx),
                };
                if !done.is_empty() {
                    this.data.remove_drive_items(&done);
                    this.prune_paths(&done);
                }
                match failure {
                    Some(err) => this.notify_error(&err, window, cx),
                    None => window.push_notification(Notification::success(success), cx),
                }
                this.refresh_listing(window, cx);
            },
        );
    }

    /// Phần truyền tải (tải lên / tải xuống) chưa nối vào lõi: báo rõ thay vì giả lập.
    pub(crate) fn not_wired(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.push_notification(Notification::info(t(self.lang, Key::NotWiredYet)), cx);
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
            let path = self
                .data
                .local_folder_id(self.local_volume, self.local_path.last().copied())
                .and_then(|folder| self.data.local_path_of(folder))
                .unwrap_or_else(|| self.data.download_dir.clone());
            DownloadTarget {
                label: self.local_dest_name(None),
                writable: self.local_folder_writable(self.local_path.last().copied())
                    && dir_is_writable(&path),
                path,
            }
        } else {
            DownloadTarget {
                label: self.data.download_dir.clone(),
                writable: self.download_dir_writable(),
                path: self.data.download_dir.clone(),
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
            self.enqueue_downloads(&rows, &target.path, window, cx);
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
        dest: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let requests: Vec<DownloadRequest> = rows
            .iter()
            .filter_map(|r| self.data.drive_item(r.id))
            .filter(|item| !item.drive_id.is_empty())
            .map(|item| DownloadRequest {
                id: item.drive_id.clone(),
                resource_key: item.resource_key.clone(),
            })
            .collect();
        let dest = dest.to_string();
        self.call_app(
            window,
            cx,
            move |s| async move {
                let enqueued = s.download(&requests, &dest).await?;
                Ok((enqueued, dest))
            },
            |this, result, window, cx| match result {
                Ok((enqueued, dest)) => {
                    if enqueued.added > 0 {
                        let what = items(this.lang, enqueued.added);
                        let message = queued_to(this.lang, &what, &dest);
                        window.push_notification(Notification::success(message), cx);
                    }
                    // Mục bị bỏ qua (trùng, không tải được...): nói rõ vài cái đầu.
                    for warning in enqueued.warnings.into_iter().take(3) {
                        window.push_notification(Notification::warning(warning), cx);
                    }
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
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
        if !self.selected_rows(PaneKind::Local, cx).is_empty() {
            self.not_wired(window, cx);
        }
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
