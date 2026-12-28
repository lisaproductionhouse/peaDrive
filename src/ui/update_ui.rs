//! Banner "có bản mới" (không bắt buộc) và màn hình phủ khóa toàn bộ thao tác khi bắt buộc cập nhật.
//! Cả hai dùng chung luồng: Cập nhật ngay -> tiến độ -> Khởi động lại để hoàn tất (xem `app/update.rs`).

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::format_percent;
use crate::i18n::{Key, t, update_available, update_downloading, update_required_desc};
use crate::state::UpdateState;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::progress_bar;

impl PeaDriveApp {
    /// Banner dưới header khi có bản mới và chưa bị ẩn.
    pub(crate) fn render_update_banner(
        &self,
        pal: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let lang = self.lang;
        let UpdateState::Available(version) = &self.update else {
            return None;
        };
        if self.update_dismissed {
            return None;
        }
        let mono: SharedString = cx.theme().mono_font_family.clone();

        let mut bar = h_flex()
            .h(px(40.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_3()
            .items_center()
            .bg(pal.primary.opacity(0.12))
            .border_b_1()
            .border_color(pal.border)
            .child(icons::download().small().text_color(pal.primary))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(update_available(lang, version)),
            );

        // Đang tải: thanh tiến độ + %.
        if let Some(progress) = self.update_progress {
            bar = bar
                .child(progress_bar(pal, progress, pal.primary).w(px(140.)).flex_none())
                .child(
                    h_flex()
                        .w(px(44.))
                        .flex_none()
                        .justify_end()
                        .font_family(mono)
                        .text_xs()
                        .child(format_percent(progress)),
                );
        }
        bar = bar.child(div().flex_1());

        if self.update_ready {
            bar = bar.child(
                Button::new("banner-restart")
                    .primary()
                    .small()
                    .label(t(lang, Key::UpdateRestart))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.finish_update(window, cx);
                    })),
            );
        } else if self.update_progress.is_none() {
            bar = bar
                .child(
                    Button::new("banner-update")
                        .primary()
                        .small()
                        .label(t(lang, Key::UpdateNow))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_update(cx);
                        })),
                )
                .child(
                    Button::new("banner-later")
                        .ghost()
                        .small()
                        .label(t(lang, Key::UpdateLater))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dismiss_update_banner(cx);
                        })),
                );
        }
        Some(bar.into_any_element())
    }

    /// Màn hình phủ khóa toàn bộ thao tác khi có cờ bắt buộc cập nhật. Không có nút đóng:
    /// chỉ thoát được bằng cách cập nhật.
    pub(crate) fn render_update_lock(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let new_version = match &self.update {
            UpdateState::Required(v) => v.clone(),
            _ => String::new(),
        };
        let mono: SharedString = cx.theme().mono_font_family.clone();

        // Phần tương tác theo giai đoạn: chưa tải / đang tải / đã tải xong.
        let action: AnyElement = if self.update_ready {
            Button::new("lock-restart")
                .primary()
                .label(t(lang, Key::UpdateRestart))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.finish_update(window, cx);
                }))
                .into_any_element()
        } else if let Some(progress) = self.update_progress {
            v_flex()
                .w_full()
                .gap_2()
                .child(progress_bar(pal, progress, pal.primary))
                .child(
                    div()
                        .font_family(mono)
                        .text_xs()
                        .text_color(pal.muted_fg)
                        .child(update_downloading(
                            lang,
                            (progress.clamp(0.0, 1.0) * 100.0).round() as u32,
                        )),
                )
                .into_any_element()
        } else {
            Button::new("lock-update")
                .primary()
                .icon(icons::download())
                .label(t(lang, Key::UpdateNow))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.start_update(cx);
                }))
                .into_any_element()
        };

        let card = v_flex()
            .w(px(460.))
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
                    .rounded_full()
                    .bg(pal.warning.opacity(0.15))
                    .text_color(pal.warning)
                    .child(icons::lock()),
            )
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(lang, Key::UpdateRequiredTitle)),
            )
            .child(
                div().w_full().text_sm().text_color(pal.muted_fg).child(update_required_desc(
                    lang,
                    env!("CARGO_PKG_VERSION"),
                    &new_version,
                )),
            )
            .child(div().w_full().pt_1().child(action));

        div()
            .id("update-lock")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(pal.bg.opacity(0.94))
            .occlude()
            // Chặn mọi cú bấm xuống các lớp bên dưới.
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(card)
            .into_any_element()
    }
}
