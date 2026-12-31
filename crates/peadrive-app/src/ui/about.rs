//! Hộp thoại Giới thiệu (bấm số phiên bản ở thanh trạng thái): tên, phiên bản, mô tả, kiểm tra cập nhật,
//! và liên kết chính sách quyền riêng tư.

use gpui_kit::component::{
    Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, about_version, t};
use crate::ui::dialogs::dialog_footer;
use crate::ui::login::PRIVACY_URL;
use crate::ui::palette::Palette;

impl PeaDriveApp {
    pub(crate) fn action_open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_update_locked() {
            return;
        }
        self.account_menu_open = false;
        self.smart_menu_open = false;
        cx.notify();

        let lang = self.lang;
        let dark = self.dark;
        let view = cx.entity();
        let title = t(lang, Key::AboutTitle);
        let check_text = t(lang, Key::CheckUpdate);
        let close_text = t(lang, Key::Close);

        window.open_dialog(cx, move |dialog, _, cx| {
            let pal = Palette::from_app(cx, dark);
            let version = about_version(lang, env!("CARGO_PKG_VERSION"));
            let platform = format!(
                "{} · {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            );

            let header = h_flex()
                .gap_4()
                .items_center()
                .child(
                    div()
                        .size(px(52.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(14.))
                        .bg(pal.brand)
                        .text_color(hsla(0., 0., 1., 1.))
                        .text_size(px(28.))
                        .font_weight(FontWeight::BOLD)
                        .child("p"),
                )
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("peaDrive"),
                        )
                        .child(div().text_sm().text_color(pal.muted_fg).child(version)),
                );

            let check_view = view.clone();
            dialog
                .title(title)
                .w(px(460.))
                .child(
                    v_flex()
                        .gap_4()
                        .child(header)
                        .child(
                            div()
                                .text_sm()
                                .text_color(pal.fg)
                                .child(t(lang, Key::AboutDesc)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(pal.muted_fg)
                                .child(format!("{} · {}", t(lang, Key::AboutBuilt), platform)),
                        )
                        .child(
                            h_flex().child(
                                Button::new("about-privacy")
                                    .link()
                                    .small()
                                    .label(t(lang, Key::PrivacyLink))
                                    .on_click(|_, _, cx| cx.open_url(PRIVACY_URL)),
                            ),
                        ),
                )
                .footer(dialog_footer(vec![
                    Button::new("about-check")
                        .label(check_text)
                        .on_click(move |_, window, cx| {
                            check_view.update(cx, |this, cx| this.check_updates(true, window, cx));
                        }),
                    Button::new("about-close")
                        .primary()
                        .label(close_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                ]))
        });
    }
}
