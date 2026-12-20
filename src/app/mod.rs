//! View gốc của ứng dụng: giữ toàn bộ state giao diện và ghép các vùng UI lại với nhau.
//!
//! * `mod.rs`      - struct state, khởi tạo, dữ liệu hiển thị (`rows`), render gốc.
//! * `nav.rs`      - đi vào / ra thư mục, đổi khu vực, đổi ổ đĩa.
//! * `select.rs`   - chọn dòng (nhấp, Ctrl/Cmd, Shift, đảo), sắp xếp, lọc.
//! * `actions.rs`  - thao tác file trên dữ liệu giả lập (tạo, đổi tên, xóa, tải...).
//! * `accounts.rs` - đa tài khoản: chuyển, thêm, gỡ.
//! * `link.rs`     - Chế độ Link: dán link chia sẻ để xem / tải nội dung (khóa mọi thao tác sửa).
//! * `queue.rs`    - hàng đợi truyền tải: điều khiển chung, từng tác vụ, mô phỏng tiến trình.
//! * `smart.rs`    - Smart Upload: bật / dừng theo dõi thư mục.
//! * `settings.rs` - Cài đặt hiệu năng, thư mục tải về mặc định, kiểm tra quyền ghi.
//! * `update.rs`   - cập nhật phiên bản: banner, màn hình khóa khi bắt buộc cập nhật.
//! * `dnd.rs`      - kéo-thả: thả tệp từ hệ điều hành vào Drive, kéo các mục giữa hai khung.
//!
//! Từng vùng màn hình nằm trong `ui/*.rs` dưới dạng `impl PeaDriveApp { fn render_xxx(...) }`.

mod accounts;
mod actions;
mod dnd;
mod link;
mod nav;
mod queue;
mod select;
mod settings;
mod smart;
mod update;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::data::{
    LinkSession, MockData, SimRng, START_DRIVE_PATH, START_LOCAL_PATH, START_LOCAL_VOLUME,
};
use crate::i18n::{Key, Lang, t};
use crate::keys::{APP_KEY_CONTEXT, OpenSettings};
use crate::rows::{Row, sort_rows};
use crate::state::{
    AppSettings, Connection, DriveArea, LayoutMode, ListState, PaneKind, UpdateState,
};
use crate::ui::palette::Palette;

pub struct PeaDriveApp {
    // ── Hiển thị ──
    pub(crate) lang: Lang,
    pub(crate) dark: bool,
    pub(crate) layout: LayoutMode,
    // ── Khung Drive ──
    pub(crate) area: DriveArea,
    /// Chuỗi id thư mục đang mở trong "Drive của tôi" (rỗng = gốc).
    pub(crate) my_path: Vec<u32>,
    /// Như trên, cho "Được chia sẻ với tôi".
    pub(crate) shared_path: Vec<u32>,
    pub(crate) owned_only: bool,
    pub(crate) drive_list: ListState,
    /// Menu chuyển / thêm / gỡ tài khoản đang mở?
    pub(crate) account_menu_open: bool,
    /// Menu các thư mục Smart Upload đang theo dõi đang mở?
    pub(crate) smart_menu_open: bool,
    // ── Chế độ Link ──
    /// Đang ở Chế độ Link (hiện ô dán link, khóa thao tác sửa / tải lên).
    pub(crate) link_mode: bool,
    /// Nội dung của link đã mở (None = chưa mở link nào). Luôn là None khi `link_mode == false`.
    pub(crate) link: Option<LinkSession>,
    pub(crate) link_input: Entity<InputState>,
    /// Giữ đăng ký sự kiện (Enter trong ô dán link); thả ra là mất đăng ký.
    _link_sub: Subscription,
    // ── Khung Máy tính ──
    pub(crate) local_volume: usize,
    pub(crate) local_path: Vec<u32>,
    pub(crate) local_show_drives: bool,
    pub(crate) local_list: ListState,
    // ── Hàng đợi / kết nối ──
    pub(crate) queue_open: bool,
    pub(crate) connection: Connection,
    /// Thông số hiệu năng (Modal Cài đặt - Phần 7). Hàng đợi đã dùng `parallel_files`.
    pub(crate) settings: AppSettings,
    /// Bộ sinh số cho phần mô phỏng tiến trình.
    pub(crate) sim_rng: SimRng,
    // ── Phím tắt / cập nhật phiên bản ──
    /// View gốc giữ tiêu điểm để nhận phím tắt toàn cục (`OpenSettings`).
    pub(crate) focus_handle: FocusHandle,
    pub(crate) update: UpdateState,
    /// Banner "có bản mới" đã bị ẩn ("Để sau")?
    pub(crate) update_dismissed: bool,
    /// Tiến độ "tải" bản cập nhật (None = chưa bắt đầu).
    pub(crate) update_progress: Option<f32>,
    /// Tải xong, đang chờ khởi động lại.
    pub(crate) update_ready: bool,
    // ── Dữ liệu (giả lập) ──
    pub(crate) data: MockData,
    // ── Ô tìm kiếm ──
    pub(crate) drive_search: Entity<InputState>,
    pub(crate) local_search: Entity<InputState>,
}

impl PeaDriveApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lang = Lang::default();
        let drive_search = Self::make_search_input(window, cx, lang, String::new());
        let local_search = Self::make_search_input(window, cx, lang, String::new());
        let (link_input, link_sub) = Self::make_link_input(window, cx, lang, String::new());
        Self::start_transfer_simulation(cx);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        Self {
            lang,
            dark: true,
            layout: LayoutMode::default(),
            area: DriveArea::default(),
            my_path: START_DRIVE_PATH.to_vec(),
            shared_path: Vec::new(),
            owned_only: false,
            drive_list: ListState::default(),
            account_menu_open: false,
            smart_menu_open: false,
            link_mode: false,
            link: None,
            link_input,
            _link_sub: link_sub,
            local_volume: START_LOCAL_VOLUME,
            local_path: START_LOCAL_PATH.to_vec(),
            local_show_drives: false,
            local_list: ListState::default(),
            queue_open: false,
            connection: Connection::Ready,
            settings: AppSettings::default(),
            sim_rng: SimRng::new(0x9E37_79B9_7F4A_7C15),
            focus_handle,
            update: UpdateState::UpToDate,
            update_dismissed: false,
            update_progress: None,
            update_ready: false,
            data: MockData::new(),
            drive_search,
            local_search,
        }
    }

    // ── Ô nhập ────────────────────────────────────────────────────────────

    /// Placeholder được đặt lúc tạo, nên đổi ngôn ngữ / chuyển thư mục thì tạo lại ô nhập.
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

    /// Ô dán link (Chế độ Link). Enter = mở link. Trả về cả đăng ký sự kiện để chủ sở hữu giữ lại.
    fn make_link_input(
        window: &mut Window,
        cx: &mut Context<Self>,
        lang: Lang,
        value: String,
    ) -> (Entity<InputState>, Subscription) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, Key::LinkPlaceholder))
                .default_value(value)
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _input, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.open_link(window, cx);
                }
            },
        );
        (input, subscription)
    }

    /// Đổi ngôn ngữ: tạo lại các ô nhập (giữ nguyên chữ đã gõ).
    pub(crate) fn rebuild_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let drive_text = self.drive_search.read(cx).value().to_string();
        let local_text = self.local_search.read(cx).value().to_string();
        let link_text = self.link_input.read(cx).value().to_string();
        self.drive_search = Self::make_search_input(window, cx, self.lang, drive_text);
        self.local_search = Self::make_search_input(window, cx, self.lang, local_text);
        let (input, subscription) = Self::make_link_input(window, cx, self.lang, link_text);
        self.link_input = input;
        self._link_sub = subscription;
    }

    /// Xóa nội dung ô dán link.
    pub(crate) fn reset_link_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (input, subscription) = Self::make_link_input(window, cx, self.lang, String::new());
        self.link_input = input;
        self._link_sub = subscription;
    }

    /// Xóa nội dung ô tìm kiếm của một khung (khi đổi thư mục).
    pub(crate) fn reset_search(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.search_query(kind, cx).is_empty() {
            return;
        }
        let input = Self::make_search_input(window, cx, self.lang, String::new());
        match kind {
            PaneKind::Drive => self.drive_search = input,
            PaneKind::Local => self.local_search = input,
        }
    }

    // ── Truy cập theo khung ───────────────────────────────────────────────

    pub(crate) fn pane_list(&self, kind: PaneKind) -> &ListState {
        match kind {
            PaneKind::Drive => &self.drive_list,
            PaneKind::Local => &self.local_list,
        }
    }

    pub(crate) fn pane_list_mut(&mut self, kind: PaneKind) -> &mut ListState {
        match kind {
            PaneKind::Drive => &mut self.drive_list,
            PaneKind::Local => &mut self.local_list,
        }
    }

    pub(crate) fn pane_search(&self, kind: PaneKind) -> &Entity<InputState> {
        match kind {
            PaneKind::Drive => &self.drive_search,
            PaneKind::Local => &self.local_search,
        }
    }

    /// Chữ trong ô tìm kiếm (đã chuyển chữ thường).
    pub(crate) fn search_query(&self, kind: PaneKind, cx: &App) -> String {
        self.pane_search(kind).read(cx).value().to_lowercase()
    }

    /// Chuỗi id thư mục đang mở của khung Drive (khu vực phẳng => rỗng).
    pub(crate) fn current_drive_path(&self) -> &[u32] {
        if let Some(link) = &self.link {
            return link.path.as_slice();
        }
        match self.area {
            DriveArea::MyDrive => self.my_path.as_slice(),
            DriveArea::SharedWithMe => self.shared_path.as_slice(),
            _ => &[],
        }
    }

    // ── Dữ liệu hiển thị ──────────────────────────────────────────────────

    /// Các dòng đang hiển thị của một khung: đã lọc (tìm kiếm / "của tôi") và đã sắp xếp.
    pub(crate) fn rows(&self, kind: PaneKind, cx: &App) -> Vec<Row> {
        let query = self.search_query(kind, cx);
        let mut rows: Vec<Row> = match kind {
            PaneKind::Drive => {
                if let Some(link) = &self.link {
                    let parent = link.path.last().copied();
                    link.children(parent)
                        .into_iter()
                        .map(Row::from_link)
                        .collect()
                } else if self.link_mode {
                    // Đang chờ người dùng dán link.
                    Vec::new()
                } else {
                    let folder = self.current_drive_path().last().copied();
                    self.data
                        .items_for_area(self.area, folder)
                        .into_iter()
                        .map(Row::from_drive)
                        .collect()
                }
            }
            PaneKind::Local => {
                if self.local_show_drives {
                    Vec::new()
                } else {
                    let parent = self.local_path.last().copied();
                    self.data
                        .local_children(self.local_volume, parent)
                        .into_iter()
                        .map(Row::from_local)
                        .collect()
                }
            }
        };
        if !query.is_empty() {
            rows.retain(|r| r.name.to_lowercase().contains(&query));
        }
        if kind == PaneKind::Drive && self.owned_only {
            rows.retain(|r| r.other_owner.is_none());
        }
        sort_rows(&mut rows, self.pane_list(kind).sort);
        rows
    }

    /// Chỉ các dòng đang hiển thị VÀ đang được chọn (mục bị lọc ẩn không bao giờ bị tác động).
    pub(crate) fn selected_rows(&self, kind: PaneKind, cx: &App) -> Vec<Row> {
        let list = self.pane_list(kind);
        self.rows(kind, cx)
            .into_iter()
            .filter(|r| list.selected.contains(&r.id))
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
            // Chế độ 1 cột: thanh thư mục tải về mặc định ở đáy vùng làm việc.
            main = main.child(self.render_download_bar(pal, cx));
        }
        if self.queue_open {
            main = main.child(self.render_queue_panel(pal, cx));
        }

        let mut root = v_flex()
            .size_full()
            // Phím tắt: view gốc giữ tiêu điểm + ngữ cảnh phím để nhận `OpenSettings` (Ctrl+,).
            .key_context(APP_KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.action_open_settings(window, cx);
            }))
            .bg(pal.bg)
            .text_color(pal.fg)
            .child(self.render_header(pal, cx))
            .children(self.render_update_banner(pal, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_nav(pal, cx))
                    .child(main),
            )
            .child(self.render_status_bar(pal, cx));

        // Lớp phủ: menu tài khoản (vẽ sau cùng nên nằm trên mọi thứ khác trừ hộp thoại).
        if self.account_menu_open {
            root = root.child(self.render_account_menu(pal, cx));
        }
        if self.smart_menu_open {
            root = root.child(self.render_smart_menu(pal, cx));
        }
        // Bắt buộc cập nhật: lớp khóa phủ kín mọi thứ (vẽ cuối cùng nên nằm trên cùng).
        if self.is_update_locked() {
            root = root.child(self.render_update_lock(pal, cx));
        }
        root
    }
}
