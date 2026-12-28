//! Khung Google Drive: các vị trí ở thanh bên, breadcrumb, lọc "chỉ mục tôi sở hữu", vùng chọn và Link Mode.

use peadrive_core::service::{Crumb, DriveEntry, LinkTarget, Location};

use crate::entry::Row;
use crate::selection::{count_label, Selection};
use crate::sort::SortPrefs;

/// Thanh bên. "Bộ nhớ dùng chung" (`Location::SharedDrives`) được lõi hỗ trợ nhưng chủ ý không hiện.
pub const SIDEBAR: [Location; 5] = [Location::My, Location::Shared, Location::Starred, Location::Trash, Location::Storage];

pub fn location_label(l: Location) -> &'static str {
    match l {
        Location::My => "Drive của tôi",
        Location::Shared => "Được chia sẻ",
        Location::SharedDrives => "Bộ nhớ dùng chung",
        Location::Starred => "Có gắn dấu sao",
        Location::Trash => "Thùng rác",
        Location::Storage => "Bộ nhớ",
        Location::Link => "Link Drive",
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    My,
    Link,
}

/// Việc cần làm sau [`DrivePane::begin_load`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListRequest {
    /// Gọi `Service::list_drive(location, &folder_id, resource_key.as_deref())`.
    Folder { location: Location, folder_id: String, resource_key: Option<String> },
    /// Link tới MỘT file: chỉ hiện file đó, không gọi API.
    Items(Vec<DriveEntry>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmptyState {
    NotConnected,
    Error(String),
    Loading,
    NoMatch,
    NothingOwned,
    DropHere,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkOutcome {
    /// Link nằm trong Drive của tôi: đã chuyển tới đúng chỗ (hiện toast [`OPENED_IN_MY_DRIVE`]).
    OpenedInMyDrive,
    LinkMode,
}

pub const OPENED_IN_MY_DRIVE: &str = "Link này nằm trong Drive của tôi — đã mở đúng vị trí";

/// Drive của tôi được cất lại khi vào Link Mode.
#[derive(Debug, Clone)]
struct Saved {
    location: Location,
    crumbs: Vec<Crumb>,
    items: Vec<DriveEntry>,
    search: String,
    selection: Selection,
    error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DrivePane {
    pub mode: Mode,
    pub location: Location,
    pub crumbs: Vec<Crumb>,
    pub items: Vec<DriveEntry>,
    pub search: String,
    pub selection: Selection,
    pub link_root: Option<DriveEntry>,
    pub loading: bool,
    pub error: Option<String>,
    /// Lọc "Chỉ mục tôi sở hữu": giữ khi đổi thư mục/vị trí, tắt khi mở lại app.
    pub owned_only: bool,
    reveal: Option<String>,
    saved: Option<Box<Saved>>,
    request: u64,
}

impl DrivePane {
    // ───────── nạp danh sách ─────────

    pub fn folder_id(&self) -> String {
        match (self.crumbs.last(), &self.link_root) {
            (Some(c), _) => c.id.clone(),
            (None, Some(root)) if self.mode == Mode::Link => root.id.clone(),
            _ => "root".into(),
        }
    }

    fn resource_key(&self) -> Option<String> {
        if self.mode != Mode::Link {
            return None;
        }
        match self.crumbs.last() {
            Some(c) => c.resource_key.clone(),
            None => self.link_root.as_ref().and_then(|r| r.resource_key.clone()),
        }
    }

    pub fn list_request(&self) -> ListRequest {
        match &self.link_root {
            Some(root) if self.mode == Mode::Link && !root.is_dir => ListRequest::Items(vec![root.clone()]),
            _ => ListRequest::Folder { location: self.location, folder_id: self.folder_id(), resource_key: self.resource_key() },
        }
    }

    /// Bắt đầu nạp. `keep_selection` = làm mới tại chỗ (giữ danh sách và vùng chọn trong lúc chờ).
    pub fn begin_load(&mut self, keep_selection: bool) -> (u64, ListRequest) {
        self.request += 1;
        self.loading = true;
        self.error = None;
        if !keep_selection {
            self.selection.clear();
            self.items.clear();
        }
        (self.request, self.list_request())
    }

    /// Bỏ qua kết quả của yêu cầu cũ. Trả về khoá cần chọn-và-cuộn-tới (mở từ link tới một file).
    pub fn finish_load(&mut self, ticket: u64, result: Result<Vec<DriveEntry>, String>) -> Option<String> {
        if ticket != self.request {
            return None;
        }
        self.loading = false;
        match result {
            Ok(items) => {
                self.items = items;
                let keys: Vec<&str> = self.items.iter().map(Row::key).collect();
                self.selection.retain(&keys);
                let pick = self.reveal.take().filter(|p| keys.contains(&p.as_str()))?;
                self.selection.set([pick.clone()], Some(pick.clone()));
                Some(pick)
            }
            Err(e) => {
                self.items.clear();
                self.error = Some(e);
                None
            }
        }
    }

    // ───────── điều hướng (sau đó gọi `begin_load(false)`) ─────────

    /// Mở một thư mục đang hiển thị. `false` nếu mục không phải thư mục (giao diện mở `web_view_link`).
    pub fn open_folder(&mut self, entry: &DriveEntry) -> bool {
        if !entry.is_dir {
            return false;
        }
        self.crumbs.push(Crumb { id: entry.id.clone(), name: entry.name.clone(), resource_key: entry.resource_key.clone() });
        self.search.clear();
        true
    }

    pub fn can_go_back(&self) -> bool {
        !self.crumbs.is_empty()
    }

    pub fn go_back(&mut self) -> bool {
        let moved = self.crumbs.pop().is_some();
        if moved {
            self.search.clear();
        }
        moved
    }

    /// Bấm breadcrumb thứ `index`; `None` = gốc.
    pub fn go_to(&mut self, index: Option<usize>) {
        self.crumbs.truncate(index.map_or(0, |i| i + 1));
        self.search.clear();
    }

    /// Bấm một vị trí ở thanh bên (rời Link Mode nếu đang ở đó).
    pub fn select_location(&mut self, location: Location) {
        self.exit_link_mode();
        self.location = location;
        self.crumbs.clear();
        self.search.clear();
    }

    /// Nhãn mắt xích gốc của breadcrumb.
    pub fn root_label(&self) -> &str {
        match &self.link_root {
            Some(r) if self.mode == Mode::Link => &r.name,
            _ => location_label(self.location),
        }
    }

    // ───────── Link Mode ─────────

    fn fresh(&mut self) {
        self.crumbs.clear();
        self.items.clear();
        self.search.clear();
        self.selection.clear();
        self.link_root = None;
        self.reveal = None;
        self.error = None;
        self.loading = false;
        self.request += 1; // bỏ mọi kết quả đang chờ
    }

    /// Kết quả `Service::open_link`. Link lỗi thì không gọi hàm này: khung giữ nguyên chế độ hiện tại.
    pub fn enter_link(&mut self, target: LinkTarget) -> LinkOutcome {
        if let Some(spot) = target.my_drive {
            self.saved = None;
            self.fresh();
            self.mode = Mode::My;
            self.location = Location::My;
            self.crumbs = spot.crumbs;
            self.reveal = spot.select;
            return LinkOutcome::OpenedInMyDrive;
        }
        if self.mode != Mode::Link {
            self.saved = Some(Box::new(Saved {
                location: self.location,
                crumbs: std::mem::take(&mut self.crumbs),
                items: std::mem::take(&mut self.items),
                search: std::mem::take(&mut self.search),
                selection: std::mem::take(&mut self.selection),
                error: self.error.take(),
            }));
        }
        self.fresh();
        self.mode = Mode::Link;
        self.location = Location::Link;
        self.link_root = Some(target.entry);
        LinkOutcome::LinkMode
    }

    /// Quay về Drive của tôi, khôi phục đúng trạng thái trước khi vào Link Mode. Sau đó gọi `begin_load(true)`.
    pub fn exit_link_mode(&mut self) {
        if self.mode != Mode::Link {
            return;
        }
        self.fresh();
        self.mode = Mode::My;
        self.location = Location::My;
        if let Some(back) = self.saved.take() {
            self.location = back.location;
            self.crumbs = back.crumbs;
            self.items = back.items;
            self.search = back.search;
            self.selection = back.selection;
            self.error = back.error;
        }
    }

    /// Đổi tài khoản: về gốc "Drive của tôi" (giữ bộ lọc sở hữu).
    pub fn on_account_changed(&mut self) {
        self.saved = None;
        self.fresh();
        self.mode = Mode::My;
        self.location = Location::My;
    }

    /// Mất kết nối: rời Link Mode và xoá danh sách.
    pub fn on_disconnected(&mut self) {
        self.exit_link_mode();
        self.items.clear();
        self.crumbs.clear();
        self.request += 1;
        self.loading = false;
    }

    // ───────── hiển thị ─────────

    pub fn visible(&self, sort: &SortPrefs) -> Vec<&DriveEntry> {
        let q = self.search.trim().to_lowercase();
        let mut items: Vec<&DriveEntry> = self
            .items
            .iter()
            // Chưa biết chủ sở hữu thì không tính là của tôi.
            .filter(|i| !self.owned_only || i.owned_by_me == Some(true))
            .filter(|i| q.is_empty() || i.name.to_lowercase().contains(&q))
            .collect();
        sort.sort(&mut items);
        items
    }

    pub fn selected(&self, sort: &SortPrefs) -> Vec<&DriveEntry> {
        self.visible(sort).into_iter().filter(|i| self.selection.contains(&i.id)).collect()
    }

    /// Bật/tắt lọc sở hữu. Mục bị ẩn thì bỏ khỏi vùng chọn để không thao tác nhầm.
    pub fn toggle_owned_only(&mut self, sort: &SortPrefs) {
        self.owned_only = !self.owned_only;
        let shown: Vec<String> = self.visible(sort).iter().map(|i| i.id.clone()).collect();
        self.selection.retain(&shown.iter().map(String::as_str).collect::<Vec<_>>());
    }

    pub fn empty_state(&self, connected: bool, sort: &SortPrefs) -> Option<EmptyState> {
        if !connected {
            return Some(EmptyState::NotConnected);
        }
        if let Some(e) = &self.error {
            return Some(EmptyState::Error(e.clone()));
        }
        if !self.visible(sort).is_empty() {
            return None;
        }
        Some(if self.loading {
            EmptyState::Loading
        } else if !self.search.trim().is_empty() {
            EmptyState::NoMatch
        } else if self.owned_only && !self.items.is_empty() {
            EmptyState::NothingOwned
        } else {
            EmptyState::DropHere
        })
    }

    pub fn footer(&self, connected: bool, sort: &SortPrefs) -> (String, &'static str) {
        let left = if connected { count_label(&self.selection, &self.visible(sort)) } else { "—".into() };
        (left, if self.owned_only { "Đang lọc: chỉ mục tôi sở hữu" } else { "" })
    }

    // ───────── quy tắc tải lên ─────────

    /// Đã đăng nhập, không ở Link Mode, và (ngoài "Drive của tôi") đã vào một thư mục. Dùng chung cho nút và kéo-thả.
    pub fn can_upload_here(&self, connected: bool) -> bool {
        self.upload_block_reason(connected).is_none()
    }

    pub fn upload_block_reason(&self, connected: bool) -> Option<&'static str> {
        if !connected {
            Some("Chưa kết nối Google Drive")
        } else if self.mode == Mode::Link {
            Some("Không thể tải lên ở chế độ Link")
        } else if self.location != Location::My && self.crumbs.is_empty() {
            Some("Chưa chọn thư mục Drive")
        } else {
            None
        }
    }

    /// Tên thư mục đích đang mở (hiện trên lớp kéo-thả và hộp thoại Smart Upload).
    pub fn destination_name(&self) -> String {
        self.crumbs.last().map_or_else(|| location_label(self.location).to_string(), |c| c.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use peadrive_core::service::MyDriveSpot;

    fn entry(id: &str, is_dir: bool, mine: Option<bool>) -> DriveEntry {
        DriveEntry { id: id.into(), name: id.into(), is_dir, can_download: true, can_modify: true, owned_by_me: mine, ..Default::default() }
    }

    fn crumb(id: &str) -> Crumb {
        Crumb { id: id.into(), name: id.into(), resource_key: None }
    }

    fn load(p: &mut DrivePane, items: Vec<DriveEntry>) -> Option<String> {
        let (t, _) = p.begin_load(false);
        p.finish_load(t, Ok(items))
    }

    fn folder(p: &DrivePane) -> (Location, String, Option<String>) {
        match p.list_request() {
            ListRequest::Folder { location, folder_id, resource_key } => (location, folder_id, resource_key),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn navigation_and_sidebar() {
        let mut p = DrivePane::default();
        assert_eq!(folder(&p), (Location::My, "root".into(), None));
        assert!(p.open_folder(&entry("F1", true, None)));
        assert!(!p.open_folder(&entry("x.txt", false, None)));
        p.open_folder(&entry("F2", true, None));
        assert_eq!(folder(&p).1, "F2");
        p.go_to(Some(0));
        assert_eq!((folder(&p).1, p.destination_name()), ("F1".into(), "F1".into()));
        assert!(p.go_back() && !p.go_back());
        p.select_location(Location::Trash);
        assert_eq!((p.root_label(), p.can_upload_here(true)), ("Thùng rác", false));
        assert_eq!(p.upload_block_reason(true), Some("Chưa chọn thư mục Drive"));
        p.open_folder(&entry("F3", true, None));
        assert!(p.can_upload_here(true) && !p.can_upload_here(false));
    }

    #[test]
    fn link_mode_keeps_my_drive_aside_and_uses_resource_keys() {
        let sort = SortPrefs::default();
        let mut p = DrivePane::default();
        p.open_folder(&entry("Cua-toi", true, None));
        load(&mut p, vec![entry("a.txt", false, None)]);
        p.selection.click(&["a.txt"], "a.txt", false, false);

        let root = DriveEntry { id: "LINK".into(), name: "Chia sẻ".into(), is_dir: true, resource_key: Some("0-rk".into()), ..Default::default() };
        assert_eq!(p.enter_link(LinkTarget { entry: root, my_drive: None }), LinkOutcome::LinkMode);
        assert_eq!(folder(&p), (Location::Link, "LINK".into(), Some("0-rk".into())));
        assert_eq!(p.root_label(), "Chia sẻ");
        assert_eq!(p.upload_block_reason(true), Some("Không thể tải lên ở chế độ Link"));
        p.open_folder(&DriveEntry { resource_key: Some("0-sub".into()), ..entry("SUB", true, None) });
        assert_eq!(folder(&p).2.as_deref(), Some("0-sub"));

        p.exit_link_mode();
        assert_eq!((p.mode, folder(&p).1.as_str()), (Mode::My, "Cua-toi"));
        assert_eq!(p.selected(&sort).len(), 1, "khôi phục danh sách và vùng chọn");

        // Link tới một file: chỉ hiện file đó.
        let file = entry("one.bin", false, None);
        p.enter_link(LinkTarget { entry: file.clone(), my_drive: None });
        assert_eq!(p.list_request(), ListRequest::Items(vec![file]));
    }

    #[test]
    fn a_link_inside_my_drive_opens_there_and_reveals_the_file() {
        let mut p = DrivePane::default();
        p.enter_link(LinkTarget { entry: entry("L", true, None), my_drive: None });
        let spot = MyDriveSpot { crumbs: vec![crumb("Anh"), crumb("2026")], select: Some("f.jpg".into()) };
        assert_eq!(p.enter_link(LinkTarget { entry: entry("f.jpg", false, None), my_drive: Some(spot) }), LinkOutcome::OpenedInMyDrive);
        assert_eq!((p.mode, folder(&p).1.as_str()), (Mode::My, "2026"));
        assert_eq!(load(&mut p, vec![entry("e.jpg", false, None), entry("f.jpg", false, None)]).as_deref(), Some("f.jpg"));
        assert!(p.selection.contains("f.jpg"));
    }

    #[test]
    fn owned_filter_and_empty_states() {
        let sort = SortPrefs::default();
        let mut p = DrivePane::default();
        assert_eq!(p.empty_state(false, &sort), Some(EmptyState::NotConnected));
        let (stale, _) = p.begin_load(false);
        let (t, _) = p.begin_load(false);
        assert_eq!(p.empty_state(true, &sort), Some(EmptyState::Loading));
        assert!(p.finish_load(stale, Ok(vec![entry("cu", false, None)])).is_none() && p.items.is_empty());
        p.finish_load(t, Ok(vec![entry("mine", false, Some(true)), entry("theirs", false, Some(false)), entry("unknown", false, None)]));
        p.selection.select_all(&["mine", "theirs"]);
        p.toggle_owned_only(&sort);
        assert_eq!(p.visible(&sort).len(), 1);
        assert_eq!(p.footer(true, &sort), ("1 mục đã chọn: 0 B".into(), "Đang lọc: chỉ mục tôi sở hữu"));
        p.items.retain(|i| i.owned_by_me != Some(true));
        assert_eq!(p.empty_state(true, &sort), Some(EmptyState::NothingOwned));
        p.search = "q".into();
        assert_eq!(p.empty_state(true, &sort), Some(EmptyState::NoMatch));
        let (t, _) = p.begin_load(false);
        p.finish_load(t, Err("Mất mạng".into()));
        assert_eq!(p.empty_state(true, &sort), Some(EmptyState::Error("Mất mạng".into())));
    }
}
