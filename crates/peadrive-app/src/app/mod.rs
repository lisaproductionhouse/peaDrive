//! View gốc của ứng dụng: giữ toàn bộ state giao diện và ghép các vùng UI lại với nhau.
//!
//! * `mod.rs`      - struct state, khởi tạo, dữ liệu hiển thị (`rows`), render gốc.
//! * `commands.rs` - phím tắt và lệnh menu chuột phải (gọi lại đúng các `action_*`).
//! * `nav.rs`      - đi vào / ra thư mục, đổi khu vực, đổi ổ đĩa.
//! * `select.rs`   - chọn dòng (nhấp, Ctrl/Cmd, Shift, đảo, bàn phím), sắp xếp, lọc.
//! * `actions.rs`  - thao tác file trên dữ liệu giả lập (tạo, đổi tên, xóa, tải...).
//! * `accounts.rs` - đa tài khoản: chuyển, thêm, gỡ.
//! * `link.rs`     - Link Drive: dán link chia sẻ rồi thao tác như Drive (khóa khi link không cho quyền).
//! * `queue.rs`    - hàng đợi truyền tải: điều khiển chung, từng tác vụ, mô phỏng tiến trình, kết nối.
//! * `smart.rs`    - Smart Upload: bật / dừng theo dõi thư mục.
//! * `settings.rs` - Cài đặt hiệu năng, thư mục tải về mặc định, kiểm tra quyền ghi.
//! * `update.rs`   - cập nhật phiên bản: banner, màn hình khóa khi bắt buộc cập nhật.
//! * `dnd.rs`      - kéo-thả: thả tệp từ hệ điều hành vào Drive, kéo các mục giữa hai khung.
//!
//! Từng vùng màn hình nằm trong `ui/*.rs` dưới dạng `impl PeaDriveApp { fn render_xxx(...) }`.

mod accounts;
mod actions;
mod commands;
mod dnd;
mod link;
mod nav;
mod queue;
mod resume;
mod select;
mod session;
mod settings;
mod upload;
mod smart;
mod update;

pub(crate) use actions::picked_paths;
pub(crate) use session::Session;

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::data::{LinkSession, Store};
use peadrive_core::backend::Backend;

use crate::i18n::{Key, Lang, t, tf};
use crate::keys::APP_KEY_CONTEXT;
use crate::prefs::UiPrefs;
use crate::rows::{Row, sort_rows};
use crate::state::{
    AppSettings, Connection, DriveArea, LayoutMode, ListState, PaneKind, RowsKey, UpdateState,
};
use crate::ui::palette::Palette;

pub struct PeaDriveApp {
    // ── Hiển thị ──
    pub(crate) lang: Lang,
    pub(crate) dark: bool,
    pub(crate) layout: LayoutMode,
    /// Khung nhận phím tắt (có ý nghĩa ở chế độ 2 cột).
    pub(crate) active_pane: PaneKind,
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
    // ── Link Drive ──
    /// Khung Drive đang hiển thị Link Drive (thay vì "Drive của tôi").
    pub(crate) link_mode: bool,
    /// Link đã mở gần nhất; được giữ khi chuyển về "Drive của tôi" (xem `active_link`).
    pub(crate) link: Option<LinkSession>,
    /// Bộ lọc "Chỉ mục tôi sở hữu" của riêng Link Drive (nội dung link đa phần của người khác nên không
    /// dùng chung với Drive của tôi).
    pub(crate) link_owned_only: bool,
    pub(crate) link_input: Entity<InputState>,
    /// Giữ đăng ký sự kiện (Enter trong ô dán link); thả ra là mất đăng ký.
    _link_sub: Subscription,
    /// Tăng mỗi khi nội dung link đổi; kết quả đến muộn của một lượt mở cũ bị bỏ qua.
    pub(crate) link_serial: u64,
    pub(crate) link_loading: bool,
    /// Id Drive của tệp cần chọn khi danh sách chứa nó nạp xong (mở link trỏ vào Drive của mình).
    pub(crate) reveal: Option<String>,
    /// Vừa có tệp tải lên xong: cần nạp lại thư mục đang xem.
    pub(crate) drive_stale: bool,
    /// Đã hỏi về tác vụ dở của lần mở trước.
    pub(crate) restore_checked: bool,
    pub(crate) drive_refreshed: Option<std::time::Instant>,
    /// Lỗi của ô dán link (hiện ngay dưới ô), xóa khi người dùng sửa ô.
    pub(crate) link_error: Option<SharedString>,
    // ── Khung Máy tính ──
    pub(crate) local_volume: usize,
    pub(crate) local_path: Vec<u32>,
    pub(crate) local_show_drives: bool,
    pub(crate) local_list: ListState,
    /// Một dòng vừa nhận chuột phải (bấm chuột phải vào chỗ trống thì bỏ chọn).
    pub(crate) row_right_clicked: bool,
    // ── Hàng đợi / kết nối ──
    pub(crate) queue_open: bool,
    pub(crate) queue_scroll: UniformListScrollHandle,
    pub(crate) connection: Connection,
    pub(crate) reconnecting: bool,
    /// Thông số hiệu năng (Modal Cài đặt - Phần 7). Hàng đợi đã dùng `parallel_files`.
    pub(crate) settings: AppSettings,
    /// Bộ sinh số cho phần mô phỏng tiến trình.
    /// Số lượt quét tệp thả vào đang chạy nền.
    pub(crate) scanning: usize,
    // ── Phím tắt / cập nhật phiên bản ──
    /// View gốc giữ tiêu điểm để nhận phím tắt.
    pub(crate) focus_handle: FocusHandle,
    pub(crate) update: UpdateState,
    /// Banner "có bản mới" đã bị ẩn ("Để sau")?
    pub(crate) update_dismissed: bool,
    /// Tiến độ "tải" bản cập nhật (None = chưa bắt đầu).
    /// Tải xong, đang chờ khởi động lại.
    // ── Dữ liệu (giả lập) ──
    pub(crate) data: Store,
    /// `None` = lõi không khởi động được (lỗi hiện ở màn đăng nhập).
    pub(crate) backend: Option<Arc<Backend>>,
    pub(crate) session: Session,
    /// Tăng mỗi khi đổi tài khoản / đăng xuất: kết quả nạp của phiên cũ bị bỏ.
    pub(crate) epoch: u64,
    /// Lượt đăng nhập đang chờ trình duyệt (tăng mỗi lượt để bỏ lượt đã huỷ).
    pub(crate) login_serial: u64,
    pub(crate) login_waiting: bool,
    pub(crate) login_error: Option<SharedString>,
    /// Đang đăng nhập thêm tài khoản (lớp phủ trên giao diện chính).
    pub(crate) adding_account: bool,
    /// Trang tải bản mới (lõi trả về).
    pub(crate) update_url: String,
    /// Thư mục tải về người dùng tự chọn (lưu trong `ui.json`).
    pub(crate) custom_download_dir: Option<String>,
    // ── Ô tìm kiếm ──
    pub(crate) drive_search: Entity<InputState>,
    pub(crate) local_search: Entity<InputState>,
}

impl PeaDriveApp {
    pub fn new(
        prefs: UiPrefs,
        backend: Result<Arc<Backend>, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let lang = prefs.language;
        let (backend, login_error) = match backend {
            Ok(backend) => (Some(backend), None),
            Err(error) => (None, Some(tf(lang, Key::ErrBackend, &error).into())),
        };

        let drive_search =
            Self::make_search_input(window, cx, lang, String::new(), PaneKind::Drive);
        let local_search =
            Self::make_search_input(window, cx, lang, String::new(), PaneKind::Local);
        let (link_input, link_sub) = Self::make_link_input(window, cx, lang, String::new());

        let mut data = Store::default();
        if let Some(dir) = prefs.download_dir.clone() {
            data.download_dir = dir;
        }
        // Thư mục riêng của app: nơi lưu dự phòng khi thư mục đích không ghi được.
        data.fallback_dir = peadrive_core::paths::data_dir()
            .map(|dir| dir.join("Downloads").display().to_string())
            .unwrap_or_default();

        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        // Hoãn một nhịp: lõi trả kết quả về view đã được tạo xong.
        cx.defer_in(window, |this, window, cx| this.start_session(window, cx));

        Self {
            lang,
            dark: prefs.dark,
            layout: if prefs.dual_column {
                LayoutMode::DualColumn
            } else {
                LayoutMode::SingleColumn
            },
            active_pane: PaneKind::Drive,
            area: DriveArea::default(),
            my_path: Vec::new(),
            shared_path: Vec::new(),
            owned_only: false,
            drive_list: ListState::default(),
            account_menu_open: false,
            smart_menu_open: false,
            link_mode: false,
            link: None,
            link_owned_only: false,
            link_input,
            _link_sub: link_sub,
            link_serial: 0,
            link_loading: false,
            reveal: None,
            drive_stale: false,
            restore_checked: false,
            drive_refreshed: None,
            link_error: None,
            local_volume: 0,
            local_path: Vec::new(),
            local_show_drives: true,
            local_list: ListState::default(),
            row_right_clicked: false,
            queue_open: false,
            queue_scroll: UniformListScrollHandle::new(),
            connection: Connection::Ready,
            reconnecting: false,
            settings: AppSettings::default(),
            scanning: 0,
            focus_handle,
            update: UpdateState::UpToDate,
            update_dismissed: false,
            data,
            backend,
            session: Session::Starting,
            epoch: 0,
            login_serial: 0,
            login_waiting: false,
            login_error,
            adding_account: false,
            update_url: String::new(),
            custom_download_dir: prefs.download_dir,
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
        kind: PaneKind,
    ) -> Entity<InputState> {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, Key::SearchPlaceholder))
                .default_value(value)
        });
        // Gõ chữ -> vẽ lại để lọc danh sách ngay.
        cx.observe(&input, |_this, _input, cx| cx.notify()).detach();
        cx.subscribe_in(
            &input,
            window,
            move |this, input, event: &InputEvent, window, cx| match event {
                // Từ khóa đổi thì cuộn danh sách về đầu.
                InputEvent::Change => this
                    .pane_list(kind)
                    .scroll
                    .scroll_to_item(0, ScrollStrategy::Top),
                // Rời ô khi chưa gõ gì thì thu về icon kính lúp. Chuyển sang cửa sổ khác (ví dụ để chép
                // tên tệp) không tính là rời ô; bấm nút trên thanh công cụ cũng vậy, vì nút không lấy
                // tiêu điểm nên các nút không xê dịch giữa lúc bấm.
                InputEvent::Blur
                    if window.is_window_active() && input.read(cx).value().is_empty() =>
                {
                    this.pane_list_mut(kind).search_open = false;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        input
    }

    /// Ô dán link (Link Drive). Enter = mở link. Trả về cả đăng ký sự kiện để chủ sở hữu giữ lại.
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
            |this, _input, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.open_link(window, cx),
                InputEvent::Change if this.link_error.is_some() => {
                    this.link_error = None;
                    cx.notify();
                }
                _ => {}
            },
        );
        (input, subscription)
    }

    /// Đổi ngôn ngữ: tạo lại các ô nhập (giữ nguyên chữ đã gõ).
    pub(crate) fn rebuild_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let drive_text = self.drive_search.read(cx).value().to_string();
        let local_text = self.local_search.read(cx).value().to_string();
        let link_text = self.link_input.read(cx).value().to_string();
        // Ô cũ sắp bị thay: trả tiêu điểm trước (để phím tắt còn nhận), ô chưa gõ gì thì thu lại.
        for kind in [PaneKind::Drive, PaneKind::Local] {
            self.release_focus(&self.pane_search(kind).clone(), window, cx);
            if self.search_query(kind, cx).is_empty() {
                self.pane_list_mut(kind).search_open = false;
            }
        }
        self.drive_search =
            Self::make_search_input(window, cx, self.lang, drive_text, PaneKind::Drive);
        self.local_search =
            Self::make_search_input(window, cx, self.lang, local_text, PaneKind::Local);
        let (input, subscription) = Self::make_link_input(window, cx, self.lang, link_text);
        self.link_input = input;
        self._link_sub = subscription;
    }

    /// Xóa nội dung ô dán link.
    pub(crate) fn reset_link_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.release_focus(&self.link_input.clone(), window, cx);
        let (input, subscription) = Self::make_link_input(window, cx, self.lang, String::new());
        self.link_input = input;
        self._link_sub = subscription;
    }

    /// Ô tìm kiếm của khung đang hiện (thay cho icon kính lúp)?
    pub(crate) fn search_is_open(&self, kind: PaneKind, cx: &App) -> bool {
        self.pane_list(kind).search_open || !self.search_query(kind, cx).is_empty()
    }

    /// Bấm icon kính lúp hoặc Ctrl/Cmd+F: mở ô tìm kiếm và đặt con trỏ vào đó.
    pub(crate) fn open_search(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pane_list_mut(kind).search_open = true;
        let input = self.pane_search(kind).clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// Xóa nội dung ô tìm kiếm của một khung và thu nó lại (khi đổi thư mục, nhấn Esc).
    pub(crate) fn reset_search(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pane_list_mut(kind).search_open = false;
        self.release_focus(&self.pane_search(kind).clone(), window, cx);
        if self.search_query(kind, cx).is_empty() {
            return;
        }
        let input = Self::make_search_input(window, cx, self.lang, String::new(), kind);
        match kind {
            PaneKind::Drive => self.drive_search = input,
            PaneKind::Local => self.local_search = input,
        }
    }

    /// Ô nhập sắp bị thay hoặc ẩn mà đang giữ tiêu điểm thì trả tiêu điểm về view gốc, nếu không
    /// phím tắt sẽ không còn nhận.
    pub(crate) fn release_focus(
        &self,
        input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if input.focus_handle(cx).is_focused(window) {
            self.focus_handle.focus(window, cx);
        }
    }

    // ── Bố cục & khung đang dùng ──────────────────────────────────────────

    pub(crate) fn toggle_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.layout = self.layout.toggled();
        self.save_prefs();
        if self.layout.is_dual() {
            self.refresh_local(window, cx);
        }
        if !self.layout.is_dual() {
            self.release_focus(&self.local_search.clone(), window, cx);
            self.active_pane = PaneKind::Drive;
        }
        cx.notify();
    }

    pub(crate) fn set_active_pane(&mut self, kind: PaneKind, cx: &mut Context<Self>) {
        if self.active_pane != kind {
            self.active_pane = kind;
            cx.notify();
        }
    }

    pub(crate) fn save_prefs(&self) {
        UiPrefs {
            dark: self.dark,
            language: self.lang,
            dual_column: self.layout.is_dual(),
            download_dir: self.custom_download_dir.clone(),
        }
        .save();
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

    /// Thư mục Drive đang mở (`None` = gốc "Drive của tôi" / khu vực phẳng).
    pub(crate) fn drive_folder(&self) -> Option<u32> {
        let current = self.current_drive_path().last().copied();
        current.or_else(|| self.active_link().map(|link| link.root))
    }

    /// Chuỗi id thư mục đang mở của khung Drive (khu vực phẳng => rỗng). Với link là phần bên dưới gốc link.
    pub(crate) fn current_drive_path(&self) -> &[u32] {
        if self.link_mode {
            return self.link.as_ref().map_or(&[], |link| link.path.as_slice());
        }
        match self.area {
            DriveArea::MyDrive => self.my_path.as_slice(),
            DriveArea::SharedWithMe => self.shared_path.as_slice(),
            _ => &[],
        }
    }

    // ── Dữ liệu hiển thị ──────────────────────────────────────────────────

    /// Các dòng đang hiển thị của một khung: đã lọc (tìm kiếm / "của tôi") và đã sắp xếp.
    ///
    /// Kết quả được giữ lại tới khi `RowsKey` đổi, nên vẽ lại liên tục (tiến trình truyền tải, gõ phím)
    /// không phải lọc và sắp xếp lại hàng nghìn dòng.
    pub(crate) fn rows(&self, kind: PaneKind, cx: &App) -> Rc<Vec<Row>> {
        let key = self.rows_key(kind, cx);
        let cache = &self.pane_list(kind).cache;
        if let Some((cached, rows)) = cache.borrow().as_ref()
            && *cached == key
        {
            return rows.clone();
        }
        let rows = Rc::new(self.build_rows(kind, &key.query));
        *cache.borrow_mut() = Some((key, rows.clone()));
        rows
    }

    fn rows_key(&self, kind: PaneKind, cx: &App) -> RowsKey {
        let revision = self.data.revision();
        let sort = self.pane_list(kind).sort;
        let query = self.search_query(kind, cx);
        match kind {
            PaneKind::Drive => RowsKey {
                revision,
                source: self.area as usize,
                folder: self.drive_folder(),
                mode: if self.link_mode {
                    self.link_serial + 1
                } else {
                    0
                },
                owned_only: self.owned_filter_active(),
                sort,
                query,
            },
            PaneKind::Local => RowsKey {
                revision,
                source: self.local_volume,
                folder: self.local_path.last().copied(),
                mode: u64::from(self.local_show_drives),
                owned_only: false,
                sort,
                query,
            },
        }
    }

    fn build_rows(&self, kind: PaneKind, query: &str) -> Vec<Row> {
        let mut rows: Vec<Row> = match kind {
            PaneKind::Drive => {
                if self.link_mode && self.link.is_none() {
                    // Đang chờ người dùng dán link (hoặc đang mở).
                    Vec::new()
                } else {
                    // Nội dung link là một thư mục trong cây Drive nên liệt kê y như "Drive của tôi".
                    let area = if self.link_mode {
                        DriveArea::MyDrive
                    } else {
                        self.area
                    };
                    self.data
                        .items_for_area(area, self.drive_folder())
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
                    let writable = self.local_folder_writable(parent);
                    self.data
                        .local_children(self.local_volume, parent)
                        .into_iter()
                        .map(|entry| Row::from_local(entry, writable))
                        .collect()
                }
            }
        };
        if !query.is_empty() {
            rows.retain(|r| r.name.to_lowercase().contains(query));
        }
        if kind == PaneKind::Drive && self.owned_filter_active() {
            rows.retain(|r| r.other_owner.is_none());
        }
        sort_rows(&mut rows, self.pane_list(kind).sort);
        rows
    }

    /// Chỉ các dòng đang hiển thị VÀ đang được chọn (mục bị lọc ẩn không bao giờ bị tác động).
    pub(crate) fn selected_rows(&self, kind: PaneKind, cx: &App) -> Vec<Row> {
        let list = self.pane_list(kind);
        self.rows(kind, cx)
            .iter()
            .filter(|r| list.selected.contains(&r.id))
            .cloned()
            .collect()
    }
}

/// Chiều cao panel hàng đợi: 30% cửa sổ, trong khoảng 160–300 px để danh sách tệp vẫn đủ chỗ.
fn queue_height(viewport: Pixels) -> Pixels {
    px((f32::from(viewport) * 0.3).clamp(160.0, 300.0))
}

impl Render for PeaDriveApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette::from_app(cx, self.dark);

        // Bắt buộc cập nhật: chỉ dựng màn hình khóa - phía sau không còn nút hay phím tắt nào.
        if self.is_update_locked() {
            return div()
                .size_full()
                .track_focus(&self.focus_handle)
                .bg(pal.bg)
                .text_color(pal.fg)
                .child(self.render_update_lock(pal, cx))
                .into_any_element();
        }

        match self.session {
            Session::Starting => return self.render_starting(pal),
            Session::SignedOut => return self.render_sign_in(pal, false, cx),
            Session::Ready => {}
        }

        let dual = self.layout.is_dual();

        // Vùng làm việc chính: 1 pane (Drive) hoặc 2 pane (Drive | Máy tính).
        let mut panes = h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .child(self.render_drive_pane(pal, window, cx));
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
            let height = queue_height(window.viewport_size().height);
            main = main.child(self.render_queue_panel(pal, height, cx));
        }

        let root = v_flex()
            .size_full()
            // Phím tắt: view gốc giữ tiêu điểm + ngữ cảnh phím; hành động gắn ở `with_commands`.
            .key_context(APP_KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .bg(pal.bg)
            .text_color(pal.fg)
            .child(self.render_header(pal, cx))
            .children(self.render_update_banner(pal, cx))
            .children(self.render_offline_banner(pal, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_nav(pal, cx))
                    .child(main),
            )
            .child(self.render_status_bar(pal, cx));
        let mut root = self.with_commands(root, cx);

        // Lớp phủ: menu tài khoản (vẽ sau cùng nên nằm trên mọi thứ khác trừ hộp thoại).
        if self.account_menu_open {
            root = root.child(self.render_account_menu(pal, cx));
        }
        if self.smart_menu_open {
            root = root.child(self.render_smart_menu(pal, cx));
        }
        if self.adding_account {
            root = root.child(self.render_sign_in(pal, true, cx));
        }
        root.into_any_element()
    }
}
