//! Cầu nối với `peadrive-core`: phiên đăng nhập, tài khoản, nạp danh sách và trạng thái mạng.
//! Lõi chạy trên runtime Tokio riêng; kết quả được đưa về luồng giao diện.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use peadrive_core::auth::AccountList;
use peadrive_core::service::{Location, Readiness, Result, Service, ServiceError, Status};

use super::PeaDriveApp;
use crate::data::{Listing, NetError};
use crate::i18n::{Key, tf};
use crate::state::{Connection, DriveArea, PaneKind};

/// Nhịp hỏi lõi xem còn kết nối tới Drive không (như bản cũ).
const STATUS_EVERY: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Session {
    /// Đang đọc danh sách tài khoản đã lưu.
    Starting,
    SignedOut,
    Ready,
}

impl PeaDriveApp {
    // ── Gọi lõi ───────────────────────────────────────────────────────────

    /// Gọi lõi cho dữ liệu của tài khoản đang dùng: nếu trong lúc chờ đã đổi tài khoản thì bỏ kết quả.
    pub(crate) fn call_account<T, Fut>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        task: impl FnOnce(Arc<Service>) -> Fut,
        done: impl FnOnce(&mut Self, Result<T>, &mut Window, &mut Context<Self>) + 'static,
    ) where
        Fut: Future<Output = Result<T>> + Send + 'static,
        T: Send + 'static,
    {
        let epoch = self.epoch;
        self.call_app(window, cx, task, move |this, result, window, cx| {
            if this.epoch == epoch {
                done(this, result, window, cx);
            }
        });
    }

    /// Gọi lõi cho việc không gắn với tài khoản (trên máy, cập nhật, đăng nhập).
    pub(crate) fn call_app<T, Fut>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        task: impl FnOnce(Arc<Service>) -> Fut,
        done: impl FnOnce(&mut Self, Result<T>, &mut Window, &mut Context<Self>) + 'static,
    ) where
        Fut: Future<Output = Result<T>> + Send + 'static,
        T: Send + 'static,
    {
        let Some(backend) = self.backend.as_ref() else {
            return;
        };
        let future = backend.call(task);
        cx.spawn_in(window, async move |this, cx| {
            let result = future.await;
            let _ = this.update_in(cx, |this, window, cx| {
                done(this, result, window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Lỗi từ lõi: phiên hết hạn thì về màn đăng nhập, bản bị khoá thì hiện màn cập nhật.
    pub(crate) fn core_error(
        &mut self,
        err: &ServiceError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> String {
        match err {
            ServiceError::SignedOut(_) => {
                self.leave_session(window, cx);
                self.login_error = Some(err.to_string().into());
            }
            ServiceError::Outdated => self.check_updates(false, window, cx),
            _ => {}
        }
        err.to_string()
    }

    pub(crate) fn notify_error(
        &mut self,
        err: &ServiceError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = self.core_error(err, window, cx);
        window.push_notification(Notification::error(message), cx);
    }

    // ── Khởi động ─────────────────────────────────────────────────────────

    pub(crate) fn start_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.backend.is_none() {
            self.session = Session::SignedOut;
            cx.notify();
            return;
        }
        self.load_settings(window, cx);
        self.start_status_poll(window, cx);
        self.start_queue_poll(window, cx);
        self.load_local_roots(window, cx);
        self.load_accounts(window, cx);
        self.check_updates(false, window, cx);
    }

    fn start_status_poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let status = backend.call(|s| async move { s.status().await }).await;
                let alive = this.update_in(cx, |this, window, cx| {
                    this.apply_status(status, window, cx);
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor().timer(STATUS_EVERY).await;
            }
        })
        .detach();
    }

    fn apply_status(
        &mut self,
        status: Result<Status>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reconnecting = false;
        let Ok(status) = status else {
            cx.notify();
            return;
        };
        let was_lost = self.connection != Connection::Ready;
        self.connection = match status.readiness {
            Readiness::Offline => Connection::Lost(NetError::Unreachable),
            _ => Connection::Ready,
        };
        if status.blocked && !self.is_update_locked() {
            self.check_updates(false, window, cx);
        }
        // Có mạng lại: nạp lại thứ đang xem.
        if was_lost && self.connection == Connection::Ready {
            self.refresh_listing(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn retry_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reconnecting {
            return;
        }
        self.reconnecting = true;
        cx.notify();
        self.call_app(
            window,
            cx,
            |s| async move { s.status().await },
            |this, status, window, cx| this.apply_status(status, window, cx),
        );
    }

    // ── Đăng nhập & tài khoản ─────────────────────────────────────────────

    pub(crate) fn load_accounts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.call_app(
            window,
            cx,
            |s| async move { s.accounts().await },
            |this, result, window, cx| match result {
                Ok(list) => this.apply_accounts(list, window, cx),
                Err(err) => {
                    let message = this.core_error(&err, window, cx);
                    this.session = Session::SignedOut;
                    this.login_error = Some(message.into());
                }
            },
        );
    }

    /// Đồng bộ danh sách tài khoản với lõi; tài khoản đang dùng đổi thì nạp lại từ đầu.
    pub(crate) fn apply_accounts(
        &mut self,
        list: AccountList,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.data.active_key().map(str::to_string);
        self.data.set_accounts(list);
        let Some(active) = self.data.active_key().map(str::to_string) else {
            self.leave_session(window, cx);
            return;
        };
        let changed = self.session != Session::Ready || before.as_ref() != Some(&active);
        self.session = Session::Ready;
        if changed {
            self.epoch += 1;
            self.data.clear_drive();
            self.reset_account_view(window, cx);
        }
        self.refresh_listing(window, cx);
        self.load_quota(window, cx);
        self.check_restored_tasks(window, cx);
    }

    /// Về màn đăng nhập.
    fn leave_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.epoch += 1;
        self.session = Session::SignedOut;
        // Đăng nhập lại thì hỏi lại về tác vụ dở (hộp thoại cũ vừa bị đóng).
        self.restore_checked = false;
        self.account_menu_open = false;
        self.smart_menu_open = false;
        self.data.clear_drive();
        self.data.tasks.clear();
        self.reset_account_view(window, cx);
        window.close_all_dialogs(cx);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn load_quota(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.data.active_key().map(str::to_string) else {
            return;
        };
        self.call_account(
            window,
            cx,
            |s| async move { s.about().await },
            move |this, result, _, _| {
                if let Ok(about) = result {
                    let total = about.storage_limit.unwrap_or(0);
                    this.data.set_quota(&key, about.storage_usage, total);
                }
            },
        );
    }

    /// Mở trình duyệt để đăng nhập (lần đầu, thêm tài khoản, hoặc đăng nhập lại).
    pub(crate) fn begin_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.backend.is_none() || self.login_waiting {
            return;
        }
        self.login_serial += 1;
        let serial = self.login_serial;
        self.login_waiting = true;
        self.login_error = None;
        cx.notify();
        self.call_app(
            window,
            cx,
            |s| async move {
                match s.login()?.await {
                    Some(result) => result,
                    None => Err(ServiceError::Message("Đăng nhập đã bị huỷ".into())),
                }
            },
            move |this, result, window, cx| {
                if this.login_serial != serial {
                    return;
                }
                this.login_waiting = false;
                match result {
                    Ok(account) => {
                        this.adding_account = false;
                        let message = tf(this.lang, Key::ToastAccountAdded, &account.email);
                        window.push_notification(Notification::success(message), cx);
                        this.load_accounts(window, cx);
                    }
                    Err(err) => this.login_error = Some(err.to_string().into()),
                }
            },
        );
    }

    /// Huỷ lượt đăng nhập đang chờ và đóng lớp "thêm tài khoản".
    pub(crate) fn cancel_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.login_serial += 1;
        self.adding_account = false;
        self.login_error = None;
        if std::mem::take(&mut self.login_waiting) {
            self.call_app(
                window,
                cx,
                |s| async move {
                    s.cancel_login();
                    Ok(())
                },
                |_, _: Result<()>, _, _| {},
            );
        }
        cx.notify();
    }

    // ── Nạp danh sách ─────────────────────────────────────────────────────

    /// Danh sách Drive đang hiển thị (`None` = Link Drive chưa mở link nào).
    pub(crate) fn current_listing(&self) -> Option<Listing> {
        if self.link_mode && self.link.is_none() {
            return None;
        }
        Some(
            self.drive_folder()
                .map_or(Listing::Root(self.area), Listing::Folder),
        )
    }

    pub(crate) fn refresh_listing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session != Session::Ready {
            return;
        }
        let Some(listing) = self.current_listing() else {
            return;
        };
        let (location, folder, resource_key) = match listing {
            Listing::Root(area) => (area_location(area), String::new(), None),
            Listing::Folder(id) => {
                let Some(item) = self.data.drive_item(id) else {
                    return;
                };
                // Thư mục ảo của link tới một tệp: đã có sẵn nội dung.
                if item.drive_id.is_empty() {
                    return;
                }
                let location = if self.link_mode {
                    Location::Link
                } else {
                    Location::My
                };
                (location, item.drive_id.clone(), item.resource_key.clone())
            }
        };
        if !self.data.start_loading(listing) {
            return;
        }
        cx.notify();
        self.call_account(
            window,
            cx,
            move |s| async move {
                s.list_drive(location, &folder, resource_key.as_deref())
                    .await
            },
            move |this, result, window, cx| {
                let had_content = this.data.listing(listing).is_some_and(|s| s.loaded);
                let result = result.map_err(|err| {
                    let message = this.core_error(&err, window, cx);
                    // Đang có danh sách cũ trên màn hình thì lỗi phải báo bằng thông báo.
                    if had_content {
                        window.push_notification(Notification::error(message.clone()), cx);
                    }
                    message
                });
                if this.session == Session::Ready {
                    if this.data.finish_listing(listing, result) {
                        this.refresh_listing(window, cx);
                    }
                    this.apply_reveal(cx);
                }
            },
        );
    }

    /// Chọn và cuộn tới tệp mà link trỏ vào, khi danh sách chứa nó đã về.
    fn apply_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.reveal.as_deref() else {
            return;
        };
        let loaded = self
            .current_listing()
            .and_then(|l| self.data.listing(l))
            .is_some_and(|state| state.loaded && !state.loading);
        if !loaded {
            return;
        }
        let found = self
            .rows(PaneKind::Drive, cx)
            .iter()
            .enumerate()
            .find(|(_, row)| {
                self.data
                    .drive_item(row.id)
                    .is_some_and(|item| item.drive_id == target)
            })
            .map(|(ix, row)| (ix, row.id));
        self.reveal = None;
        if let Some((ix, id)) = found {
            self.drive_list.selected.clear();
            self.drive_list.selected.insert(id);
            self.drive_list.anchor = Some(id);
            self.drive_list.cursor = Some(id);
            self.drive_list.scroll.scroll_to_item(ix, ScrollStrategy::Center);
            cx.notify();
        }
    }

    /// Danh sách ổ đĩa, rồi mở thư mục tải về mặc định ở khung Máy tính.
    fn load_local_roots(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.call_app(
            window,
            cx,
            |s| async move {
                let drives = s.list_local("::drives").await?;
                let default = s.list_local("").await?;
                Ok((drives, default.current_path))
            },
            |this, result, window, cx| match result {
                Ok((drives, default_dir)) => {
                    this.data.set_volumes(drives);
                    let found = this.data.locate_local(&default_dir);
                    if this.data.download_dir.is_empty() && found.is_some() {
                        this.data.download_dir = default_dir;
                    }
                    match found {
                        Some((volume, path)) => {
                            this.local_volume = volume;
                            this.local_path = path;
                            this.local_show_drives = false;
                        }
                        None => this.local_show_drives = true,
                    }
                    this.after_navigation(PaneKind::Local, window, cx);
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
    }

    pub(crate) fn refresh_local(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.local_show_drives {
            // Cập nhật dung lượng trống / ổ mới cắm.
            self.call_app(
                window,
                cx,
                |s| async move { s.list_local("::drives").await },
                |this, result, _, _| {
                    if let Ok(drives) = result {
                        this.data.set_volumes(drives);
                    }
                },
            );
            return;
        }
        let Some(folder) = self
            .data
            .local_folder_id(self.local_volume, self.local_path.last().copied())
        else {
            return;
        };
        let Some(path) = self.data.local_path_of(folder) else {
            return;
        };
        if !self.data.start_local_loading(folder) {
            return;
        }
        cx.notify();
        self.call_app(
            window,
            cx,
            move |s| async move { s.list_local(&path).await },
            move |this, result, window, cx| {
                let result = result.map_err(|err| this.core_error(&err, window, cx));
                if this.data.finish_local_listing(folder, result) {
                    this.refresh_local(window, cx);
                }
            },
        );
    }
}

fn area_location(area: DriveArea) -> Location {
    match area {
        DriveArea::MyDrive => Location::My,
        DriveArea::SharedWithMe => Location::Shared,
        DriveArea::Starred => Location::Starred,
        DriveArea::Trash => Location::Trash,
        DriveArea::Storage => Location::Storage,
    }
}
