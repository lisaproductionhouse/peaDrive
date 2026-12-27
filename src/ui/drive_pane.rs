//! Khung Google Drive: cụm chuyển nguồn (Drive của tôi / Link Drive), dòng đường dẫn, dải thông báo theo
//! khu vực, thanh thao tác, thanh công cụ danh sách và danh sách (phần danh sách dùng chung nằm ở `file_list.rs`).

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    spinner::Spinner,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::format_size;
use crate::i18n::{Key, items, storage_usage, t, tf};
use crate::rows::Row;
use crate::state::{DriveArea, PaneKind};
use crate::ui::drag::DragPayload;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{Crumb, action_button, breadcrumb, pane_title, progress_bar, v_divider};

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
            .overflow_hidden()
            // Phím tắt tác động lên khung vừa được bấm.
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.set_active_pane(PaneKind::Drive, cx);
            }));
        if self.layout.is_dual() {
            let active = self.active_pane == PaneKind::Drive;
            pane = pane.child(pane_title(pal, t(lang, Key::PaneDrive), pal.blue, active));
        }
        pane = pane.child(self.source_bar(pal, cx));
        pane = pane.child(self.drive_path_bar(pal, &rows, cx));
        if let Some(notice) = self.drive_notice(pal) {
            pane = pane.child(notice);
        }
        pane.child(self.drive_action_bar(pal, &rows, cx))
            .child(self.list_tools_bar(pal, kind, !rows.is_empty(), cx))
            .child(self.render_list(pal, kind, &rows, cx))
            // Thả vào vùng làm việc của Drive: tệp từ File Explorer / Finder, hoặc mục kéo từ khung Máy tính.
            .on_drop(cx.listener(|this, external: &ExternalPaths, window, cx| {
                this.drop_external_files(external.paths().to_vec(), None, window, cx);
            }))
            .on_drop(cx.listener(|this, payload: &DragPayload, window, cx| {
                this.drop_internal(payload, PaneKind::Drive, None, window, cx);
            }))
            // Lớp phủ phản hồi khi kéo ngang qua: luôn là phần tử cuối để nằm trên cùng.
            .child(self.drop_overlay(pal, PaneKind::Drive))
            .into_any_element()
    }

    /// Đầu khung Drive: cụm chuyển nguồn "Drive của tôi | Link Drive". Ở Link Drive có thêm ô dán link,
    /// nút mở (hoặc Enter) và lỗi ngay bên dưới.
    fn source_bar(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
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

        // Khung hẹp (2 cột ở cửa sổ nhỏ nhất): ô dán link tự xuống dòng thay vì bị bóp còn vài ký tự.
        let mut row = h_flex()
            .min_h(px(44.))
            .w_full()
            .flex_none()
            .flex_wrap()
            .px_3()
            .py(px(6.))
            .gap_x_2()
            .gap_y_1p5()
            .items_center()
            .overflow_hidden()
            .child(switch);
        if self.link_mode {
            row = row.child(
                h_flex()
                    .flex_1()
                    .min_w(px(220.))
                    .gap_2()
                    .items_center()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.link_input)
                                .small()
                                .cleanable(true)
                                .prefix(icons::link_mode().small()),
                        ),
                    )
                    .child(self.link_open_button(pal, cx)),
            );
        }

        v_flex()
            .w_full()
            .flex_none()
            .border_b_1()
            .border_color(pal.border)
            .child(row)
            .children(self.link_error.filter(|_| self.link_mode).map(|key| {
                div()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(pal.danger)
                    .child(t(lang, key))
            }))
            .into_any_element()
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

        let folder_name = |id: u32| -> String {
            self.data
                .drive_item(id)
                .map(|i| i.name.clone())
                .unwrap_or_default()
        };
        // Gốc của breadcrumb: tên gốc link, hoặc tên khu vực.
        let root_label = match self.active_link() {
            Some(link) => folder_name(link.root),
            None if self.link_mode => t(lang, Key::LinkMode).to_string(),
            None => t(lang, self.area.label_key()).to_string(),
        };

        // Mắt xích đầu = gốc; mắt xích cuối = vị trí hiện tại (không bấm được).
        let path = self.current_drive_path();
        let mut crumbs = vec![Crumb {
            label: root_label,
            on_click: if path.is_empty() {
                None
            } else {
                Some(self.crumb_handler(PaneKind::Drive, 0, cx))
            },
        }];
        for (i, folder_id) in path.iter().enumerate() {
            let is_last = i + 1 == path.len();
            crumbs.push(Crumb {
                label: folder_name(*folder_id),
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

    /// Dải thông báo theo khu vực: thời hạn của Thùng rác, dung lượng của Bộ nhớ.
    fn drive_notice(&self, pal: Palette) -> Option<AnyElement> {
        if self.link_mode {
            return None;
        }
        let lang = self.lang;
        let base = h_flex()
            .w_full()
            .flex_none()
            .px_3()
            .py_2()
            .gap_2()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .text_xs();

        match self.area {
            DriveArea::Trash => Some(
                base.bg(pal.muted.opacity(0.3))
                    .text_color(pal.muted_fg)
                    .child(Icon::new(IconName::Info).xsmall())
                    .child(div().min_w_0().truncate().child(t(lang, Key::TrashNotice)))
                    .into_any_element(),
            ),
            DriveArea::Storage => {
                let account = self.data.active_account();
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
                let usage = storage_usage(
                    lang,
                    &format_size(account.quota_used, lang),
                    &format_size(account.quota_total, lang),
                );
                Some(
                    base.bg(pal.muted.opacity(0.3))
                        .text_color(pal.muted_fg)
                        .child(div().flex_none().whitespace_nowrap().child(usage))
                        .child(progress_bar(pal, fraction, color).w(px(120.)).flex_none())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(t(lang, Key::StorageNotice)),
                        )
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    /// Dòng 2: thao tác trên mục đã chọn (link giống hệt Drive). Mục chỉ-xem => sửa / xóa / chia sẻ bị
    /// làm mờ; thùng rác chỉ còn Khôi phục / Xóa vĩnh viễn / Dọn sạch.
    fn drive_action_bar(&self, pal: Palette, rows: &[Row], cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let compact = self.layout.is_dual();
        let list = self.pane_list(PaneKind::Drive);
        let selected: Vec<&Row> = rows.iter().filter(|r| list.selected.contains(&r.id)).collect();
        let has_selection = !selected.is_empty();
        let can_modify = has_selection && selected.iter().all(|r| r.can_modify);
        // Tạo / tải lên: "Drive của tôi" hoặc link thư mục, ở thư mục có quyền sửa.
        let editable = self.drive_can_add();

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

        let download = action_button(
            "act-download",
            icons::download(),
            t(lang, Key::Download),
            compact,
            !has_selection,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.action_download(window, cx);
        }));

        if self.in_trash() {
            let has_trash = self.data.has_trash();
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
                .child(v_divider(pal))
                .child(
                    action_button(
                        "act-empty",
                        icons::trash(),
                        t(lang, Key::EmptyTrash),
                        compact,
                        !has_trash,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.action_empty_trash(window, cx);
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
        // Tải lên: hộp thoại chọn của hệ điều hành, cùng luồng với kéo-thả (xem `app/dnd.rs`).
        .child(
            action_button(
                "act-upload",
                icons::upload(),
                t(lang, Key::Upload),
                compact,
                !editable,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_upload(false, window, cx);
            })),
        )
        .child(
            action_button(
                "act-upload-folder",
                icons::upload_folder(),
                t(lang, Key::UploadFolder),
                compact,
                !editable,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_upload(true, window, cx);
            })),
        )
        .child(v_divider(pal))
        .child(download)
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
