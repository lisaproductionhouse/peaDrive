//! Khung Google Drive: dòng đường dẫn (Back + breadcrumb), thanh thao tác, thanh công cụ danh sách
//! và danh sách (phần danh sách dùng chung nằm ở `file_list.rs`).

use gpui_kit::component::{
    Disableable as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, items, t, tf};
use crate::rows::Row;
use crate::state::{DriveArea, PaneKind};
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{Crumb, action_button, breadcrumb, pane_title, v_divider};

impl PeaDriveApp {
    pub(crate) fn render_drive_pane(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let kind = PaneKind::Drive;
        let rows = self.rows(kind, cx);

        // `id` riêng cho mỗi khung: id con (nút, ô tick...) chỉ cần duy nhất trong khung của nó.
        // overflow_hidden: nội dung không bao giờ tràn sang khung bên cạnh.
        let mut pane = v_flex()
            .id("drive-pane")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden();
        if self.layout.is_dual() {
            pane = pane.child(pane_title(pal, t(lang, Key::PaneDrive), pal.blue));
        }
        pane.child(self.drive_path_bar(pal, &rows, cx))
            .child(self.drive_action_bar(pal, &rows, cx))
            .child(self.list_tools_bar(pal, kind, !rows.is_empty(), cx))
            .child(self.render_list(pal, kind, &rows, cx))
            .into_any_element()
    }

    /// Dòng 1: nút Quay lại + breadcrumb bấm được + số mục / số mục đã chọn.
    fn drive_path_bar(&self, pal: Palette, rows: &[Row], cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let list = self.pane_list(PaneKind::Drive);
        let selected = rows.iter().filter(|r| list.selected.contains(&r.id)).count();
        let status_text = if selected > 0 {
            tf(lang, Key::SelectedCount, &selected.to_string())
        } else {
            items(lang, rows.len())
        };

        // Mắt xích đầu = gốc khu vực; mắt xích cuối = vị trí hiện tại (không bấm được).
        let path = self.current_drive_path();
        let mut crumbs = vec![Crumb {
            label: t(lang, self.area.label_key()).to_string(),
            on_click: if path.is_empty() {
                None
            } else {
                Some(self.crumb_handler(PaneKind::Drive, 0, cx))
            },
        }];
        for (i, folder_id) in path.iter().enumerate() {
            let label = self
                .data
                .drive_item(*folder_id)
                .map(|item| item.name.clone())
                .unwrap_or_default();
            let is_last = i + 1 == path.len();
            crumbs.push(Crumb {
                label,
                on_click: if is_last {
                    None
                } else {
                    Some(self.crumb_handler(PaneKind::Drive, i + 1, cx))
                },
            });
        }

        h_flex()
            .h(px(42.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .child(
                Button::new("back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .disabled(!self.drive_can_go_back())
                    .tooltip(t(lang, Key::Back))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.go_back(PaneKind::Drive, window, cx);
                    })),
            )
            .child(breadcrumb(pal, crumbs))
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(status_text),
            )
            .into_any_element()
    }

    /// Dòng 2: thao tác trên mục đã chọn. Mục chỉ-xem => sửa / xóa / chia sẻ bị làm mờ.
    /// Trong thùng rác chỉ còn Khôi phục và Xóa vĩnh viễn.
    fn drive_action_bar(&self, pal: Palette, rows: &[Row], cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let compact = self.layout.is_dual();
        let list = self.pane_list(PaneKind::Drive);
        let selected: Vec<&Row> = rows.iter().filter(|r| list.selected.contains(&r.id)).collect();
        let has_selection = !selected.is_empty();
        let can_modify = has_selection && selected.iter().all(|r| r.can_modify);
        // Phần 3: thêm `&& !link_mode` để khóa khi đang ở chế độ Link Drive.
        let editable = self.drive_area_is_editable();

        let bar = h_flex()
            .h(px(38.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_1()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border);

        if self.area == DriveArea::Trash {
            return bar
                .child(
                    action_button(
                        "act-restore",
                        icons::restore(),
                        t(lang, Key::Restore),
                        compact,
                        !has_selection,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.action_restore(window, cx);
                    })),
                )
                .child(
                    action_button(
                        "act-delete",
                        icons::delete_forever(),
                        t(lang, Key::DeleteForever),
                        compact,
                        !has_selection,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.action_delete_forever(window, cx);
                    })),
                )
                .into_any_element();
        }

        bar.child(
            action_button(
                "act-new",
                icons::new_folder(),
                t(lang, Key::NewFolder),
                compact,
                !editable,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_new_folder(PaneKind::Drive, window, cx);
            })),
        )
        // Phần 4: hộp thoại chọn tệp + kéo-thả dùng chung một luồng tải lên.
        .child(action_button(
            "act-upload",
            icons::upload(),
            t(lang, Key::Upload),
            compact,
            !editable,
        ))
        .child(v_divider(pal))
        .child(
            action_button(
                "act-download",
                icons::download(),
                t(lang, Key::Download),
                compact,
                !has_selection,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_download(window, cx);
            })),
        )
        .child(
            action_button(
                "act-share",
                icons::share_link(),
                t(lang, Key::Share),
                compact,
                !can_modify,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_share(window, cx);
            })),
        )
        .child(
            action_button(
                "act-rename",
                icons::rename(),
                t(lang, Key::Rename),
                compact,
                !(can_modify && selected.len() == 1),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_rename(PaneKind::Drive, window, cx);
            })),
        )
        .child(
            action_button(
                "act-trash",
                icons::trash(),
                t(lang, Key::MoveToTrash),
                compact,
                !can_modify,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_trash(window, cx);
            })),
        )
        .into_any_element()
    }
}
