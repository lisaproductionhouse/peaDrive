//! Danh sách dùng chung cho cả hai khung: thanh công cụ danh sách (tìm kiếm, lọc, chọn nhanh),
//! tiêu đề cột (bấm để sắp xếp), thân danh sách và từng dòng.
//! Logic chọn / sắp xếp nằm ở `app/select.rs`.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::{
    Icon, IconName, Selectable as _, Sizable as _, h_flex, input::Input, tooltip::Tooltip, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::format_size;
use crate::i18n::{Key, items, t, tf};
use crate::rows::Row;
use crate::state::{DriveArea, PaneKind, SortDir, SortKey};
use crate::ui::drag::DragPayload;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{
    CheckState, ClickHandler, action_button, check_box, empty_state, file_badge,
};

impl PeaDriveApp {
    /// Hàm xử lý khi bấm một mắt xích của breadcrumb (nhảy tới thư mục sâu `depth`).
    pub(crate) fn crumb_handler(
        &self,
        kind: PaneKind,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> ClickHandler {
        Rc::new(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.go_to_depth(kind, depth, window, cx);
        }))
    }

    // ── Thanh công cụ danh sách ───────────────────────────────────────────

    /// Ô tìm kiếm + (lọc "Chỉ mục tôi sở hữu") + đảo vùng chọn + chọn theo danh sách `.txt`.
    pub(crate) fn list_tools_bar(
        &self,
        pal: Palette,
        kind: PaneKind,
        has_rows: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let compact = self.layout.is_dual();

        let mut bar = h_flex()
            .h(px(38.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_1()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .child(
                div().flex_1().min_w(px(120.)).max_w(px(320.)).child(
                    Input::new(self.pane_search(kind))
                        .small()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(div().flex_1());

        if kind == PaneKind::Drive && !self.link_mode {
            bar = bar.child(
                action_button(
                    "tool-owned",
                    icons::owned_only(),
                    t(lang, Key::OwnedOnly),
                    compact,
                    // "Được chia sẻ với tôi" toàn là mục của người khác: lọc này vô nghĩa.
                    self.area == DriveArea::SharedWithMe,
                )
                .selected(self.owned_only)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_owned_only(cx);
                })),
            );
        }

        bar.child(
            action_button(
                "tool-invert",
                icons::invert(),
                t(lang, Key::InvertSelection),
                compact,
                !has_rows,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.invert_selection(kind, cx);
            })),
        )
        .child(
            action_button(
                "tool-import",
                icons::import_list(),
                t(lang, Key::ImportList),
                compact,
                !has_rows,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.action_import_list(kind, window, cx);
            })),
        )
        .into_any_element()
    }

    // ── Danh sách ─────────────────────────────────────────────────────────

    pub(crate) fn render_list(
        &self,
        pal: Palette,
        kind: PaneKind,
        rows: &[Row],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.list_header(pal, kind, rows, cx))
            .child(self.list_body(pal, kind, rows, cx))
            .into_any_element()
    }

    /// Ô tick tổng (không / một phần / tất cả) + tiêu đề cột bấm để sắp xếp.
    fn list_header(
        &self,
        pal: Palette,
        kind: PaneKind,
        rows: &[Row],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let list = self.pane_list(kind);
        let selected = rows.iter().filter(|r| list.selected.contains(&r.id)).count();
        let state = if selected == 0 {
            CheckState::Off
        } else if selected == rows.len() {
            CheckState::On
        } else {
            CheckState::Partial
        };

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
            .child(
                div()
                    .id("select-all")
                    .cursor_pointer()
                    .child(check_box(pal, state))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_select_all(kind, cx);
                    })),
            )
            .child(
                self.sort_title(pal, kind, SortKey::Name, t(lang, Key::ColName), 0, cx)
                    .flex_1(),
            )
            .child(
                self.sort_title(pal, kind, SortKey::Modified, t(lang, Key::ColModified), 1, cx)
                    .w(px(130.))
                    .flex_none(),
            )
            .child(
                self.sort_title(pal, kind, SortKey::Size, t(lang, Key::ColSize), 2, cx)
                    .w(px(84.))
                    .flex_none()
                    .justify_end(),
            )
            .into_any_element()
    }

    /// Một tiêu đề cột; cột đang sắp xếp có mũi tên chỉ chiều.
    fn sort_title(
        &self,
        pal: Palette,
        kind: PaneKind,
        key: SortKey,
        label: &'static str,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let sort = self.pane_list(kind).sort;
        let active = sort.key == key;

        let mut cell = h_flex()
            .id(("sort-col", ix))
            .gap_1()
            .items_center()
            .cursor_pointer()
            .text_color(if active { pal.fg } else { pal.muted_fg })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_sort(kind, key, cx);
            }))
            .child(label);
        if active {
            let arrow = match sort.dir {
                SortDir::Asc => IconName::ChevronUp,
                SortDir::Desc => IconName::ChevronDown,
            };
            cell = cell.child(Icon::new(arrow).xsmall());
        }
        cell
    }

    fn list_body(
        &self,
        pal: Palette,
        kind: PaneKind,
        rows: &[Row],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        // Id đổi theo thư mục đang mở => vào thư mục khác thì danh sách cuộn về đầu.
        let scope: usize = match kind {
            PaneKind::Drive => {
                (self.area as usize) * 100_000
                    + self.current_drive_path().last().copied().unwrap_or(0) as usize
            }
            PaneKind::Local => {
                self.local_volume * 100_000 + self.local_path.last().copied().unwrap_or(0) as usize
            }
        };

        // Các dòng đang chọn (đang hiển thị): nếu kéo một dòng thuộc nhóm này thì mang theo cả nhóm.
        let list = self.pane_list(kind);
        let drag_ids: Arc<[u32]> = rows
            .iter()
            .filter(|r| list.selected.contains(&r.id))
            .map(|r| r.id)
            .collect::<Vec<_>>()
            .into();

        let mut body = v_flex()
            .id(("list-body", scope))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll();
        if rows.is_empty() {
            let waiting_for_link = kind == PaneKind::Drive && self.link_mode && self.link.is_none();
            let filtered = !self.search_query(kind, cx).is_empty()
                || (kind == PaneKind::Drive && self.owned_only);
            let text = if waiting_for_link {
                t(lang, Key::LinkEmptyHint)
            } else if filtered {
                t(lang, Key::NoResults)
            } else {
                t(lang, Key::EmptyFolder)
            };
            body = body.child(empty_state(pal, text));
        }
        for (ix, row) in rows.iter().enumerate() {
            body = body.child(self.list_row(pal, kind, row, ix, &drag_ids, cx));
        }
        body.into_any_element()
    }

    fn list_row(
        &self,
        pal: Palette,
        kind: PaneKind,
        row: &Row,
        ix: usize,
        drag_ids: &Arc<[u32]>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let id = row.id;
        let selected = self.pane_list(kind).selected.contains(&id);

        // Ô tên: badge loại tệp + tên + (chấm cam nếu của người khác) + (mắt nếu chỉ xem).
        let mut name_cell = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .items_center()
            .child(file_badge(pal, row.kind, &row.ext))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(row.name.clone()),
            );
        if let Some(owner) = &row.other_owner {
            let tip = tf(lang, Key::OwnedBy, owner);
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
        if !row.can_modify {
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

        let size_text = match row.size {
            Some(bytes) => format_size(bytes, lang),
            None => "—".to_string(),
        };

        // Bấm ô tick: thêm / bớt đúng dòng này, không lan lên xử lý chọn của cả dòng.
        let checkbox = div()
            .id(("row-check", ix))
            .cursor_pointer()
            .child(check_box(pal, selected.into()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.toggle_row(kind, id, cx);
                    cx.stop_propagation();
                }),
            );

        let mut line = h_flex()
            .id(("row", ix))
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
            line = line.bg(pal.primary.opacity(0.14));
        } else {
            let hover = pal.accent.opacity(0.5);
            line = line.hover(move |style| style.bg(hover));
        }

        // Nhấp trọn vẹn (không kéo) vào dòng đang nằm trong vùng chọn nhiều dòng: thu vùng chọn về dòng này.
        line = line.on_click(cx.listener(move |this, _, _, cx| {
            this.row_click(kind, id, cx);
        }));

        // Kéo (chỉ ở chế độ 2 cột): mang theo cả nhóm đã chọn nếu dòng này đang nằm trong đó.
        if self.can_drag_from(kind) {
            let in_group = selected && drag_ids.len() > 1;
            let (ids, label): (Arc<[u32]>, String) = if in_group {
                (drag_ids.clone(), items(lang, drag_ids.len()))
            } else {
                (Arc::from(vec![id]), row.name.clone())
            };
            let payload = DragPayload {
                source: kind,
                ids,
                label: label.into(),
                dark: pal.dark,
            };
            line = line.on_drag(payload, |payload, _, _, cx| cx.new(|_| payload.clone()));
        }

        // Dòng thư mục là nơi thả: mục kéo từ khung kia, và (khung Drive) tệp từ hệ điều hành.
        if row.is_folder() {
            let highlight = pal.primary.opacity(0.22);
            line = line
                .on_drop(cx.listener(move |this, payload: &DragPayload, window, cx| {
                    this.drop_internal(payload, kind, Some(id), window, cx);
                }))
                .drag_over::<DragPayload>(move |style, payload, _, _| {
                    if payload.source != kind {
                        style.bg(highlight)
                    } else {
                        style
                    }
                });
            if kind == PaneKind::Drive {
                line = line
                    .on_drop(cx.listener(move |this, external: &ExternalPaths, window, cx| {
                        this.drop_external_files(external.paths().to_vec(), Some(id), window, cx);
                    }))
                    .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(highlight));
            }
        }

        line.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                let toggle = event.modifiers.control || event.modifiers.platform;
                this.row_mouse_down(
                    kind,
                    id,
                    event.click_count,
                    event.modifiers.shift,
                    toggle,
                    window,
                    cx,
                );
            }),
        )
        .child(checkbox)
        .child(name_cell)
        .child(
            div()
                .w(px(130.))
                .flex_none()
                .text_xs()
                .text_color(pal.muted_fg)
                .child(row.modified.clone()),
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
