//! Cột điều hướng bên trái: các khu vực trên Drive.

use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, t};
use crate::state::DriveArea;
use crate::ui::icons;
use crate::ui::palette::Palette;

fn area_icon(area: DriveArea) -> Icon {
    match area {
        DriveArea::MyDrive => icons::my_drive(),
        DriveArea::SharedWithMe => icons::shared(),
        DriveArea::Starred => icons::starred(),
        DriveArea::Trash => icons::trash(),
        DriveArea::Storage => icons::storage(),
    }
}

impl PeaDriveApp {
    pub(crate) fn render_nav(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;

        let mut items = v_flex().gap_1();
        for (ix, area) in DriveArea::ALL.into_iter().enumerate() {
            // Ở Chế độ Link không khu vực nào được tô sáng.
            let active = self.area == area && !self.link_mode;

            let mut item = h_flex()
                .id(("nav-item", ix))
                .h(px(34.))
                .w_full()
                .flex_none()
                .px_2p5()
                .gap_2p5()
                .items_center()
                .rounded_md()
                .cursor_pointer()
                .text_sm()
                .text_color(if active { pal.accent_fg } else { pal.fg });
            if active {
                item = item.bg(pal.accent).font_weight(FontWeight::MEDIUM);
            } else {
                let hover = pal.accent.opacity(0.5);
                item = item.hover(move |style| style.bg(hover));
            }

            let item = item
                .child(area_icon(area).small())
                .child(t(lang, area.label_key()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_area(area, window, cx);
                }));
            items = items.child(item);
        }

        v_flex()
            .w(px(208.))
            .h_full()
            .flex_none()
            .p_2()
            .gap_2()
            .bg(pal.sidebar)
            .border_r_1()
            .border_color(pal.border)
            .child(
                div()
                    .px_2p5()
                    .pt_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.muted_fg)
                    .child(t(lang, Key::PaneDrive).to_uppercase()),
            )
            .child(items)
            .into_any_element()
    }
}
