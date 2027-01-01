//! Khung "Máy tính" (chỉ hiện ở chế độ 2 cột): duyệt tệp cục bộ + danh sách ổ đĩa kèm dung lượng trống.
//! Danh sách tệp dùng chung với khung Drive (`file_list.rs`).

use gpui_kit::component::{Icon, 
    Disableable as _, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::format_size;
use crate::i18n::{Key, Lang, free_of, items, t, tf};
use crate::rows::Row;
use crate::state::PaneKind;
use crate::ui::drag::DragPayload;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{Crumb, action_button, active_edge, breadcrumb, progress_bar};

impl PeaDriveApp {
    pub(crate) fn render_local_pane(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let kind = PaneKind::Local;

        let pane = v_flex()
            .id("local-pane")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            // Phím tắt tác động lên khung vừa được bấm.
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.set_active_pane(PaneKind::Local, cx);
            }));
        let mut pane = active_edge(pane, pal, self.active_pane == kind);

        if self.local_show_drives {
            pane = pane
                .child(self.local_path_bar(pal, &[], cx))
                .child(self.local_drives_view(pal, cx));
        } else {
            let rows = self.rows(kind, cx);
            let actions = self.local_actions(&rows, cx);
            // Dải "chỉ đọc" nằm đáy khung (như thông báo của khung Drive) để hai khung thẳng hàng.
            pane = pane
                .child(self.local_path_bar(pal, &rows, cx))
                .child(self.pane_toolbar(pal, kind, actions, !rows.is_empty(), true, cx))
                .child(self.render_list(pal, kind, &rows, cx))
                .children((!self.local_can_add()).then(|| self.read_only_notice(pal)));
        }
        pane
            // Thả các mục kéo từ khung Drive vào đây = tải xuống về thư mục đang mở.
            .on_drop(cx.listener(|this, payload: &DragPayload, window, cx| {
                this.drop_internal(payload, PaneKind::Local, None, window, cx);
            }))
            .child(self.drop_overlay(pal, PaneKind::Local))
            .into_any_element()
    }

    /// Dòng 1: Quay lại + lối tắt "Ổ đĩa" + breadcrumb bấm được + số mục.
    fn local_path_bar(&self, pal: Palette, rows: &[Row], cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;

        let mut crumbs: Vec<Crumb> = Vec::new();
        let status_text = if self.local_show_drives {
            crumbs.push(Crumb {
                label: t(lang, Key::Drives).to_string(),
                on_click: None,
            });
            items(lang, self.data.places.len() + self.data.local_volumes.len())
        } else {
            let volume_label = self
                .data
                .local_volumes
                .get(self.local_volume)
                .map(|v| {
                    if v.label == v.mount {
                        v.label.clone()
                    } else {
                        format!("{} ({})", v.label, v.mount)
                    }
                })
                .unwrap_or_default();
            crumbs.push(Crumb {
                label: volume_label,
                on_click: if self.local_path.is_empty() {
                    None
                } else {
                    Some(self.crumb_handler(PaneKind::Local, 0, cx))
                },
            });
            for (i, folder_id) in self.local_path.iter().enumerate() {
                let label = self
                    .data
                    .local_entry(*folder_id)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
                let is_last = i + 1 == self.local_path.len();
                crumbs.push(Crumb {
                    label,
                    on_click: if is_last {
                        None
                    } else {
                        Some(self.crumb_handler(PaneKind::Local, i + 1, cx))
                    },
                });
            }
            let list = self.pane_list(PaneKind::Local);
            let selected = rows.iter().filter(|r| list.selected.contains(&r.id)).count();
            if selected > 0 {
                tf(lang, Key::SelectedCount, &selected.to_string())
            } else {
                items(lang, rows.len())
            }
        };

        h_flex()
            .h(px(42.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_1()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .child(
                Button::new("back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .disabled(self.local_show_drives)
                    .tooltip(t(lang, Key::Back))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.go_back(PaneKind::Local, window, cx);
                    })),
            )
            .child(
                Button::new("drives")
                    .ghost()
                    .small()
                    .icon(icons::drives())
                    .tooltip(t(lang, Key::Drives))
                    .selected(self.local_show_drives)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.local_toggle_drives(window, cx);
                    })),
            )
            .child(div().w(px(4.)).flex_none())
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

    /// Dải báo thư mục đang mở không ghi được (tải về đây sẽ hỏi chuyển sang thư mục của app).
    fn read_only_notice(&self, pal: Palette) -> Div {
        h_flex()
            .w_full()
            .flex_none()
            .px_3()
            .py_2()
            .gap_2()
            .items_center()
            .overflow_hidden()
            .border_t_1()
            .border_color(pal.border)
            .bg(pal.warning.opacity(0.12))
            .text_xs()
            .text_color(pal.warning)
            .child(icons::lock().xsmall())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(t(self.lang, Key::ReadOnlyNotice)),
            )
    }

    /// Các nút thao tác. Khung này chỉ tồn tại ở chế độ 2 cột nên luôn dùng nút gọn (icon + tooltip).
    fn local_actions(&self, rows: &[Row], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let lang = self.lang;
        let list = self.pane_list(PaneKind::Local);
        let selected: Vec<&Row> = rows.iter().filter(|r| list.selected.contains(&r.id)).collect();
        let can_add = self.local_can_add();
        let can_rename = selected.len() == 1 && selected[0].can_modify;
        // Tải lên cần có thư mục Drive đích đang mở và cho phép ghi.
        let can_upload = !selected.is_empty() && self.drive_can_upload();

        vec![
            action_button(
                "act-new",
                icons::new_folder(),
                t(lang, Key::NewFolder),
                t(lang, Key::NewFolder),
                true,
                !can_add,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_new_folder(PaneKind::Local, window, cx);
            }))
            .into_any_element(),
            action_button(
                "act-upload",
                icons::upload(),
                t(lang, Key::UploadToDrive),
                t(lang, Key::UploadToDrive),
                true,
                !can_upload,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_upload_local(window, cx);
            }))
            .into_any_element(),
            // Luôn bấm được: thư mục nguồn chọn trong modal, không phụ thuộc thư mục đang mở.
            action_button(
                "act-smart",
                icons::smart(),
                t(lang, Key::SmartUpload),
                t(lang, Key::SmartUpload),
                true,
                false,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_open_smart_dialog(window, cx);
            }))
            .into_any_element(),
            action_button(
                "act-rename",
                icons::rename(),
                t(lang, Key::Rename),
                t(lang, Key::Rename),
                true,
                !can_rename,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_rename(PaneKind::Local, window, cx);
            }))
            .into_any_element(),
        ]
    }

    /// Danh sách ổ đĩa kèm thanh dung lượng trống; bấm một ổ để mở.
    fn local_drives_view(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let mut body = v_flex()
            .id("local-volumes")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p_3()
            .gap_2();

        // Lối tắt thư mục thường dùng (như bản cũ), cùng kiểu thẻ với ổ đĩa.
        if !self.data.places.is_empty() {
            let hover = pal.accent.opacity(0.5);
            let shortcuts = self.data.places.iter().enumerate().map(|(ix, (name, path))| {
                let path = path.clone();
                h_flex()
                    .id(("place", ix))
                    .gap_2()
                    .px_3()
                    .py_2()
                    .items_center()
                    .rounded_lg()
                    .border_1()
                    .border_color(pal.border)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(Icon::new(IconName::Folder).text_color(pal.muted_fg))
                    .child(div().text_sm().child(place_label(lang, name)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.local_open_path(&path, window, cx);
                    }))
            });
            body = body.child(h_flex().w_full().flex_none().flex_wrap().gap_2().children(shortcuts));
        }

        for (ix, vol) in self.data.local_volumes.iter().enumerate() {
            let used = vol.total.saturating_sub(vol.free);
            let fraction = if vol.total == 0 {
                0.0
            } else {
                used as f32 / vol.total as f32
            };
            let bar_color = if fraction > 0.9 { pal.danger } else { pal.primary };
            let hover = pal.accent.opacity(0.5);

            let card = h_flex()
                .id(("volume", ix))
                .w_full()
                .flex_none()
                .gap_3()
                .p_3()
                .items_center()
                .rounded_lg()
                .border_1()
                .border_color(pal.border)
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.local_open_volume(ix, window, cx);
                }))
                .child(
                    div()
                        .size(px(36.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .bg(pal.accent)
                        .child(icons::drives()),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(if vol.label == vol.mount {
                                    vol.label.clone()
                                } else {
                                    format!("{} ({})", vol.label, vol.mount)
                                }),
                        )
                        .child(progress_bar(pal, fraction, bar_color))
                        .child(
                            div().text_xs().text_color(pal.muted_fg).child(free_of(
                                lang,
                                &format_size(vol.free, lang),
                                &format_size(vol.total, lang),
                            )),
                        ),
                );
            body = body.child(card);
        }
        body.into_any_element()
    }
}

/// Tên lối tắt theo ngôn ngữ (lõi trả tên tiếng Anh).
fn place_label(lang: Lang, name: &str) -> &'static str {
    let key = match name {
        "Desktop" => Key::PlaceDesktop,
        "Documents" => Key::PlaceDocuments,
        "Downloads" => Key::PlaceDownloads,
        "Pictures" => Key::PlacePictures,
        "Music" => Key::PlaceMusic,
        "Videos" => Key::PlaceVideos,
        _ => Key::PlaceHome,
    };
    t(lang, key)
}
