//! Menu Smart Upload (mở từ chỉ báo ở header): các thư mục đang theo dõi, trạng thái từng thư mục
//! và nút Dừng. Cùng kiểu lớp phủ với menu tài khoản: lớp nền trong suốt bắt bấm-ra-ngoài để đóng.

use gpui_kit::component::{
    Disableable as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, smart_dest_label, smart_status, smart_waiting, t};
use crate::ui::palette::Palette;
use crate::ui::widgets::empty_state;

/// Khoảng cách từ mép phải cửa sổ, để menu nằm ngay dưới chỉ báo "N thư mục" trên header.
const SMART_MENU_RIGHT: f32 = 132.0;

impl PeaDriveApp {
    pub(crate) fn render_smart_menu(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let watching = !self.data.watches.is_empty();

        let mut list = v_flex().gap_2();
        if !watching {
            list = list.child(empty_state(pal, t(lang, Key::SmartEmpty)));
        }
        for (ix, watch) in self.data.watches.iter().enumerate() {
            let id = watch.id;
            let path_tip = watch.path.clone();
            let kinds = watch.kinds.join(" · ");
            let dest = smart_dest_label(lang, &watch.dest);
            let mut status = smart_status(
                lang,
                watch.detected,
                watch.last_file.as_deref(),
                watch.since_last,
            );
            if let Some(error) = &watch.error {
                status = error.clone();
            }

            let info = v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .id(("watch-path", ix))
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(watch.path.clone())
                        .tooltip(move |window, cx| Tooltip::new(path_tip.clone()).build(window, cx)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(pal.muted_fg)
                        .truncate()
                        .child(format!("{kinds}  →  {dest}")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(pal.muted_fg)
                        .truncate()
                        .child(status),
                )
                // Dòng riêng để không bị cắt: tệp mới còn phải "yên" 2 phút mới được tải.
                .children((watch.waiting > 0).then(|| {
                    div()
                        .text_xs()
                        .text_color(pal.muted_fg)
                        .child(smart_waiting(lang, watch.waiting))
                }));

            list = list.child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .items_start()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(pal.border)
                    // Chấm xanh: đang theo dõi.
                    .child(
                        div()
                            .size(px(8.))
                            .flex_none()
                            .mt_1p5()
                            .rounded_full()
                            .bg(pal.success),
                    )
                    .child(info)
                    .child(
                        Button::new(("smart-stop", ix))
                            .ghost()
                            .small()
                            .icon(IconName::Close)
                            .label(t(lang, Key::SmartStop))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.stop_watch(id, window, cx);
                            })),
                    ),
            );
        }

        let footer = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                Button::new("smart-add")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .label(t(lang, Key::SmartAddFolder))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.action_open_smart_dialog(window, cx);
                    })),
            )
            .child(
                Button::new("smart-stop-all")
                    .ghost()
                    .small()
                    .label(t(lang, Key::SmartStopAll))
                    .disabled(!watching)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.stop_all_watches(window, cx);
                    })),
            );

        let panel = v_flex()
            .id("smart-menu")
            .absolute()
            .top(px(52.))
            .right(px(SMART_MENU_RIGHT))
            .w(px(480.))
            .p_2()
            .gap_2()
            .rounded_lg()
            .border_1()
            .border_color(pal.border)
            .bg(pal.sidebar)
            .shadow_lg()
            // Bấm trong menu không được lan ra lớp nền (lớp nền đóng menu).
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
                    .child(t(lang, Key::SmartMenuTitle).to_uppercase()),
            )
            .child(list)
            .child(div().h(px(1.)).w_full().bg(pal.border))
            .child(footer);

        div()
            .id("smart-menu-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.smart_menu_open = false;
                    cx.notify();
                }),
            )
            .child(panel)
            .into_any_element()
    }
}
