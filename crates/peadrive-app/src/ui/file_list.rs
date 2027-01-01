//! Danh sách dùng chung cho cả hai khung: thanh công cụ một hàng (thao tác, icon tìm kiếm, lọc, chọn nhanh),
//! tiêu đề cột (bấm để sắp xếp), thân danh sách (danh sách ảo: chỉ dựng các dòng đang thấy),
//! menu chuột phải và các màn hình rỗng. Logic chọn / sắp xếp nằm ở `app/select.rs`.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::{
    Icon, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    menu::{ContextMenuExt as _, PopupMenu},
    scroll::ScrollableElement as _,
    spinner::Spinner,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::format_size;
use crate::i18n::{Key, items, t, tf};
use crate::keys;
use crate::rows::Row;
use crate::state::{DriveArea, PaneKind, SortDir, SortKey};
use crate::ui::drag::DragPayload;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{
    ClickHandler, action_button, check_box, empty_view, file_badge,
};

/// Bề rộng ô tìm kiếm trên thanh công cụ.
const SEARCH_MIN_WIDTH: f32 = 120.0;
const SEARCH_MAX_WIDTH: f32 = 260.0;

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

    // ── Thanh công cụ ─────────────────────────────────────────────────────

    /// Một hàng duy nhất: các thao tác `actions` bên trái; bên phải là tìm kiếm (icon kính lúp, bấm thì
    /// mở ô nhập tại chỗ), lọc "mục sở hữu" (khung Drive) và chọn theo danh sách `.txt`.
    /// `compact`: hai nút cuối chỉ còn icon.
    pub(crate) fn pane_toolbar(
        &self,
        pal: Palette,
        kind: PaneKind,
        actions: Vec<AnyElement>,
        has_rows: bool,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        // Chỗ còn lại của hàng: icon kính lúp, hoặc ô nhập (có giới hạn bề rộng), dạt về bên phải.
        let search_slot = if self.search_is_open(kind, cx) {
            let search = Input::new(self.pane_search(kind))
                .small()
                .cleanable(true)
                .prefix(Icon::new(IconName::Search).small());
            h_flex()
                .flex_1()
                .min_w(px(SEARCH_MIN_WIDTH))
                .pl_2()
                .justify_end()
                .child(div().w_full().max_w(px(SEARCH_MAX_WIDTH)).child(search))
        } else {
            let tip: SharedString = if cfg!(target_os = "macos") {
                t(lang, Key::TipSearch).replace("Ctrl+", "⌘").into()
            } else {
                t(lang, Key::TipSearch).into()
            };
            let button = Button::new("tool-search")
                .ghost()
                .small()
                .icon(icons::search())
                .tooltip(tip)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_search(kind, window, cx);
                }));
            h_flex().flex_1().min_w_0().justify_end().child(button)
        };

        let mut bar = h_flex()
            .h(px(40.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_1()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .children(actions)
            .child(search_slot);

        if kind == PaneKind::Drive {
            bar = bar.child(
                action_button(
                    "tool-owned",
                    icons::owned_only(),
                    t(lang, Key::OwnedShort),
                    t(lang, Key::OwnedOnly),
                    compact,
                    // "Được chia sẻ với tôi" toàn là mục của người khác: lọc này vô nghĩa.
                    !self.link_mode && self.area == DriveArea::SharedWithMe,
                )
                .selected(self.owned_filter_active())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_owned_only(cx);
                })),
            );
        }

        bar.child(
            action_button(
                "tool-import",
                icons::import_list(),
                t(lang, Key::ImportShort),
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
        rows: &Rc<Vec<Row>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.list_header(pal, kind, cx))
            .child(self.list_body(pal, kind, rows, cx))
            .into_any_element()
    }

    /// Nút đảo vùng chọn (thẳng cột với ô tick của các dòng) + tiêu đề cột bấm để sắp xếp.
    fn list_header(&self, pal: Palette, kind: PaneKind, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let hover = pal.accent;
        let invert_tip = t(lang, Key::InvertSelection);

        h_flex()
            .h(px(30.))
            .w_full()
            .flex_none()
            .pl_3()
            .pr_4()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(pal.border)
            .text_xs()
            .child(
                div()
                    .id("invert-selection")
                    .size(px(16.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .text_color(pal.fg)
                    .hover(move |style| style.bg(hover))
                    .child(icons::invert().small())
                    .tooltip(move |window, cx| Tooltip::new(invert_tip).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.invert_selection(kind, cx);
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

    /// Thân danh sách: danh sách ảo (hoặc màn hình rỗng), thanh cuộn và menu chuột phải.
    fn list_body(
        &self,
        pal: Palette,
        kind: PaneKind,
        rows: &Rc<Vec<Row>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = self.pane_list(kind);
        let (body_id, rows_id) = match kind {
            PaneKind::Drive => ("drive-list-body", "drive-rows"),
            PaneKind::Local => ("local-list-body", "local-rows"),
        };

        let content = if rows.is_empty() {
            self.empty_list(pal, kind, cx)
        } else {
            // Các dòng đang chọn (đang hiển thị): kéo một dòng thuộc nhóm này thì mang theo cả nhóm.
            let drag_ids: Arc<[u32]> = rows
                .iter()
                .filter(|r| list.selected.contains(&r.id))
                .map(|r| r.id)
                .collect();
            let shared = rows.clone();
            uniform_list(
                rows_id,
                rows.len(),
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    range
                        .filter_map(|ix| shared.get(ix))
                        .map(|row| this.list_row(pal, kind, row, &drag_ids, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&list.scroll)
            .size_full()
            .into_any_element()
        };

        let mut body = div()
            .id(body_id)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| {
                    this.list_right_mouse_down(kind, cx);
                }),
            )
            .child(content);
        if !rows.is_empty() {
            body = body.vertical_scrollbar(&list.scroll);
        }

        let view = cx.entity();
        body.context_menu(move |menu, _, cx| view.read(cx).list_menu(menu, kind, cx))
            .into_any_element()
    }

    /// Danh sách không có dòng nào: nói rõ vì sao và làm gì tiếp.
    fn empty_list(&self, pal: Palette, kind: PaneKind, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let large = |icon: Icon| icon.with_size(px(28.));

        if kind == PaneKind::Drive && self.link_mode && self.link.is_none() {
            if self.link_loading {
                return empty_view(
                    pal,
                    Spinner::new().large(),
                    t(lang, Key::LinkOpening),
                    None,
                    None,
                )
                .into_any_element();
            }
            let paste = Button::new("link-paste")
                .small()
                .icon(icons::paste())
                .label(t(lang, Key::PasteLink))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.paste_link(window, cx);
                }));
            return empty_view(
                pal,
                large(icons::link_mode()),
                t(lang, Key::LinkEmptyHint),
                None,
                Some(paste),
            )
            .into_any_element();
        }

        let state = match kind {
            PaneKind::Drive => self.current_listing().and_then(|l| self.data.listing(l)),
            PaneKind::Local => self
                .data
                .local_folder_id(self.local_volume, self.local_path.last().copied())
                .and_then(|folder| self.data.local_listing(folder)),
        };
        if let Some(state) = state {
            if state.loading && !state.loaded {
                return empty_view(
                    pal,
                    Spinner::new().large(),
                    t(lang, Key::ListLoading),
                    None,
                    None,
                )
                .into_any_element();
            }
            if let Some(error) = state.error.clone() {
                let retry = Button::new("list-retry")
                    .small()
                    .label(t(lang, Key::ListRetry))
                    .on_click(cx.listener(move |this, _, window, cx| match kind {
                        PaneKind::Drive => this.refresh_listing(window, cx),
                        PaneKind::Local => this.refresh_local(window, cx),
                    }));
                return empty_view(
                    pal,
                    large(icons::no_results()),
                    t(lang, Key::ListFailed),
                    None,
                    Some(retry),
                )
                .child(
                    div()
                        .max_w(px(420.))
                        .text_xs()
                        .text_center()
                        .text_color(pal.muted_fg)
                        .child(error),
                )
                .into_any_element();
            }
        }

        let filtered = !self.search_query(kind, cx).is_empty()
            || (kind == PaneKind::Drive && self.owned_filter_active());
        if filtered {
            let clear = Button::new("clear-filters")
                .small()
                .label(t(lang, Key::ClearFilters))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.clear_filters(kind, window, cx);
                }));
            return empty_view(
                pal,
                large(icons::no_results()),
                t(lang, Key::NoResults),
                Some(t(lang, Key::NoResultsHint)),
                Some(clear),
            )
            .into_any_element();
        }

        // Nội dung link hiện như một thư mục của "Drive của tôi".
        let area = if self.link_mode {
            DriveArea::MyDrive
        } else {
            self.area
        };
        let (icon, title, hint) = if kind == PaneKind::Local {
            (icons::my_drive(), Key::EmptyFolder, None)
        } else {
            match area {
                DriveArea::Trash => (
                    icons::trash(),
                    Key::EmptyTrashTitle,
                    Some(Key::EmptyTrashHint),
                ),
                DriveArea::Starred => (icons::starred(), Key::EmptyStarred, None),
                DriveArea::Storage => (icons::storage(), Key::EmptyStorage, None),
                DriveArea::SharedWithMe if self.shared_path.is_empty() => {
                    (icons::shared(), Key::EmptyShared, None)
                }
                _ => (
                    icons::my_drive(),
                    Key::EmptyFolder,
                    self.drive_can_upload().then_some(Key::EmptyFolderHint),
                ),
            }
        };
        empty_view(
            pal,
            large(icon),
            t(lang, title),
            hint.map(|key| t(lang, key)),
            None,
        )
        .into_any_element()
    }

    /// Menu chuột phải. Được dựng sau cú nhấp nên đọc đúng vùng chọn mới nhất; mỗi lệnh phát đúng
    /// hành động của phím tắt tương ứng (xem `app/commands.rs`).
    fn list_menu(&self, menu: PopupMenu, kind: PaneKind, cx: &App) -> PopupMenu {
        let lang = self.lang;
        let mut menu = menu.action_context(self.focus_handle.clone());
        // Đang chờ / đang mở link: chưa có gì để thao tác.
        if kind == PaneKind::Drive && self.link_mode && self.link.is_none() {
            return menu;
        }

        let rows = self.selected_rows(kind, cx);
        let none = rows.is_empty();
        let can_modify = !none && rows.iter().all(|r| r.can_modify);
        let rename_one = can_modify && rows.len() == 1;
        let add = |menu: PopupMenu, key: Key, icon: Icon, action: Box<dyn Action>, enabled: bool| {
            menu.menu_with_icon_and_disabled(t(lang, key), icon, action, !enabled)
        };

        if matches!(rows.as_slice(), [row] if row.is_folder())
            && !(kind == PaneKind::Drive && self.in_trash())
        {
            menu = add(menu, Key::Open, icons::open(), Box::new(keys::OpenSelected), true);
        }
        match kind {
            PaneKind::Drive if self.in_trash() => {
                if !none {
                    let restore = Box::new(keys::RestoreSelected);
                    menu = add(menu, Key::Restore, icons::restore(), restore, true);
                    let delete = Box::new(keys::DeleteForever);
                    menu = add(menu, Key::DeleteForever, icons::delete_forever(), delete, true);
                }
                let empty = Box::new(keys::EmptyTrash);
                let has_trash = self.data.has_trash();
                menu = add(menu.separator(), Key::EmptyTrash, icons::trash(), empty, has_trash);
            }
            PaneKind::Drive if none => {
                let can_add = self.drive_can_add();
                let can_upload = self.drive_can_upload();
                let new = Box::new(keys::NewFolder);
                menu = add(menu, Key::NewFolder, icons::new_folder(), new, can_add);
                let files = Box::new(keys::UploadFiles);
                menu = add(menu, Key::Upload, icons::upload(), files, can_upload);
                let folders = Box::new(keys::UploadFolders);
                let icon = icons::upload_folder();
                menu = add(menu, Key::UploadFolder, icon, folders, can_upload);
            }
            PaneKind::Drive => {
                let download = Box::new(keys::DownloadSelected);
                menu = add(menu, Key::Download, icons::download(), download, true);
                let share = Box::new(keys::ShareSelected);
                menu = add(menu, Key::Share, icons::share_link(), share, can_modify);
                let rename = Box::new(keys::RenameSelected);
                menu = add(menu, Key::Rename, icons::rename(), rename, rename_one);
                let trash = Box::new(keys::DeleteSelected);
                menu = add(menu, Key::MoveToTrash, icons::trash(), trash, can_modify);
            }
            PaneKind::Local if none => {
                let new = Box::new(keys::NewFolder);
                let can_add = self.local_can_add();
                menu = add(menu, Key::NewFolder, icons::new_folder(), new, can_add);
            }
            PaneKind::Local => {
                let upload = Box::new(keys::UploadToDrive);
                let can_upload = self.drive_can_upload();
                menu = add(menu, Key::UploadToDrive, icons::upload(), upload, can_upload);
                let rename = Box::new(keys::RenameSelected);
                menu = add(menu, Key::Rename, icons::rename(), rename, rename_one);
            }
        }

        if !self.rows(kind, cx).is_empty() {
            menu = menu
                .separator()
                .menu_with_icon(
                    t(lang, Key::SelectAll),
                    icons::select_all(),
                    Box::new(keys::SelectAll),
                )
                .menu_with_icon(
                    t(lang, Key::InvertSelection),
                    icons::invert(),
                    Box::new(keys::InvertSelection),
                )
                .menu_with_icon(
                    t(lang, Key::ImportList),
                    icons::import_list(),
                    Box::new(keys::ImportList),
                );
        }
        menu
    }

    fn list_row(
        &self,
        pal: Palette,
        kind: PaneKind,
        row: &Row,
        drag_ids: &Arc<[u32]>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let id = row.id;
        // Khóa phần tử theo id của mục (không theo vị trí) để trạng thái không nhảy sang dòng khác.
        let key = id as usize;
        let selected = self.pane_list(kind).selected.contains(&id);

        // Ô tên: badge loại tệp + tên + (chấm cam nếu của người khác) + (mắt / khóa nếu chỉ xem).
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
                    .id(("owner-dot", key))
                    .size(px(8.))
                    .flex_none()
                    .rounded_full()
                    .bg(pal.orange)
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
            );
        }
        if !row.can_modify {
            let (icon, tip) = match kind {
                PaneKind::Drive => (Icon::new(IconName::Eye), t(lang, Key::ViewOnly)),
                PaneKind::Local => (icons::lock(), t(lang, Key::ReadOnly)),
            };
            name_cell = name_cell.child(
                div()
                    .id(("view-only", key))
                    .flex_none()
                    .text_color(pal.muted_fg)
                    .child(icon.xsmall())
                    .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx)),
            );
        }

        let size_text = match row.size {
            Some(bytes) => format_size(bytes, lang),
            None => "—".to_string(),
        };

        // Bấm ô tick: thêm / bớt đúng dòng này, không lan lên xử lý chọn của cả dòng.
        let checkbox = div()
            .id(("row-check", key))
            .cursor_pointer()
            .child(check_box(pal, selected))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    // Chặn lan truyền thì tiêu điểm không tự về danh sách: trả về tay, nếu không phím
                    // tắt (F2, Delete...) vẫn đi vào ô tìm kiếm / ô dán link đang gõ dở.
                    this.focus_handle.focus(window, cx);
                    this.toggle_row(kind, id, cx);
                    cx.stop_propagation();
                }),
            );

        let mut line = h_flex()
            .id(("row", key))
            .h(px(38.))
            .w_full()
            .flex_none()
            .pl_3()
            .pr_4()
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
            // Thư mục Drive không nhận được thì không sáng lên (thả vào vẫn báo lý do).
            let accepts = kind == PaneKind::Local || self.drive_upload_block(Some(id)).is_none();
            line = line
                .on_drop(cx.listener(move |this, payload: &DragPayload, window, cx| {
                    this.drop_internal(payload, kind, Some(id), window, cx);
                }))
                .drag_over::<DragPayload>(move |style, payload, _, _| {
                    if accepts && payload.source != kind {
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
                    .drag_over::<ExternalPaths>(move |style, _, _, _| {
                        if accepts { style.bg(highlight) } else { style }
                    });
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
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, _, cx| {
                this.row_right_mouse_down(kind, id, cx);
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
