//! Thanh header: avatar + email tài khoản và cụm chuyển nguồn Drive (`source_bar.rs`) bên trái; chỉ báo
//! Smart Upload, ngôn ngữ, giao diện và nút 1 cột / 2 cột bên phải. Không có logo: thanh tiêu đề của cửa
//! sổ đã có icon. Avatar nằm thẳng trục icon của rail trái.
//! Nút mở Smart Upload nằm ở thanh công cụ: cột Máy tính (2 cột) hoặc Drive (1 cột).

use gpui_kit::component::{
    IconName, Selectable as _, Sizable as _, Theme, ThemeMode,
    button::{Button, ButtonVariants as _},
    h_flex,
    tooltip::Tooltip,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, smart_chip, t};
use crate::ui::nav::RAIL_WIDTH;
use crate::ui::palette::Palette;
use crate::ui::widgets::account_avatar;

/// Đường kính avatar trên header.
const AVATAR_SIZE: f32 = 30.0;

impl PeaDriveApp {
    pub(crate) fn render_header(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let dual = self.layout.is_dual();
        let account = self.data.active_account();
        let email = account.email.clone();
        let name: SharedString = account.name.clone().into();

        // Avatar của tài khoản đang đăng nhập. Dữ liệu mock chưa có ảnh nên hiện chữ cái đầu; bản thật
        // thay bằng ảnh hồ sơ Google.
        let avatar = div()
            .id("btn-avatar")
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .child(account_avatar(pal, &account.name, account.id, AVATAR_SIZE))
            .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_account_menu(cx);
            }));

        // Bấm avatar hoặc email: mở menu chuyển / thêm / gỡ tài khoản (xem `account_menu.rs`).
        let account_btn = Button::new("btn-account")
            .ghost()
            .small()
            .max_w(px(260.))
            .label(email)
            .dropdown_caret(true)
            .selected(self.account_menu_open)
            .tooltip(t(lang, Key::TipAccount))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_account_menu(cx);
            }));

        // Khi đang theo dõi: chỉ báo số thư mục (cả 1 cột lẫn 2 cột), bấm để xem / dừng / thêm.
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

        let lang_btn = self.lang_button(cx);
        let theme_btn = self.theme_button(cx);

        h_flex()
            .h(px(48.))
            .w_full()
            .flex_none()
            // Lề trái đặt tâm avatar trùng tâm icon của rail (rail có viền phải 1px).
            .pl(px((RAIL_WIDTH - 1.0 - AVATAR_SIZE) / 2.0))
            .pr_3()
            .gap_2()
            .items_center()
            .bg(pal.sidebar)
            .border_b_1()
            .border_color(pal.border)
            .child(h_flex().flex_none().gap_1().items_center().child(avatar).child(account_btn))
            .child(self.render_source_bar(pal, cx))
            .children(smart_indicator)
            .child(lang_btn)
            .child(theme_btn)
            .child(layout_btn)
            .into_any_element()
    }

    pub(crate) fn lang_button(&self, cx: &mut Context<Self>) -> Button {
        let lang = self.lang;
        Button::new("btn-lang")
            .ghost()
            .small()
            .icon(IconName::Globe)
            .label(lang.code())
            .tooltip(t(lang, Key::TipLanguage))
            .on_click(cx.listener(|this, _, window, cx| {
                this.lang = this.lang.next();
                this.rebuild_inputs(window, cx);
                this.save_prefs();
                cx.notify();
            }))
    }

    pub(crate) fn theme_button(&self, cx: &mut Context<Self>) -> Button {
        let lang = self.lang;
        Button::new("btn-theme")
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
                this.save_prefs();
                let mode = if this.dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
                Theme::change(mode, Some(window), cx);
                cx.notify();
            }))
    }
}
