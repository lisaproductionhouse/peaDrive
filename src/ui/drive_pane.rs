//! Pane Google Drive: dòng đường dẫn, thanh thao tác (kèm tìm kiếm), tiêu đề cột và danh sách tệp.
//!
//! Bố cục hai dòng để breadcrumb luôn có cả bề ngang: dòng 1 = Back + breadcrumb + số mục,
//! dòng 2 = thao tác + ô tìm kiếm. Ở chế độ 2 cột các nút thao tác chỉ còn icon (nhãn là tooltip).

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::data::{DriveItem, Owner};
use crate::format::format_size;
use crate::i18n::{Key, t, tf};
use crate::state::DriveArea;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{
    action_button, breadcrumb, check_box, empty_state, file_badge, pane_title, v_divider,
};

impl PeaDriveApp {
    pub(crate) fn render_drive_pane(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let rows = self.visible_drive_items(cx);

        // overflow_hidden: nội dung không bao giờ tràn sang pane bên cạnh.
        let mut pane = v_flex().flex_1().min_w_0().h_full().overflow_hidden();
        if self.layout.is_dual() {
            pane = pane.child(pane_title(pal, t(lang, Key::PaneDrive), pal.blue));
        }
        pane.child(self.drive_path_bar(pal, &rows))
            .child(self.drive_action_bar(pal, &rows))
            .child(self.drive_column_header(pal, &rows, cx))
            .child(self.drive_list(pal, &rows, cx))
            .into_any_element()
    }

    fn drive_crumbs(&self) -> Vec<String> {
        match self.area {
            DriveArea::MyDrive => {
                let mut crumbs = vec![t(self.lang, Key::NavMyDrive).to_string()];
                crumbs.extend(self.data.drive_path.iter().cloned());
                crumbs
            }
            other => vec![t(self.lang, other.label_key()).to_string()],
        }
    }

    /// Dòng 1: nút Quay lại + breadcrumb + số mục / số mục đã chọn.
    fn drive_path_bar(&self, pal: Palette, rows: &[DriveItem]) -> AnyElement {
        let lang = self.lang;
        let can_back = self.area == DriveArea::MyDrive && !self.data.drive_path.is_empty();
        let selected_count = rows
            .iter()
            .filter(|r| self.drive_selected.contains(&r.id))
            .count();
        let status_text = if selected_count > 0 {
            tf(lang, Key::SelectedCount, &selected_count.to_string())
        } else {
            tf(lang, Key::ItemsCount, &rows.len().to_string())
        };

        h_flex()
            .h(px(44.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .child(
                // Phần 2: bấm để lên thư mục cha.
                Button::new("drive-back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .disabled(!can_back)
                    .tooltip(t(lang, Key::Back)),
            )
            .child(breadcrumb(pal, self.drive_crumbs()))
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(status_text),
            )
            .into_any_element()
    }

    /// Dòng 2: thao tác trên mục đã chọn + ô tìm kiếm.
    /// Mục chỉ-xem => các thao tác sửa / xóa / chia sẻ bị làm mờ.
    fn drive_action_bar(&self, pal: Palette, rows: &[DriveItem]) -> AnyElement {
        let lang = self.lang;
        let compact = self.layout.is_dual();
        let selected: Vec<&DriveItem> = rows
            .iter()
            .filter(|r| self.drive_selected.contains(&r.id))
            .collect();
        let has_selection = !selected.is_empty();
        let can_modify = has_selection && selected.iter().all(|r| r.access.can_modify());
        // Phần 3: thêm `&& !link_mode` để khóa khi đang ở chế độ Link Drive.
        let editable_area = self.area == DriveArea::MyDrive;
        let in_trash = self.area == DriveArea::Trash;
        let search_width = if compact { 150. } else { 220. };

        h_flex()
            .h(px(40.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_1()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .child(action_button(
                "drive-new",
                icons::new_folder(),
                t(lang, Key::NewFolder),
                compact,
                !editable_area,
            ))
            .child(action_button(
                "drive-upload",
                icons::upload(),
                t(lang, Key::Upload),
                compact,
                !editable_area,
            ))
            .child(v_divider(pal))
            .child(action_button(
                "drive-download",
                icons::download(),
                t(lang, Key::Download),
                compact,
                !has_selection,
            ))
            .child(action_button(
                "drive-share",
                icons::share_link(),
                t(lang, Key::Share),
                compact,
                !can_modify || in_trash,
            ))
            .child(action_button(
                "drive-rename",
                icons::rename(),
                t(lang, Key::Rename),
                compact,
                !(can_modify && selected.len() == 1) || in_trash,
            ))
            .child(action_button(
                "drive-trash",
                icons::trash(),
                t(lang, Key::MoveToTrash),
                compact,
                !can_modify || in_trash,
            ))
            .child(div().flex_1())
            .child(
                div().w(px(search_width)).flex_none().child(
                    Input::new(&self.drive_search)
                        .small()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .into_any_element()
    }

    fn drive_column_header(
        &self,
        pal: Palette,
        rows: &[DriveItem],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        let all_selected =
            !ids.is_empty() && ids.iter().all(|id| self.drive_selected.contains(id));

        h_flex()
            .h(px(30.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(pal.border)
            .text_xs()
            .text_color(pal.muted_fg)
            .child(
                div()
                    .id("drive-select-all")
                    .cursor_pointer()
                    .child(check_box(pal, all_selected))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_select_all(&ids);
                        cx.notify();
                    })),
            )
            .child(div().flex_1().child(t(lang, Key::ColName)))
            .child(
                div()
                    .w(px(130.))
                    .flex_none()
                    .child(t(lang, Key::ColModified)),
            )
            .child(
                h_flex()
                    .w(px(84.))
                    .flex_none()
                    .justify_end()
                    .child(t(lang, Key::ColSize)),
            )
            .into_any_element()
    }

    fn drive_list(&self, pal: Palette, rows: &[DriveItem], cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let mut body = v_flex()
            .id("drive-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll();
        if rows.is_empty() {
            body = body.child(empty_state(pal, t(lang, Key::EmptyFolder)));
        }
        for (ix, item) in rows.iter().enumerate() {
            body = body.child(self.drive_row(pal, item, ix, cx));
        }
        body.into_any_element()
    }

    fn drive_row(
        &self,
        pal: Palette,
        item: &DriveItem,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let id = item.id;
        let selected = self.drive_selected.contains(&id);

        // Ô tên: badge loại tệp + tên + (chấm cam nếu của người khác) + (biểu tượng mắt nếu chỉ xem).
        let mut name_cell = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .items_center()
            .child(file_badge(pal, item.kind, &item.ext))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(item.name.clone()),
            );

        if let Owner::Other { name, .. } = &item.owner {
            let tip = tf(lang, Key::OwnedBy, name);
            name_cell = name_cell.child(
                div()
                    .id(("owner-dot", ix))
                    .size(px(8.))
                    .flex_none()
                    .rounded_full()
                    .bg(pal.orange)
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
            );
        }
        if !item.access.can_modify() {
            let tip = t(lang, Key::ViewOnly);
            name_cell = name_cell.child(
                div()
                    .id(("view-only", ix))
                    .flex_none()
                    .text_color(pal.muted_fg)
                    .child(Icon::new(IconName::Eye).xsmall())
                    .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx)),
            );
        }

        let size_text = match item.size {
            Some(bytes) => format_size(bytes, lang),
            None => "—".to_string(),
        };

        let mut row = h_flex()
            .id(("drive-row", ix))
            .h(px(38.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_3()
            .items_center()
            .cursor_pointer()
            .border_b_1()
            .border_color(pal.border.opacity(0.5));
        if selected {
            row = row.bg(pal.primary.opacity(0.14));
        } else {
            let hover = pal.accent.opacity(0.5);
            row = row.hover(move |style| style.bg(hover));
        }

        row.on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_drive_selection(id);
            cx.notify();
        }))
        .child(check_box(pal, selected))
        .child(name_cell)
        .child(
            div()
                .w(px(130.))
                .flex_none()
                .text_xs()
                .text_color(pal.muted_fg)
                .child(item.modified.clone()),
        )
        .child(
            h_flex()
                .w(px(84.))
                .flex_none()
                .text_xs()
                .text_color(pal.muted_fg)
                .justify_end()
                .child(size_text),
        )
        .into_any_element()
    }
}
