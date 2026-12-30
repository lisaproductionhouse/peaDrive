//! Thanh thư mục tải về mặc định (chỉ hiện ở chế độ 1 cột).

use gpui_kit::component::{
    Icon, IconName, Sizable as _,
    button::Button,
    h_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, t};
use crate::ui::palette::Palette;

impl PeaDriveApp {
    pub(crate) fn render_download_bar(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;

        h_flex()
            .h(px(42.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2()
            .items_center()
            .bg(pal.sidebar)
            .border_t_1()
            .border_color(pal.border)
            .child(
                Icon::new(IconName::Folder)
                    .small()
                    .text_color(pal.muted_fg),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(t(lang, Key::DownloadFolder)),
            )
            // Đường dẫn dài bị cắt đuôi, không đẩy các nút ra ngoài.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(self.data.download_dir.clone()),
            )
            // Đổi: hộp thoại chọn thư mục của hệ điều hành. Mở: mở trong File Explorer / Finder.
            .child(
                Button::new("dl-change")
                    .small()
                    .label(t(lang, Key::ChangeFolder))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.action_change_download_dir(window, cx);
                    })),
            )
            .child(
                Button::new("dl-open")
                    .small()
                    .icon(IconName::ExternalLink)
                    .label(t(lang, Key::OpenFolder))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.action_open_download_dir(window, cx);
                    })),
            )
            .into_any_element()
    }
}
