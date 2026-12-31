//! Màn đăng nhập (khi chưa có tài khoản) và lớp phủ "thêm tài khoản": đăng nhập qua trình duyệt.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, t};
use crate::ui::palette::Palette;

/// Chính sách quyền riêng tư (Google yêu cầu liên kết ở màn đăng nhập và Giới thiệu).
pub const PRIVACY_URL: &str = "https://peamark.com/privacy";

impl PeaDriveApp {
    /// `overlay`: đang đăng nhập thêm một tài khoản, vẽ đè lên giao diện chính.
    pub(crate) fn render_sign_in(
        &self,
        pal: Palette,
        overlay: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;

        let action: AnyElement = if self.login_waiting {
            v_flex()
                .w_full()
                .items_center()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(Spinner::new())
                        .child(div().text_sm().child(t(lang, Key::SignInWaiting))),
                )
                .child(
                    Button::new("login-cancel")
                        .ghost()
                        .small()
                        .label(t(lang, Key::Cancel))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.cancel_sign_in(window, cx);
                        })),
                )
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .items_center()
                .gap_2()
                .child(
                    Button::new("login-google")
                        .primary()
                        .w_full()
                        .label(t(lang, Key::SignInGoogle))
                        .disabled(self.backend.is_none())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.begin_sign_in(window, cx);
                        })),
                )
                .children(overlay.then(|| {
                    Button::new("login-close")
                        .ghost()
                        .small()
                        .label(t(lang, Key::Cancel))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.cancel_sign_in(window, cx);
                        }))
                }))
                .into_any_element()
        };

        let privacy = v_flex()
            .w_full()
            .gap_1()
            .pt_3()
            .items_center()
            .border_t_1()
            .border_color(pal.border)
            .child(
                div()
                    .w_full()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(t(lang, Key::PrivacyNote)),
            )
            .child(
                Button::new("login-privacy")
                    .link()
                    .small()
                    .label(t(lang, Key::PrivacyLink))
                    .on_click(|_, _, cx| cx.open_url(PRIVACY_URL)),
            );

        let card = v_flex()
            .w(px(440.))
            .gap_3()
            .p_6()
            .items_center()
            .rounded_xl()
            .border_1()
            .border_color(pal.border)
            .bg(pal.sidebar)
            .shadow_lg()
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
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("peaDrive"),
            )
            .child(
                div()
                    .w_full()
                    .text_sm()
                    .text_color(pal.muted_fg)
                    .child(t(lang, Key::SignInDesc)),
            )
            .children(self.login_error.clone().map(|error| {
                div()
                    .w_full()
                    .text_sm()
                    .text_color(pal.danger)
                    .child(error)
            }))
            .child(action)
            .child(privacy);

        let screen = div()
            .id("sign-in")
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(pal.fg);
        if overlay {
            screen
                .absolute()
                .top_0()
                .left_0()
                .bg(pal.bg.opacity(0.94))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(card)
                .into_any_element()
        } else {
            // Đổi ngôn ngữ / theme được ngay cả khi chưa đăng nhập.
            let corner = h_flex()
                .absolute()
                .top_3()
                .right_3()
                .gap_2()
                .child(self.lang_button(cx))
                .child(self.theme_button(cx));
            screen
                .relative()
                .bg(pal.bg)
                .track_focus(&self.focus_handle)
                .child(corner)
                .child(card)
                .into_any_element()
        }
    }

    /// Màn chờ trong lúc đọc tài khoản đã lưu.
    pub(crate) fn render_starting(&self, pal: Palette) -> AnyElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .track_focus(&self.focus_handle)
            .bg(pal.bg)
            .text_color(pal.muted_fg)
            .child(Spinner::new())
            .into_any_element()
    }
}
