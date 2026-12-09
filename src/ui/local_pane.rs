//! Pane "Máy tính" (chỉ hiện ở chế độ 2 cột): duyệt tệp cục bộ + lối tắt danh sách ổ đĩa.

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::data::LocalEntry;
use crate::format::format_size;
use crate::i18n::{Key, free_of, t, tf};
use crate::ui::palette::Palette;
use crate::ui::widgets::{
    breadcrumb, check_box, empty_state, file_badge, pane_title, progress_bar, v_divider,
};

impl PeaDriveApp {
    pub(crate) fn render_local_pane(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let body = if self.local_show_drives {
            self.local_drives_view(pal, cx)
        } else {
            self.local_list_view(pal, cx)
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(pane_title(pal, t(lang, Key::PaneComputer), pal.green))
            .child(self.local_top_bar(pal, cx))
            .child(self.local_action_bar(pal))
            .child(body)
            .into_any_element()
    }

    /// Nút "Ổ đĩa" (lối tắt về danh sách ổ đĩa) + breadcrumb thư mục hiện tại.
    fn local_top_bar(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let crumbs = if self.local_show_drives {
            vec![t(lang, Key::Drives).to_string()]
        } else {
            self.data.local_path.clone()
        };

        h_flex()
            .h(px(44.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(pal.border)
            .child(
                Button::new("local-drives")
                    .ghost()
                    .small()
                    .icon(IconName::Inbox)
                    .label(t(lang, Key::Drives))
                    .selected(self.local_show_drives)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.local_show_drives = !this.local_show_drives;
                        cx.notify();
                    })),
            )
            .child(breadcrumb(pal, crumbs))
            .into_any_element()
    }

    fn local_action_bar(&self, pal: Palette) -> AnyElement {
        let lang = self.lang;
        let has_selection = !self.local_selected.is_empty();
        let status_text = if self.local_show_drives {
            tf(
                lang,
                Key::ItemsCount,
                &self.data.local_volumes.len().to_string(),
            )
        } else if has_selection {
            tf(
                lang,
                Key::SelectedCount,
                &self.local_selected.len().to_string(),
            )
        } else {
            tf(
                lang,
                Key::ItemsCount,
                &self.data.local_entries.len().to_string(),
            )
        };

        h_flex()
            .h(px(40.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_1()
            .items_center()
            .border_b_1()
            .border_color(pal.border)
            .child(
                Button::new("local-new")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .label(t(lang, Key::NewFolder))
                    .disabled(self.local_show_drives),
            )
            .child(v_divider(pal))
            .child(
                Button::new("local-upload")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowUp)
                    .label(t(lang, Key::UploadToDrive))
                    .disabled(!has_selection || self.local_show_drives),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(status_text),
            )
            .into_any_element()
    }

    /// Danh sách ổ đĩa kèm thanh dung lượng trống.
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

        for (ix, vol) in self.data.local_volumes.iter().enumerate() {
            let used = vol.total.saturating_sub(vol.free);
            let fraction = if vol.total == 0 {
                0.0
            } else {
                used as f32 / vol.total as f32
            };
            let bar_color = if fraction > 0.9 { pal.danger } else { pal.primary };
            let mount = vol.mount.clone();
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
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_volume(mount.clone());
                    cx.notify();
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
                        .child(Icon::new(IconName::Inbox)),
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
                                .child(format!("{} ({})", vol.label, vol.mount)),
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

    /// Tiêu đề cột + danh sách tệp của thư mục hiện tại.
    fn local_list_view(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let ids: Vec<u32> = self.data.local_entries.iter().map(|e| e.id).collect();
        let all_selected =
            !ids.is_empty() && ids.iter().all(|id| self.local_selected.contains(id));

        let header = h_flex()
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
                    .id("local-select-all")
                    .cursor_pointer()
                    .child(check_box(pal, all_selected))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_local_select_all(&ids);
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
            );

        let mut body = v_flex()
            .id("local-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll();
        if self.data.local_entries.is_empty() {
            body = body.child(empty_state(pal, t(lang, Key::EmptyFolder)));
        }
        for (ix, entry) in self.data.local_entries.iter().enumerate() {
            body = body.child(self.local_row(pal, entry, ix, cx));
        }

        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn local_row(
        &self,
        pal: Palette,
        entry: &LocalEntry,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let id = entry.id;
        let selected = self.local_selected.contains(&id);
        let size_text = match entry.size {
            Some(bytes) => format_size(bytes, lang),
            None => "—".to_string(),
        };

        let mut row = h_flex()
            .id(("local-row", ix))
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
            this.toggle_local_selection(id);
            cx.notify();
        }))
        .child(check_box(pal, selected))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .items_center()
                .child(file_badge(pal, entry.kind, &entry.ext))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(entry.name.clone()),
                ),
        )
        .child(
            div()
                .w(px(130.))
                .flex_none()
                .text_xs()
                .text_color(pal.muted_fg)
                .child(entry.modified.clone()),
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
