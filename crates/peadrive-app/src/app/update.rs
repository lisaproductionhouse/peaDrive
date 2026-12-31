//! Cập nhật như bản cũ: lõi hỏi máy chủ phiên bản; "Cập nhật ngay" mở trang tải bản mới.
//! Bản quá cũ (lõi khoá mọi thao tác) thì hiện màn hình khoá.

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::i18n::{Key, t, update_available};
use crate::state::UpdateState;

impl PeaDriveApp {
    pub(crate) fn is_update_locked(&self) -> bool {
        matches!(self.update, UpdateState::Required(_))
    }

    fn set_update_state(
        &mut self,
        state: UpdateState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.update == state {
            return;
        }
        self.update = state;
        self.update_dismissed = false;
        if self.is_update_locked() {
            self.account_menu_open = false;
            self.smart_menu_open = false;
            window.close_all_dialogs(cx);
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    /// `announce`: người dùng tự bấm "Kiểm tra cập nhật" -> hỏi lại máy chủ và báo kết quả.
    pub(crate) fn check_updates(
        &mut self,
        announce: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.call_app(
            window,
            cx,
            move |s| async move { s.check_update(announce).await },
            move |this, result, window, cx| {
                let info = match result {
                    Ok(info) => info,
                    Err(err) => {
                        if announce {
                            window.push_notification(Notification::error(err.to_string()), cx);
                        }
                        return;
                    }
                };
                let version = info.version.as_deref().unwrap_or_default();
                let version = version.trim_start_matches('v').to_string();
                this.update_url = info.url;
                // Không hỏi được máy chủ thì giữ nguyên trạng thái đang có.
                if info.status != "unknown" {
                    let state = if info.force {
                        UpdateState::Required(version)
                    } else if info.available {
                        UpdateState::Available(version)
                    } else {
                        UpdateState::UpToDate
                    };
                    this.set_update_state(state, window, cx);
                }
                if announce {
                    let message = match &this.update {
                        _ if info.status == "unknown" => {
                            t(this.lang, Key::ErrUpdateCheck).to_string()
                        }
                        UpdateState::UpToDate => t(this.lang, Key::UpToDateMsg).to_string(),
                        UpdateState::Available(v) | UpdateState::Required(v) => {
                            update_available(this.lang, v)
                        }
                    };
                    this.update_dismissed = false;
                    window.push_notification(Notification::info(message), cx);
                }
            },
        );
    }

    /// Mở trang tải bản mới trong trình duyệt.
    pub(crate) fn start_update(&mut self, cx: &mut Context<Self>) {
        if self.update_url.starts_with("https://") {
            cx.open_url(&self.update_url);
        }
    }

    pub(crate) fn dismiss_update_banner(&mut self, cx: &mut Context<Self>) {
        self.update_dismissed = true;
        cx.notify();
    }
}
