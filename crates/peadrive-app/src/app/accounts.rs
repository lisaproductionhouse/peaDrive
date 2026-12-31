//! Đa tài khoản: chuyển, thêm (đăng nhập qua trình duyệt), gỡ.

use std::rc::Rc;

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use peadrive_core::service::SwitchOutcome;

use super::PeaDriveApp;
use crate::i18n::{Key, t, tf};
use crate::state::{DriveArea, ListState, PaneKind};
use crate::ui::dialogs::ConfirmFn;

impl PeaDriveApp {
    pub(crate) fn toggle_account_menu(&mut self, cx: &mut Context<Self>) {
        self.account_menu_open = !self.account_menu_open;
        if self.account_menu_open {
            self.smart_menu_open = false;
        }
        cx.notify();
    }

    pub(crate) fn switch_account(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.account_menu_open = false;
        cx.notify();
        if index == self.data.active {
            return;
        }
        let Some(key) = self.data.account_key(index) else {
            return;
        };
        self.call_account(
            window,
            cx,
            move |s| async move { s.switch_account(&key).await },
            |this, result, window, cx| match result {
                Ok(SwitchOutcome::Switched(_)) => this.load_accounts(window, cx),
                // Phiên đã hết hạn: đăng nhập lại qua trình duyệt.
                Ok(SwitchOutcome::ReloginRequired) => {
                    this.adding_account = true;
                    this.begin_sign_in(window, cx);
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
    }

    pub(super) fn reset_account_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.area = DriveArea::MyDrive;
        self.my_path.clear();
        self.shared_path.clear();
        self.owned_only = false;
        self.forget_link(window, cx);
        self.drive_list = ListState::default();
        self.reset_search(PaneKind::Drive, window, cx);
        cx.notify();
    }

    pub(crate) fn action_add_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.account_menu_open = false;
        self.adding_account = true;
        self.begin_sign_in(window, cx);
    }

    pub(crate) fn confirm_remove_account(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.data.account_key(index) else {
            return;
        };
        self.account_menu_open = false;
        cx.notify();

        let lang = self.lang;
        let email = self.data.accounts[index].email.clone();
        let on_ok: ConfirmFn = Rc::new({
            let email = email.clone();
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                let (key, email) = (key.clone(), email.clone());
                this.call_app(
                    window,
                    cx,
                    move |s| async move { s.remove_account(Some(&key)).await },
                    move |this, result, window, cx| match result {
                        Ok(list) => {
                            let message = tf(this.lang, Key::ToastAccountRemoved, &email);
                            window.push_notification(Notification::success(message), cx);
                            this.apply_accounts(list, window, cx);
                        }
                        Err(err) => this.notify_error(&err, window, cx),
                    },
                );
            }
        });
        self.open_confirm_dialog(
            window,
            cx,
            tf(lang, Key::ConfirmRemoveTitle, &email),
            t(lang, Key::ConfirmRemoveDesc).to_string(),
            t(lang, Key::RemoveConfirmBtn),
            t(lang, Key::Cancel),
            true,
            on_ok,
        );
    }
}
