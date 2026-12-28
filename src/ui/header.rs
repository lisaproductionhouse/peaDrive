//! Thanh header: tài khoản, cụm chuyển nguồn Drive (`source_bar.rs`), và các nút bố cục / ngôn ngữ /
//! giao diện / hàng đợi / cài đặt. Không có logo: thanh tiêu đề của cửa sổ đã có icon và tên.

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

/// Cửa sổ hẹp hơn mức này: rút gọn email và Smart Upload để ô dán link vẫn đủ rộng.
const NARROW_WIDTH: f32 = 1240.0;

impl PeaDriveApp {
    pub(crate) fn render_header(
        &self,
        pal: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        // Chỉ phụ thuộc bề rộng cửa sổ: đổi 1 cột ↔ 2 cột hay bật Link Drive không làm thanh xê dịch.
        let narrow = window.viewport_size().width < px(NARROW_WIDTH);
        let dual = self.layout.is_dual();
        let email = self.data.active_account().email.clone();
        // Số tác vụ chưa kết thúc (không tính Hoàn tất / Đã hủy).
        let task_count = self.data.pending_count();

        // Bấm chip: mở menu chuyển / thêm / gỡ tài khoản (xem `account_menu.rs`). Menu luôn hiện đủ
        // email, nên trên cửa sổ hẹp chip chỉ cần phần trước @.
        let account_label = match email.split_once('@') {
            Some((name, _)) if narrow => name.to_string(),
            _ => email.clone(),
        };
        let account_btn = Button::new("btn-account")
            .ghost()
            .small()
            .max_w(px(240.))
            .icon(IconName::CircleUser)
            .label(account_label)
            .dropdown_caret(true)
            .selected(self.account_menu_open)
            .tooltip(t(lang, Key::TipAccount))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_account_menu(cx);
            }));

        // Smart Upload: nút mở modal cấu hình + (khi đang theo dõi) chỉ báo số thư mục, bấm để xem / dừng.
        let smart_tip: SharedString = if narrow {
            format!(
                "{}: {}",
                t(lang, Key::SmartUpload),
                t(lang, Key::TipSmartUpload)
            )
            .into()
        } else {
            t(lang, Key::TipSmartUpload).into()
        };
        let mut smart_btn = Button::new("btn-smart")
            .ghost()
            .small()
            .icon(icons::smart())
            .tooltip(smart_tip)
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_open_smart_dialog(window, cx);
            }));
        if !narrow {
            smart_btn = smart_btn.label(t(lang, Key::SmartUpload));
        }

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
            .child(account_btn)
            .child(self.render_source_bar(pal, cx))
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
