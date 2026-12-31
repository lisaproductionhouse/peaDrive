//! Menu tài khoản (mở từ chip ở header): chuyển, thêm, gỡ tài khoản.
//!
//! Vẽ bằng lớp phủ tuyệt đối: một lớp nền trong suốt chặn chuột và đóng menu khi bấm ra ngoài
//! (kể cả bấm lại vào chip), bên trên là bảng menu. Bấm bên trong bảng không lan ra lớp nền.

use gpui_kit::component::{ Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::format_size;
use crate::i18n::{Key, t};
use crate::ui::palette::Palette;
use crate::ui::widgets::{account_avatar, progress_bar};

impl PeaDriveApp {
    pub(crate) fn render_account_menu(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;

        let mut list = v_flex().gap_1();
        for (ix, account) in self.data.accounts.iter().enumerate() {
            let active = ix == self.data.active;
            let fraction = if account.quota_total == 0 {
                0.0
            } else {
                account.quota_used as f32 / account.quota_total as f32
            };
            let bar_color = if fraction > 0.9 { pal.danger } else { pal.primary };

            // Vùng bấm để chuyển sang tài khoản này.
            let mut pick = h_flex()
                .id(("account-pick", ix))
                .flex_1()
                .min_w_0()
                .gap_3()
                .items_center()
                .p_2()
                .rounded_md()
                .cursor_pointer();
            if active {
                pick = pick.bg(pal.accent);
            } else {
                let hover = pal.accent.opacity(0.5);
                pick = pick.hover(move |style| style.bg(hover));
            }
            let pick = pick
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.switch_account(ix, window, cx);
                }))
                .child(account_avatar(pal, &account.name, account.id, 32.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(account.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(pal.muted_fg)
                                .truncate()
                                .child(account.email.clone()),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    progress_bar(pal, fraction, bar_color)
                                        .w(px(96.))
                                        .flex_none(),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(pal.muted_fg)
                                        .whitespace_nowrap()
                                        .child(if account.quota_total == 0 {
                                            // Chưa biết dung lượng (tài khoản chưa mở lần nào).
                                            "—".to_string()
                                        } else {
                                            format!(
                                                "{} / {}",
                                                format_size(account.quota_used, lang),
                                                format_size(account.quota_total, lang)
                                            )
                                        }),
                                ),
                        ),
                );

            // Dấu tick (tài khoản đang dùng) + nút gỡ. Nút gỡ nằm NGANG HÀNG với vùng bấm
            // (không lồng vào trong) nên bấm gỡ không kích hoạt việc chuyển tài khoản.
            let mut row = h_flex().w_full().gap_1().items_center().child(pick);
            if active {
                row = row.child(Icon::new(IconName::Check).small().text_color(pal.primary));
            }
            row = row.child(
                Button::new(("account-remove", ix))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip(t(lang, Key::RemoveAccount))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.confirm_remove_account(ix, window, cx);
                    })),
            );
            list = list.child(row);
        }

        let hover = pal.accent.opacity(0.5);
        let add_row = h_flex()
            .id("account-add")
            .w_full()
            .gap_2p5()
            .items_center()
            .p_2()
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .hover(move |style| style.bg(hover))
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_add_account(window, cx);
            }))
            .child(Icon::new(IconName::Plus).small())
            .child(t(lang, Key::AddAccount));

        let panel = v_flex()
            .id("account-menu")
            .absolute()
            .top(px(52.))
            .left(px(12.))
            .w(px(380.))
            .p_2()
            .gap_1()
            .rounded_lg()
            .border_1()
            .border_color(pal.border)
            .bg(pal.sidebar)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .px_2()
                    .pt_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.muted_fg)
                    .child(t(lang, Key::Accounts).to_uppercase()),
            )
            .child(list)
            .child(div().h(px(1.)).w_full().my_1().bg(pal.border))
            .child(add_row);

        div()
            .id("account-menu-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.account_menu_open = false;
                    cx.notify();
                }),
            )
            .child(panel)
            .into_any_element()
    }
}
