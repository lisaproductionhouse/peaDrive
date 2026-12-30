//! Đa tài khoản: chuyển, thêm, gỡ. Dữ liệu từng tài khoản do `MockData` giữ (xem `switch_account`).

use std::rc::Rc;

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::i18n::{Key, t, tf};
use crate::state::{DriveArea, ListState, PaneKind};
use crate::ui::dialogs::{ConfirmFn, NameSubmit};

impl PeaDriveApp {
    pub(crate) fn toggle_account_menu(&mut self, cx: &mut Context<Self>) {
        self.account_menu_open = !self.account_menu_open;
        if self.account_menu_open {
            self.smart_menu_open = false;
        }
        cx.notify();
    }

    /// Chọn một tài khoản trong menu.
    pub(crate) fn switch_account(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.account_menu_open = false;
        if index != self.data.active {
            self.data.switch_account(index);
            self.reset_account_view(window, cx);
        }
        cx.notify();
    }

    /// Sau khi đổi tài khoản: về gốc "Drive của tôi", quên link đã mở, xóa vùng chọn / bộ lọc / tìm kiếm
    /// của khung Drive.
    fn reset_account_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.area = DriveArea::MyDrive;
        self.my_path.clear();
        self.shared_path.clear();
        self.owned_only = false;
        self.forget_link(window, cx);
        self.drive_list = ListState::default();
        self.reset_search(PaneKind::Drive, window, cx);
        cx.notify();
    }

    // ── Thêm tài khoản ────────────────────────────────────────────────────

    pub(crate) fn action_add_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.account_menu_open = false;
        cx.notify();
        let lang = self.lang;
        let submit: NameSubmit = Rc::new(
            move |this: &mut PeaDriveApp,
                  email: String,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>|
                  -> bool { this.add_account(email, window, cx) },
        );
        self.open_name_dialog(
            window,
            cx,
            t(lang, Key::AddAccount).to_string(),
            Some(t(lang, Key::AddAccountDesc).to_string()),
            t(lang, Key::SignIn),
            t(lang, Key::Cancel),
            String::new(),
            0,
            submit,
        );
    }

    /// MOCK: coi như Google đã xác thực xong. Bản thật mở trình duyệt (OAuth), nhận token rồi
    /// mới thêm tài khoản; hộp thoại có thể chuyển sang trạng thái "đang chờ đăng nhập".
    fn add_account(&mut self, email: String, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let lang = self.lang;
        let email = email.trim().to_string();
        if !is_valid_email(&email) {
            window.push_notification(Notification::error(t(lang, Key::ErrInvalidEmail)), cx);
            return false;
        }
        if self.data.has_account(&email) {
            window.push_notification(Notification::error(t(lang, Key::ErrAccountExists)), cx);
            return false;
        }
        let index = self.data.add_account(&email);
        self.data.switch_account(index);
        self.reset_account_view(window, cx);
        let message = tf(lang, Key::ToastAccountAdded, &email);
        window.push_notification(Notification::success(message), cx);
        true
    }

    // ── Gỡ tài khoản ──────────────────────────────────────────────────────

    pub(crate) fn confirm_remove_account(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Luôn giữ lại ít nhất một tài khoản.
        if self.data.accounts.len() <= 1 || index >= self.data.accounts.len() {
            return;
        }
        self.account_menu_open = false;
        cx.notify();
        let lang = self.lang;
        let email = self.data.accounts[index].email.clone();

        let on_ok: ConfirmFn = Rc::new({
            let email = email.clone();
            move |this: &mut PeaDriveApp,
                  window: &mut Window,
                  cx: &mut Context<PeaDriveApp>| {
                let was_active = index == this.data.active;
                if this.data.remove_account(index) {
                    if was_active {
                        this.reset_account_view(window, cx);
                    }
                    let message = tf(this.lang, Key::ToastAccountRemoved, &email);
                    window.push_notification(Notification::success(message), cx);
                }
                cx.notify();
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

/// Kiểm tra email ở mức cơ bản: có `@`, phần sau `@` có dấu chấm, không có khoảng trắng.
fn is_valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !email.contains(' ')
}
