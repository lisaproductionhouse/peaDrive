//! Rail điều hướng bên trái (icon dọc): các khu vực trên Drive; ở đáy là nút Hàng đợi (kèm số tác vụ
//! chưa xong) và Cài đặt. Tên từng nút hiện khi rê chuột.

use gpui_kit::component::{Icon, IconName, Sizable as _, tooltip::Tooltip, v_flex};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, t};
use crate::state::DriveArea;
use crate::ui::icons;
use crate::ui::palette::Palette;

/// Bề rộng rail (header dùng để canh avatar thẳng trục).
pub(crate) const RAIL_WIDTH: f32 = 64.0;

fn area_icon(area: DriveArea) -> Icon {
    match area {
        DriveArea::MyDrive => icons::my_drive(),
        DriveArea::SharedWithMe => icons::shared(),
        DriveArea::Starred => icons::starred(),
        DriveArea::Trash => icons::trash(),
        DriveArea::Storage => icons::storage(),
    }
}

/// Một nút icon của rail; `active` thì tô nền.
fn rail_button(pal: Palette, id: impl Into<ElementId>, icon: Icon, active: bool) -> Stateful<Div> {
    let button = div()
        .id(id)
        .relative()
        .w(px(44.))
        .h(px(40.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .text_color(if active { pal.accent_fg } else { pal.fg })
        .child(icon.with_size(px(18.)));
    if active {
        button.bg(pal.accent)
    } else {
        let hover = pal.accent.opacity(0.5);
        button.hover(move |style| style.bg(hover))
    }
}

impl PeaDriveApp {
    pub(crate) fn render_nav(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let mac = cfg!(target_os = "macos");

        let mut areas = v_flex().items_center().gap_1();
        for (ix, area) in DriveArea::ALL.into_iter().enumerate() {
            // Ở Chế độ Link không khu vực nào được tô sáng.
            let active = self.area == area && !self.link_mode;
            let label = t(lang, area.label_key());
            areas = areas.child(
                rail_button(pal, ("nav-item", ix), area_icon(area), active)
                    .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_area(area, window, cx);
                    })),
            );
        }

        // Số tác vụ chưa kết thúc (không tính Hoàn tất / Đã hủy).
        let pending = self.data.pending_count();
        let queue_tip: SharedString = format!(
            "{} ({})",
            t(lang, Key::Transfers),
            if mac { "⌘J" } else { "Ctrl+J" }
        )
        .into();
        let mut queue = rail_button(pal, "rail-queue", icons::transfers(), self.queue_open)
            .tooltip(move |window, cx| Tooltip::new(queue_tip.clone()).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_queue(cx);
            }));
        if pending > 0 {
            let count = if pending > 99 {
                "99+".to_string()
            } else {
                pending.to_string()
            };
            queue = queue.child(
                div()
                    .absolute()
                    .top(px(2.))
                    .right(px(2.))
                    .min_w(px(16.))
                    .h(px(16.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(pal.primary)
                    .text_color(pal.primary_fg)
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .child(count),
            );
        }

        // Modal Cài đặt (cũng mở bằng Ctrl+, / Cmd+,).
        let settings_tip: SharedString = if mac {
            t(lang, Key::TipSettings).replace("Ctrl+,", "⌘,").into()
        } else {
            t(lang, Key::TipSettings).into()
        };
        let settings = rail_button(
            pal,
            "rail-settings",
            Icon::new(IconName::Settings),
            false,
        )
        .tooltip(move |window, cx| Tooltip::new(settings_tip.clone()).build(window, cx))
        .on_click(cx.listener(|this, _, window, cx| {
            this.action_open_settings(window, cx);
        }));

        v_flex()
            .w(px(RAIL_WIDTH))
            .h_full()
            .flex_none()
            .py_2()
            .gap_1()
            .items_center()
            .bg(pal.sidebar)
            .border_r_1()
            .border_color(pal.border)
            .child(areas)
            .child(div().flex_1())
            .child(queue)
            .child(settings)
            .into_any_element()
    }
}
