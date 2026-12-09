//! View gốc của ứng dụng: giữ toàn bộ state giao diện và ghép các vùng UI lại với nhau.
//!
//! Từng vùng (header, nav, pane Drive, pane Máy tính, hàng đợi, status bar...) nằm trong
//! `ui/*.rs` dưới dạng `impl PeaDriveApp { fn render_xxx(...) }`.

use std::collections::HashSet;

use gpui_kit::component::input::InputState;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::data::{DriveItem, MockData};
use crate::i18n::{Key, Lang, t};
use crate::state::{Connection, DriveArea, LayoutMode};
use crate::ui::palette::Palette;

pub struct PeaDriveApp {
    // ── Cài đặt hiển thị ──
    pub(crate) lang: Lang,
    pub(crate) dark: bool,
    pub(crate) layout: LayoutMode,
    // ── Điều hướng ──
    pub(crate) area: DriveArea,
    pub(crate) active_account: usize,
    // ── Hàng đợi / kết nối ──
    pub(crate) queue_open: bool,
    pub(crate) connection: Connection,
    // ── Dữ liệu (giả lập) ──
    pub(crate) data: MockData,
    // ── Vùng chọn ──
    pub(crate) drive_selected: HashSet<u32>,
    pub(crate) local_selected: HashSet<u32>,
    pub(crate) local_show_drives: bool,
    // ── Ô nhập ──
    pub(crate) drive_search: Entity<InputState>,
}

impl PeaDriveApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lang = Lang::default();
        let drive_search = Self::make_search_input(window, cx, lang, String::new());
        Self {
            lang,
            dark: true,
            layout: LayoutMode::default(),
            area: DriveArea::default(),
            active_account: 0,
            queue_open: false,
            connection: Connection::Ready,
            data: MockData::new(),
            drive_selected: HashSet::new(),
            local_selected: HashSet::new(),
            local_show_drives: false,
            drive_search,
        }
    }

    // ── Ô nhập ────────────────────────────────────────────────────────────

    /// Placeholder được đặt lúc tạo, nên đổi ngôn ngữ thì tạo lại ô nhập (giữ nguyên chữ đã gõ).
    fn make_search_input(
        window: &mut Window,
        cx: &mut Context<Self>,
        lang: Lang,
        value: String,
    ) -> Entity<InputState> {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, Key::SearchPlaceholder))
                .default_value(value)
        });
        // Gõ chữ -> vẽ lại để lọc danh sách ngay.
        cx.observe(&input, |_this, _input, cx| cx.notify()).detach();
        input
    }

    pub(crate) fn rebuild_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.drive_search.read(cx).value().to_string();
        self.drive_search = Self::make_search_input(window, cx, self.lang, current);
    }

    // ── Điều hướng & vùng chọn ────────────────────────────────────────────

    pub(crate) fn set_area(&mut self, area: DriveArea) {
        if self.area != area {
            self.area = area;
            self.drive_selected.clear();
        }
    }

    pub(crate) fn toggle_drive_selection(&mut self, id: u32) {
        if !self.drive_selected.remove(&id) {
            self.drive_selected.insert(id);
        }
    }

    /// Tick tất cả; nếu đã tick hết thì bỏ chọn hết.
    pub(crate) fn toggle_select_all(&mut self, visible_ids: &[u32]) {
        let all = !visible_ids.is_empty()
            && visible_ids.iter().all(|id| self.drive_selected.contains(id));
        if all {
            for id in visible_ids {
                self.drive_selected.remove(id);
            }
        } else {
            for id in visible_ids {
                self.drive_selected.insert(*id);
            }
        }
    }

    pub(crate) fn toggle_local_selection(&mut self, id: u32) {
        if !self.local_selected.remove(&id) {
            self.local_selected.insert(id);
        }
    }

    pub(crate) fn toggle_local_select_all(&mut self, visible_ids: &[u32]) {
        let all = !visible_ids.is_empty()
            && visible_ids.iter().all(|id| self.local_selected.contains(id));
        if all {
            for id in visible_ids {
                self.local_selected.remove(id);
            }
        } else {
            for id in visible_ids {
                self.local_selected.insert(*id);
            }
        }
    }

    pub(crate) fn open_volume(&mut self, mount: String) {
        self.local_show_drives = false;
        self.local_selected.clear();
        self.data.local_path = vec![mount];
    }

    // ── Dữ liệu hiển thị ──────────────────────────────────────────────────

    /// Danh sách mục Drive sau khi lọc theo khu vực + ô tìm kiếm.
    pub(crate) fn visible_drive_items(&self, cx: &App) -> Vec<DriveItem> {
        let query = self.drive_search.read(cx).value().to_lowercase();
        self.data
            .items_for_area(self.area)
            .into_iter()
            .filter(|item| query.is_empty() || item.name.to_lowercase().contains(&query))
            .cloned()
            .collect()
    }
}

impl Render for PeaDriveApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette::from_app(cx, self.dark);
        let dual = self.layout.is_dual();

        // Vùng làm việc chính: 1 pane (Drive) hoặc 2 pane (Drive | Máy tính).
        let mut panes = h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .child(self.render_drive_pane(pal, cx));
        if dual {
            panes = panes
                .child(div().w(px(1.)).h_full().flex_none().bg(pal.border))
                .child(self.render_local_pane(pal, cx));
        }

        let mut main = v_flex().flex_1().min_w_0().h_full().child(panes);
        if !dual {
            // Chế độ 1 cột: thanh chọn thư mục tải về mặc định ở đáy vùng làm việc.
            main = main.child(self.render_download_bar(pal));
        }
        if self.queue_open {
            main = main.child(self.render_queue_panel(pal, cx));
        }

        v_flex()
            .size_full()
            .bg(pal.bg)
            .text_color(pal.fg)
            .child(self.render_header(pal, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_nav(pal, cx))
                    .child(main),
            )
            .child(self.render_status_bar(pal, cx))
    }
}
