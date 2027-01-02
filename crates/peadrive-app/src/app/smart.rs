//! Smart Upload: bật / dừng theo dõi thư mục. Việc "phát hiện tệp mới" ở bản mock nằm trong
//! `MockData::tick_smart_upload`; bản thật thay bằng bộ theo dõi hệ thống tệp.

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::{DestRoot, SmartConfig, SmartDest};
use crate::i18n::{Key, smart_started, smart_stopped, t};
use crate::ui::smart_form::SmartUploadForm;

impl PeaDriveApp {
    pub(crate) fn toggle_smart_menu(&mut self, cx: &mut Context<Self>) {
        self.smart_menu_open = !self.smart_menu_open;
        if self.smart_menu_open {
            self.account_menu_open = false;
        }
        cx.notify();
    }

    /// Các nơi đến chọn được trong modal Smart Upload, kèm vị trí chọn sẵn: thư mục đang mở (nếu tải
    /// lên được vào đó), không thì thư mục đang mở trong "Drive của tôi".
    pub(crate) fn smart_dest_choices(&self) -> (Vec<SmartDest>, usize) {
        let mut choices = vec![SmartDest::default()];
        for (mine, root) in [(true, DestRoot::MyDrive), (false, DestRoot::Shared)] {
            choices.extend(
                self.data
                    .writable_folders(mine)
                    .into_iter()
                    .map(|(id, names)| SmartDest {
                        folder: Some(id),
                        root,
                        names,
                    }),
            );
        }
        let editable = self.drive_can_add();
        let current = if editable {
            self.drive_folder()
        } else {
            self.my_path.last().copied()
        };
        if let Some(ix) = choices.iter().position(|d| d.folder == current) {
            return (choices, ix);
        }
        // Thư mục trong link không thuộc hai cây trên: đưa lên đầu danh sách.
        if let Some(link) = self.active_link().filter(|_| editable) {
            let names = std::iter::once(link.root)
                .chain(link.path.iter().copied())
                .filter_map(|id| self.data.drive_item(id).map(|item| item.name.clone()))
                .collect();
            let dest = SmartDest {
                folder: current,
                root: DestRoot::Link,
                names,
            };
            choices.insert(0, dest);
        }
        (choices, 0)
    }

    /// Bấm "Bắt đầu theo dõi" trong modal. Trả về `false` (giữ modal mở) nếu cấu hình chưa hợp lệ.
    /// Nạp cây thư mục ghi được rồi cập nhật ô "Thư mục đích" của hộp thoại đang mở.
    pub(crate) fn load_smart_folders(
        &mut self,
        form: Entity<SmartUploadForm>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.call_account(
            window,
            cx,
            |s| async move { s.writable_folders().await },
            move |this, result, window, cx| match result {
                Ok(folders) => {
                    this.data.set_folder_choices(folders);
                    let choices = this.smart_dest_choices();
                    form.update(cx, |form, cx| form.set_choices(choices, window, cx));
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
    }

    /// Bật theo dõi một thư mục. Trả `false` nếu thiếu thông tin (giữ hộp thoại mở).
    pub(crate) fn start_smart_upload(
        &mut self,
        config: SmartConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let lang = self.lang;
        let Some(source) = config.source.filter(|s| !s.trim().is_empty()) else {
            window.push_notification(Notification::warning(t(lang, Key::ErrNoSource)), cx);
            return false;
        };
        let source = source.trim().to_string();
        if config.kinds.is_empty() {
            window.push_notification(Notification::warning(t(lang, Key::ErrNoFormat)), cx);
            return false;
        }
        if self.data.watches.iter().any(|w| w.path == source) {
            window.push_notification(Notification::warning(t(lang, Key::ErrAlreadyWatching)), cx);
            return false;
        }
        let dest = config.dest;
        let folder_id = match dest.folder {
            None => "root".to_string(),
            Some(id) => match self.data.drive_item(id) {
                Some(item) => item.drive_id.clone(),
                None => return false,
            },
        };
        let kinds = config.kinds;
        self.call_account(
            window,
            cx,
            move |s| async move {
                let started = s
                    .smart_start(&folder_id, vec![source.clone()], kinds)
                    .await?;
                Ok((started, source))
            },
            move |this, result, window, cx| match result {
                Ok((started, source)) => {
                    this.data.remember_watch(&started.items, &source, dest);
                    let message = smart_started(this.lang, &source);
                    window.push_notification(Notification::success(message), cx);
                    for warning in started.warnings {
                        window.push_notification(Notification::warning(warning), cx);
                    }
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
        true
    }

    pub(crate) fn stop_watch(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self
            .data
            .watches
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.path.clone())
        else {
            return;
        };
        self.call_app(
            window,
            cx,
            move |s| async move { s.smart_stop(Some(&id.to_string())) },
            move |this, result, window, cx| match result {
                Ok(_) => {
                    this.data.stop_watch(id);
                    let message = smart_stopped(this.lang, &path);
                    window.push_notification(Notification::info(message), cx);
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
    }

    pub(crate) fn stop_all_watches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.smart_menu_open = false;
        let paths: Vec<String> = self.data.watches.iter().map(|w| w.path.clone()).collect();
        self.call_app(
            window,
            cx,
            |s| async move { s.smart_stop(None) },
            move |this, result, window, cx| match result {
                Ok(_) => {
                    this.data.stop_all_watches();
                    for path in paths {
                        let message = smart_stopped(this.lang, &path);
                        window.push_notification(Notification::info(message), cx);
                    }
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
        cx.notify();
    }
}
