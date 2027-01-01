//! Tác vụ còn dở từ lần mở trước: hỏi như bản cũ (bỏ, để sau, luôn tự tiếp tục, tiếp tục).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{WindowExt as _};
use gpui_kit::*;
use peadrive_core::service::SessionAction;

use super::PeaDriveApp;
use crate::i18n::{Key, resume_message, t};
use crate::ui::dialogs::dialog_footer;

#[derive(Clone, Copy)]
enum ResumeChoice {
    Discard,
    /// Giữ trong hàng đợi (Esc cũng vậy): lần mở sau hỏi lại.
    Later,
    Always,
    Now,
}

impl PeaDriveApp {
    /// Hỏi một lần mỗi lần mở app, khi đã đăng nhập.
    pub(crate) fn check_restored_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.restore_checked {
            return;
        }
        self.restore_checked = true;
        self.call_app(
            window,
            cx,
            |s| async move { s.session_info() },
            |this, result, window, cx| {
                if let Ok(info) = result
                    && info.restored > 0
                    && !info.auto_resume
                    && !this.is_update_locked()
                {
                    this.open_resume_dialog(info.restored, info.bytes_left, window, cx);
                }
            },
        );
    }

    fn open_resume_dialog(
        &mut self,
        count: usize,
        bytes_left: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let message = resume_message(lang, count, bytes_left);
        let view = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let choose = |id: &'static str, key: Key, choice: ResumeChoice| {
                let view = view.clone();
                Button::new(id)
                    .label(t(lang, key))
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        view.update(cx, |this, cx| this.apply_resume_choice(choice, window, cx));
                    })
            };
            dialog
                .title(t(lang, Key::ResumeTitle))
                .child(div().text_sm().child(message.clone()))
                .footer(dialog_footer(vec![
                    choose("resume-discard", Key::ResumeDiscard, ResumeChoice::Discard).danger(),
                    choose("resume-later", Key::ResumeLater, ResumeChoice::Later),
                    choose("resume-always", Key::ResumeAlways, ResumeChoice::Always),
                    choose("resume-now", Key::ResumeNow, ResumeChoice::Now).primary(),
                ]))
        });
    }

    fn apply_resume_choice(
        &mut self,
        choice: ResumeChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.call_app(
            window,
            cx,
            move |s| async move {
                if matches!(choice, ResumeChoice::Always) {
                    s.set_auto_resume(true)?;
                }
                s.session_action(match choice {
                    ResumeChoice::Discard => SessionAction::Discard,
                    ResumeChoice::Later => SessionAction::Later,
                    ResumeChoice::Always | ResumeChoice::Now => SessionAction::Resume,
                })
            },
            move |this, result, window, cx| match result {
                Ok(()) => {
                    if matches!(choice, ResumeChoice::Always) {
                        this.settings.auto_resume = true;
                    }
                }
                Err(err) => this.notify_error(&err, window, cx),
            },
        );
    }
}
