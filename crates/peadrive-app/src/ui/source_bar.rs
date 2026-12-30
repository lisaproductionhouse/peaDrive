//! Cụm chuyển nguồn của khung Drive trên thanh header: "Drive của tôi | Link Drive". Ở Link Drive có thêm
//! ô dán link, nút mở (hoặc Enter) và lỗi hiện nổi ngay dưới ô. Đặt trên header nên hai khung bên dưới
//! luôn thẳng hàng, dù đang xem 1 cột hay 2 cột.

use gpui_kit::component::{
    Icon, IconName, Sizable as _, h_flex, input::Input, spinner::Spinner, tooltip::Tooltip,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, t};
use crate::state::DriveArea;
use crate::ui::icons;
use crate::ui::palette::Palette;

/// Bề rộng tối đa / tối thiểu của ô dán link.
const INPUT_MAX_WIDTH: f32 = 440.0;
const INPUT_MIN_WIDTH: f32 = 140.0;

impl PeaDriveApp {
    /// Nhận hết chỗ trống ở giữa header, nội dung canh trái.
    pub(crate) fn render_source_bar(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let switch = h_flex()
            .flex_none()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(8.))
            .border_1()
            .border_color(pal.border)
            .bg(pal.muted.opacity(0.35))
            .child(self.source_segment(pal, false, cx))
            .child(self.source_segment(pal, true, cx));

        let mut bar = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .items_center()
            .child(switch);
        if !self.link_mode {
            return bar.into_any_element();
        }

        // Đang mở menu thả xuống thì ẩn lỗi để hai lớp nổi không chồng lên nhau.
        let error = self
            .link_error
            .filter(|_| !self.account_menu_open && !self.smart_menu_open)
            .map(|key| {
                // `deferred`: vẽ sau phần nội dung bên dưới header, nhưng vẫn nằm dưới hộp thoại.
                deferred(
                    div()
                        .absolute()
                        .top(px(32.))
                        .left_0()
                        .px_2p5()
                        .py_1()
                        .rounded_md()
                        .border_1()
                        .border_color(pal.danger)
                        .bg(pal.sidebar)
                        .shadow_md()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(pal.danger)
                        .child(t(lang, key)),
                )
                .with_priority(1)
            });

        bar = bar
            .child(
                div()
                    .flex_1()
                    .min_w(px(INPUT_MIN_WIDTH))
                    .max_w(px(INPUT_MAX_WIDTH))
                    .child(
                        Input::new(&self.link_input)
                            .small()
                            .cleanable(true)
                            .prefix(icons::link_mode().small()),
                    )
                    .children(error),
            )
            .child(self.link_open_button(pal, cx));
        bar.into_any_element()
    }

    /// Một nửa của cụm chuyển nguồn; nửa đang chọn tô tím.
    fn source_segment(&self, pal: Palette, link: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let lang = self.lang;
        let (id, icon, label) = if link {
            ("source-link", icons::link_mode(), t(lang, Key::LinkMode))
        } else {
            let my_drive = t(lang, DriveArea::MyDrive.label_key());
            ("source-drive", icons::storage(), my_drive)
        };
        let mut segment = h_flex()
            .id(id)
            .h(px(24.))
            .px_2p5()
            .gap_1p5()
            .flex_none()
            .items_center()
            .whitespace_nowrap()
            .rounded(px(6.))
            .text_sm()
            .cursor_pointer()
            .child(icon.small())
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                // Chưa mở link nào thì đặt sẵn con trỏ vào ô dán link.
                if link && this.link.is_none() {
                    this.focus_link_input(window, cx);
                } else {
                    this.set_link_mode(link, window, cx);
                }
            }));
        if link {
            let tip = t(lang, Key::TipLinkMode);
            segment = segment.tooltip(move |window, cx| Tooltip::new(tip).build(window, cx));
        }
        if self.link_mode == link {
            segment.bg(pal.violet).text_color(hsla(0., 0., 1., 1.))
        } else {
            let hover = pal.fg;
            segment
                .text_color(pal.muted_fg)
                .hover(move |style| style.text_color(hover))
        }
    }

    /// Nút mũi tên mở link trong ô dán; đang mở thì quay.
    fn link_open_button(&self, pal: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let tip = t(self.lang, Key::LinkOpen);
        let white = hsla(0., 0., 1., 1.);
        let content = if self.link_loading {
            Spinner::new().small().color(white).into_any_element()
        } else {
            Icon::new(IconName::ArrowRight).small().into_any_element()
        };
        div()
            .id("link-open")
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .bg(pal.violet)
            .text_color(white)
            .cursor_pointer()
            .hover(|style| style.opacity(0.85))
            .child(content)
            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_link(window, cx);
            }))
    }
}
