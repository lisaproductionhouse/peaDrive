//! Thanh header: thương hiệu, tài khoản, và các nút bố cục / ngôn ngữ / giao diện / hàng đợi / cài đặt.

use gpui_kit::component::{
    IconName, Selectable as _, Sizable as _, Theme, ThemeMode,
    button::{Button, ButtonVariants as _},
    h_flex,
    tooltip::Tooltip,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, smart_chip, t};
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::v_divider;

impl PeaDriveApp {
    pub(crate) fn render_header(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let dual = self.layout.is_dual();
        let email = self.data.active_account().email.clone();
        // Số tác vụ chưa kết thúc (không tính Hoàn tất / Đã hủy).
        let task_count = self.data.pending_count();

        let brand = h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .bg(pal.brand)
                    .text_color(hsla(0., 0., 1., 1.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .child("p"),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("peaDrive"),
            );

        // Bấm chip: mở menu chuyển / thêm / gỡ tài khoản (xem `account_menu.rs`).
        let account_btn = Button::new("btn-account")
            .ghost()
            .small()
            .icon(IconName::CircleUser)
            .label(email)
            .dropdown_caret(true)
            .selected(self.account_menu_open)
            .tooltip(t(lang, Key::TipAccount))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_account_menu(cx);
            }));

        // Chế độ Link: dán link chia sẻ để xem / tải nội dung; khóa mọi thao tác sửa.
        let link_btn = Button::new("btn-link")
            .ghost()
            .small()
            .icon(icons::link_mode())
            .label(t(lang, Key::LinkMode))
            .selected(self.link_mode)
            .tooltip(t(lang, Key::TipLinkMode))
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_link_mode(window, cx);
            }));

        // Smart Upload: nút mở modal cấu hình + (khi đang theo dõi) chỉ báo số thư mục, bấm để xem / dừng.
        let smart_btn = Button::new("btn-smart")
            .ghost()
            .small()
            .icon(icons::smart())
            .label(t(lang, Key::SmartUpload))
            .tooltip(t(lang, Key::TipSmartUpload))
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_open_smart_dialog(window, cx);
            }));

        let watch_count = self.data.watch_count();
        let smart_indicator = (watch_count > 0).then(|| {
            let tip = t(lang, Key::TipSmartUpload);
            let hover = pal.success.opacity(0.22);
            let base = if self.smart_menu_open {
                pal.success.opacity(0.2)
            } else {
                pal.success.opacity(0.1)
            };
            h_flex()
                .id("smart-chip")
                .h(px(28.))
                .px_2()
                .gap_1p5()
                .items_center()
                .rounded_md()
                .border_1()
                .border_color(pal.success.opacity(0.5))
                .bg(base)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(pal.success)
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_smart_menu(cx);
                }))
                .child(div().size(px(8.)).flex_none().rounded_full().bg(pal.success))
                .child(smart_chip(lang, watch_count))
        });

        let layout_btn = Button::new("btn-layout")
            .ghost()
            .small()
            .icon(IconName::PanelRight)
            .selected(dual)
            .tooltip(if dual {
                t(lang, Key::TipLayoutSingle)
            } else {
                t(lang, Key::TipLayoutDual)
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_columns(window, cx);
            }));

        let lang_btn = Button::new("btn-lang")
            .ghost()
            .small()
            .icon(IconName::Globe)
            .label(lang.code())
            .tooltip(t(lang, Key::TipLanguage))
            .on_click(cx.listener(|this, _, window, cx| {
                this.lang = this.lang.next();
                this.rebuild_inputs(window, cx);
                cx.notify();
            }));

        let theme_btn = Button::new("btn-theme")
            .ghost()
            .small()
            .icon(if self.dark {
                IconName::Sun
            } else {
                IconName::Moon
            })
            .tooltip(if self.dark {
                t(lang, Key::TipThemeToLight)
            } else {
                t(lang, Key::TipThemeToDark)
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.dark = !this.dark;
                let mode = if this.dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
                Theme::change(mode, Some(window), cx);
                cx.notify();
            }));

        let queue_btn = Button::new("btn-queue")
            .ghost()
            .small()
            .icon(IconName::ArrowDown)
            .label(format!("{} ({})", t(lang, Key::Transfers), task_count))
            .selected(self.queue_open)
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_queue(cx);
            }));

        // Modal Cài đặt (cũng mở bằng Ctrl+, / Cmd+,).
        let settings_tip: SharedString = if cfg!(target_os = "macos") {
            t(lang, Key::TipSettings).replace("Ctrl+,", "⌘,").into()
        } else {
            t(lang, Key::TipSettings).into()
        };
        let settings_btn = Button::new("btn-settings")
            .ghost()
            .small()
            .icon(IconName::Settings)
            .tooltip(settings_tip)
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_open_settings(window, cx);
            }));

        h_flex()
            .h(px(48.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2()
            .items_center()
            .bg(pal.sidebar)
            .border_b_1()
            .border_color(pal.border)
            .child(brand)
            .child(v_divider(pal))
            .child(account_btn)
            .child(link_btn)
            .child(div().flex_1())
            .child(smart_btn)
            .children(smart_indicator)
            .child(layout_btn)
            .child(lang_btn)
            .child(theme_btn)
            .child(queue_btn)
            .child(settings_btn)
            .into_any_element()
    }
}
