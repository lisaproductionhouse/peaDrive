//! Cột điều hướng bên trái: các khu vực trên Drive; đáy cột là dung lượng Drive đã dùng.

use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::format_size;
use crate::i18n::{Key, t};
use crate::state::DriveArea;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::progress_bar;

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
            .child(div().flex_1())
            .child(self.render_quota(pal))
            .into_any_element()
    }

    /// Dung lượng Drive của tài khoản đang dùng, ví dụ `14,4 GB / 15,0 GB`. Nằm ngay trên cụm tốc độ
    /// của thanh trạng thái nên không tranh chỗ với trạng thái tác vụ đang chạy.
    fn render_quota(&self, pal: Palette) -> Div {
        let lang = self.lang;
        let account = self.data.active_account();
        let text = format!(
            "{} / {}",
            format_size(account.quota_used, lang),
            format_size(account.quota_total, lang)
        );
        let fraction = if account.quota_total == 0 {
            0.0
        } else {
            account.quota_used as f32 / account.quota_total as f32
        };
        let color = if fraction > 0.9 {
            pal.danger
        } else if fraction > 0.75 {
            pal.warning
        } else {
            pal.primary
        };

        v_flex()
            .flex_none()
            .px_2p5()
            .pt_2p5()
            .pb_1()
            .gap_1p5()
            .border_t_1()
            .border_color(pal.border)
            .text_xs()
            .text_color(pal.muted_fg)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(icons::storage().xsmall())
                    .child(div().child(text)),
            )
            .child(progress_bar(pal, fraction, color))
    }
}
