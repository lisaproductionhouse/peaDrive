//! Bộ nhớ đệm mà giao diện đọc đồng bộ trong `render`. Lõi nạp bất đồng bộ rồi ghi vào đây;
//! `revision` tăng mỗi khi dữ liệu đổi để danh sách dựng lại.

use std::collections::HashMap;
use std::path::Path;

use chrono::{DateTime, Local};
use peadrive_core::auth::AccountList;
use peadrive_core::local::LocalListing;
use peadrive_core::engine::WatchInfo;
use peadrive_core::service::{DriveEntry, FolderChoice};

use super::models::*;
use crate::state::DriveArea;

/// Khoá chuỗi (id Drive, đường dẫn máy) <-> số ổn định mà giao diện dùng để chọn, kéo-thả, mở thư mục.
#[derive(Default)]
struct Ids {
    by_key: HashMap<String, u32>,
    keys: Vec<String>,
}

impl Ids {
    fn get(&mut self, key: String) -> u32 {
        if let Some(&id) = self.by_key.get(&key) {
            return id;
        }
        self.keys.push(key.clone());
        let id = self.keys.len() as u32;
        self.by_key.insert(key, id);
        id
    }

    fn drive(&mut self, drive_id: &str) -> u32 {
        self.get(format!("d:{drive_id}"))
    }

    fn path(&mut self, path: &str) -> u32 {
        self.get(format!("l:{path}"))
    }

    fn path_of(&self, id: u32) -> Option<&str> {
        let key = self.keys.get((id as usize).checked_sub(1)?)?;
        key.strip_prefix("l:")
    }
}

/// Một danh sách Drive có thể nạp.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Listing {
    /// Gốc của một khu vực (Drive của tôi, Được chia sẻ, Thùng rác...).
    Root(DriveArea),
    /// Bên trong một thư mục (kể cả thư mục gốc của link).
    Folder(u32),
}

#[derive(Default)]
pub struct ListingState {
    pub items: Vec<u32>,
    /// Đang có yêu cầu nạp chưa trả về.
    pub loading: bool,
    /// Đã có ít nhất một lần nạp thành công.
    pub loaded: bool,
    /// Lỗi của lần nạp gần nhất.
    pub error: Option<String>,
    /// Có yêu cầu nạp lại trong lúc đang nạp (dữ liệu sắp về có thể đã cũ).
    again: bool,
}

impl ListingState {
    fn begin(&mut self) -> bool {
        if self.loading {
            self.again = true;
            return false;
        }
        self.loading = true;
        self.error = None;
        true
    }

    /// `true` = cần nạp lại lần nữa.
    fn done(&mut self, result: Result<Vec<u32>, String>) -> bool {
        self.loading = false;
        match result {
            Ok(items) => {
                self.items = items;
                self.loaded = true;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        std::mem::take(&mut self.again)
    }
}

#[derive(Default)]
pub struct Store {
    pub accounts: Vec<Account>,
    /// Chỉ số tài khoản đang dùng trong `accounts`.
    pub active: usize,
    no_account: Account,
    ids: Ids,
    drive: HashMap<u32, DriveItem>,
    listings: HashMap<Listing, ListingState>,
    local: HashMap<u32, LocalEntry>,
    /// Thư mục máy đã liệt kê (gốc ổ đĩa cũng là một thư mục).
    local_listings: HashMap<u32, ListingState>,
    pub local_volumes: Vec<LocalVolume>,
    /// Lối tắt thư mục (Desktop, Documents, Downloads...): (tên lõi đặt, đường dẫn).
    pub places: Vec<(String, String)>,
    /// Id thư mục gốc của từng ổ, cùng thứ tự `local_volumes`.
    volume_roots: Vec<u32>,
    pub download_dir: String,
    /// Thư mục riêng của app, dùng khi thư mục đích không có quyền ghi.
    pub fallback_dir: String,
    /// Hàng đợi truyền tải và các lượt theo dõi Smart Upload (nối ở bước sau).
    pub tasks: Vec<TransferTask>,
    pub watches: Vec<SmartWatch>,
    /// Đích người dùng chọn cho từng lượt theo dõi (lõi chỉ trả nhãn tiếng Việt).
    watch_dests: HashMap<u32, SmartDest>,
    /// Thư mục ghi được cho Smart Upload: (trong Drive của tôi, id, đường dẫn).
    folder_choices: Vec<(bool, u32, Vec<String>)>,
    revision: u64,
}

impl Store {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn bump(&mut self) {
        self.revision += 1;
    }

    // ── Tài khoản ─────────────────────────────────────────────────────────

    /// Trống khi chưa đăng nhập (lúc đó giao diện chính không được vẽ).
    pub fn active_account(&self) -> &Account {
        self.accounts.get(self.active).unwrap_or(&self.no_account)
    }

    pub fn active_key(&self) -> Option<&str> {
        self.accounts.get(self.active).map(|a| a.key.as_str())
    }

    pub fn account_key(&self, index: usize) -> Option<String> {
        self.accounts.get(index).map(|a| a.key.clone())
    }

    /// Thay danh sách tài khoản; dung lượng đã biết được giữ lại theo mã tài khoản.
    pub fn set_accounts(&mut self, list: AccountList) {
        let known: HashMap<String, (u64, u64)> = self
            .accounts
            .drain(..)
            .map(|a| (a.key, (a.quota_used, a.quota_total)))
            .collect();
        self.accounts = list
            .accounts
            .into_iter()
            .enumerate()
            .map(|(ix, info)| {
                let (quota_used, quota_total) = known.get(&info.id).copied().unwrap_or_default();
                Account {
                    id: ix as u32 + 1,
                    name: if info.name.is_empty() {
                        info.email.clone()
                    } else {
                        info.name
                    },
                    email: info.email,
                    key: info.id,
                    quota_used,
                    quota_total,
                }
            })
            .collect();
        // Không có tài khoản đang dùng -> chỉ số ngoài danh sách (`active_key` trả `None`).
        self.active = list
            .active
            .and_then(|key| self.accounts.iter().position(|a| a.key == key))
            .unwrap_or(usize::MAX);
    }

    pub fn set_quota(&mut self, key: &str, used: u64, total: u64) {
        if let Some(account) = self.accounts.iter_mut().find(|a| a.key == key) {
            account.quota_used = used;
            account.quota_total = total;
        }
    }

    // ── Drive ─────────────────────────────────────────────────────────────

    /// Đổi tài khoản / đăng xuất: bỏ mọi dữ liệu Drive (giữ bảng id và dữ liệu trên máy).
    pub fn clear_drive(&mut self) {
        self.drive.clear();
        self.listings.clear();
        self.folder_choices.clear();
        self.bump();
    }

    pub fn listing(&self, listing: Listing) -> Option<&ListingState> {
        self.listings.get(&listing)
    }

    /// `false` nếu danh sách này đang được nạp sẵn rồi.
    pub fn start_loading(&mut self, listing: Listing) -> bool {
        self.listings.entry(listing).or_default().begin()
    }

    /// Ghi kết quả nạp; trả `true` nếu phải nạp lại.
    pub fn finish_listing(
        &mut self,
        listing: Listing,
        result: Result<Vec<DriveEntry>, String>,
    ) -> bool {
        let result = result.map(|entries| {
            entries
                .into_iter()
                .map(|entry| self.upsert(entry, listing))
                .collect()
        });
        let again = self.listings.entry(listing).or_default().done(result);
        self.bump();
        again
    }

    fn upsert(&mut self, entry: DriveEntry, listing: Listing) -> u32 {
        let id = self.ids.drive(&entry.id);
        let old = self.drive.get(&id);
        let parent = match listing {
            Listing::Folder(folder) => Some(folder),
            Listing::Root(_) => old.and_then(|o| o.parent),
        };
        let starred =
            listing == Listing::Root(DriveArea::Starred) || old.is_some_and(|o| o.starred);
        let item = drive_item(id, parent, entry, starred);
        self.drive.insert(id, item);
        id
    }

    pub fn drive_item(&self, id: u32) -> Option<&DriveItem> {
        self.drive.get(&id)
    }

    /// Mục của khu vực (`folder == None`: gốc) hoặc của một thư mục.
    pub fn items_for_area(&self, area: DriveArea, folder: Option<u32>) -> Vec<&DriveItem> {
        let listing = folder.map_or(Listing::Root(area), Listing::Folder);
        self.listings.get(&listing).map_or_else(Vec::new, |state| {
            state
                .items
                .iter()
                .filter_map(|id| self.drive.get(id))
                .collect()
        })
    }

    pub fn has_trash(&self) -> bool {
        !self.trashed_ids().is_empty()
    }

    pub fn trashed_ids(&self) -> Vec<u32> {
        self.listings
            .get(&Listing::Root(DriveArea::Trash))
            .map(|state| state.items.clone())
            .unwrap_or_default()
    }

    /// Bỏ ngay các mục khỏi mọi danh sách (sau khi xoá / khôi phục), trước khi lõi nạp lại.
    pub fn remove_drive_items(&mut self, ids: &[u32]) {
        for state in self.listings.values_mut() {
            state.items.retain(|id| !ids.contains(id));
        }
        self.bump();
    }

    /// Đổi tên ngay trên giao diện, không chờ nạp lại.
    pub fn rename_drive_item(&mut self, id: u32, name: &str) {
        if let Some(item) = self.drive.get_mut(&id) {
            item.name = name.to_string();
            if !item.kind.is_folder() {
                item.ext = ext_of(name);
                item.kind = ItemKind::from_ext(&item.ext);
            }
            self.bump();
        }
    }

    /// Gắn link vừa mở: trả id thư mục gốc. Link tới một tệp thì gốc là thư mục ảo chứa đúng tệp đó.
    pub fn mount_link(&mut self, entry: DriveEntry) -> u32 {
        if entry.is_dir {
            let id = self.ids.drive(&entry.id);
            let item = drive_item(id, None, entry, false);
            self.drive.insert(id, item);
            self.bump();
            return id;
        }
        let root = self.ids.get(format!("link:{}", entry.id));
        let mut folder = drive_item(root, None, entry.clone(), false);
        folder.drive_id = String::new();
        folder.kind = ItemKind::Folder;
        folder.ext = String::new();
        folder.size = None;
        self.drive.insert(root, folder);
        let listing = Listing::Folder(root);
        let file = self.upsert(entry, listing);
        self.listings.insert(
            listing,
            ListingState {
                items: vec![file],
                loaded: true,
                ..ListingState::default()
            },
        );
        self.bump();
        root
    }

    /// Ghi nhận chuỗi thư mục lõi vừa dò được (để breadcrumb có tên); trả id theo thứ tự.
    pub fn insert_folder_path(&mut self, folders: Vec<(String, String)>) -> Vec<u32> {
        let mut ids: Vec<u32> = Vec::with_capacity(folders.len());
        for (drive_id, name) in folders {
            let id = self.ids.drive(&drive_id);
            let parent = ids.last().copied();
            self.drive.entry(id).or_insert_with(|| DriveItem {
                id,
                drive_id,
                resource_key: None,
                parent,
                name,
                kind: ItemKind::Folder,
                ext: String::new(),
                size: None,
                modified: String::new(),
                owner: Owner::Me,
                access: Access::Owner,
                starred: false,
            });
            ids.push(id);
        }
        self.bump();
        ids
    }

    /// Ghi danh sách thư mục đích vừa dò được (mỗi mục là một thư mục mở được).
    pub fn set_folder_choices(&mut self, folders: Vec<FolderChoice>) {
        self.folder_choices = folders
            .into_iter()
            .map(|folder| {
                let id = self.ids.drive(&folder.id);
                let name = folder.names.last().cloned().unwrap_or_default();
                self.drive.entry(id).or_insert_with(|| DriveItem {
                    id,
                    drive_id: folder.id,
                    resource_key: None,
                    parent: None,
                    name,
                    kind: ItemKind::Folder,
                    ext: String::new(),
                    size: None,
                    modified: String::new(),
                    owner: Owner::Me,
                    access: Access::Owner,
                    starred: false,
                });
                (folder.mine, id, folder.names)
            })
            .collect();
    }

    pub fn writable_folders(&self, mine: bool) -> Vec<(u32, Vec<String>)> {
        self.folder_choices
            .iter()
            .filter(|(in_mine, ..)| *in_mine == mine)
            .map(|(_, id, names)| (*id, names.clone()))
            .collect()
    }

    // ── Trên máy ──────────────────────────────────────────────────────────

    /// Cập nhật danh sách ổ đĩa từ trang "máy tính" của lõi.
    pub fn set_volumes(&mut self, page: LocalListing) {
        let mut volumes = Vec::new();
        let mut roots = Vec::new();
        let mut places = Vec::new();
        for item in page.items {
            if item.kind == Some("place") {
                places.push((item.name, item.path));
                continue;
            }
            if item.kind != Some("drive") {
                continue;
            }
            roots.push(self.ids.path(&item.path));
            volumes.push(LocalVolume {
                label: item.name,
                mount: item.path,
                free: item.free,
                total: item.total,
            });
        }
        self.local_volumes = volumes;
        self.places = places;
        self.volume_roots = roots;
        self.bump();
    }

    /// Id của thư mục đang mở (`parent == None`: gốc ổ đĩa).
    pub fn local_folder_id(&self, volume: usize, parent: Option<u32>) -> Option<u32> {
        parent.or_else(|| self.volume_roots.get(volume).copied())
    }

    pub fn local_path_of(&self, folder: u32) -> Option<String> {
        self.ids.path_of(folder).map(str::to_string)
    }

    pub fn local_listing(&self, folder: u32) -> Option<&ListingState> {
        self.local_listings.get(&folder)
    }

    pub fn start_local_loading(&mut self, folder: u32) -> bool {
        self.local_listings.entry(folder).or_default().begin()
    }

    pub fn finish_local_listing(
        &mut self,
        folder: u32,
        result: Result<LocalListing, String>,
    ) -> bool {
        let result = result.map(|listing| {
            listing
                .items
                .into_iter()
                .map(|item| {
                    let id = self.ids.path(&item.path);
                    let ext = if item.is_dir {
                        String::new()
                    } else {
                        ext_of(&item.name)
                    };
                    let writable = self.local.get(&id).is_none_or(|e| e.writable);
                    let entry = LocalEntry {
                        id,
                        path: item.path,
                        kind: if item.is_dir {
                            ItemKind::Folder
                        } else {
                            ItemKind::from_ext(&ext)
                        },
                        ext,
                        size: (!item.is_dir).then_some(item.size),
                        modified: local_time(&item.mod_time),
                        name: item.name,
                        writable,
                    };
                    self.local.insert(id, entry);
                    id
                })
                .collect()
        });
        let again = self.local_listings.entry(folder).or_default().done(result);
        self.bump();
        again
    }

    pub fn local_entry(&self, id: u32) -> Option<&LocalEntry> {
        self.local.get(&id)
    }

    pub fn local_children(&self, volume: usize, parent: Option<u32>) -> Vec<&LocalEntry> {
        self.local_folder_id(volume, parent)
            .and_then(|folder| self.local_listings.get(&folder))
            .map_or_else(Vec::new, |state| {
                state
                    .items
                    .iter()
                    .filter_map(|id| self.local.get(id))
                    .collect()
            })
    }

    /// Trên máy không cho hai mục cùng tên trong một thư mục (không phân biệt hoa thường).
    pub fn local_name_exists(
        &self,
        volume: usize,
        parent: Option<u32>,
        name: &str,
        exclude: Option<u32>,
    ) -> bool {
        let wanted = name.to_lowercase();
        self.local_children(volume, parent)
            .iter()
            .any(|e| Some(e.id) != exclude && e.name.to_lowercase() == wanted)
    }

    /// Ổ đĩa chứa `path` và chuỗi id thư mục từ gốc ổ tới nó (để mở thẳng một đường dẫn).
    pub fn locate_local(&mut self, path: &str) -> Option<(usize, Vec<u32>)> {
        let target = Path::new(path);
        let volume = self
            .local_volumes
            .iter()
            .enumerate()
            .filter(|(_, v)| target.starts_with(&v.mount))
            .max_by_key(|(_, v)| v.mount.len())
            .map(|(ix, _)| ix)?;
        let mount = self.local_volumes[volume].mount.clone();
        let relative = target.strip_prefix(&mount).ok()?;
        let mut current = Path::new(&mount).to_path_buf();
        let mut ids: Vec<u32> = Vec::new();
        for part in relative.components() {
            current.push(part);
            let full = current.to_string_lossy().into_owned();
            let id = self.ids.path(&full);
            self.local.entry(id).or_insert_with(|| LocalEntry {
                id,
                path: full,
                name: part.as_os_str().to_string_lossy().into_owned(),
                kind: ItemKind::Folder,
                ext: String::new(),
                size: None,
                modified: String::new(),
                writable: true,
            });
            ids.push(id);
        }
        self.bump();
        Some((volume, ids))
    }

    // ── Hàng đợi & Smart Upload (chưa nối) ────────────────────────────────

    pub fn active_task_count(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Running)
            .count()
    }

    pub fn pending_count(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| !matches!(t.status, TaskStatus::Done | TaskStatus::Canceled))
            .count()
    }

    pub fn speeds(&self) -> (u64, u64) {
        let running = self.tasks.iter().filter(|t| t.status == TaskStatus::Running);
        running.fold((0, 0), |(down, up), t| match t.direction {
            Direction::Download => (down + t.speed, up),
            Direction::Upload => (down, up + t.speed),
        })
    }

    pub fn queue_counts(&self) -> QueueCounts {
        let mut counts = QueueCounts::default();
        for task in &self.tasks {
            match task.status {
                TaskStatus::Running => counts.running += 1,
                TaskStatus::Queued => counts.queued += 1,
                TaskStatus::Paused => counts.paused += 1,
                TaskStatus::Failed => counts.failed += 1,
                TaskStatus::Done => counts.done += 1,
                TaskStatus::Canceled => counts.canceled += 1,
            }
        }
        counts
    }

    /// Nhớ đích đã chọn cho lượt theo dõi vừa bật (lượt mới nhất của thư mục nguồn này).
    pub fn remember_watch(&mut self, watches: &[WatchInfo], source: &str, mut dest: SmartDest) {
        let Some(id) = watches
            .iter()
            .filter(|w| w.source == source)
            .filter_map(|w| w.id.parse().ok())
            .max()
        else {
            return;
        };
        // Lõi tạo thư mục con trùng tên thư mục nguồn bên trong đích.
        if let Some(name) = Path::new(source).file_name() {
            dest.names.push(name.to_string_lossy().into_owned());
        }
        self.watch_dests.insert(id, dest);
    }

    /// Cập nhật danh sách theo dõi từ lõi; trả `true` nếu có thay đổi để vẽ lại.
    pub fn set_watches(&mut self, watches: Vec<WatchInfo>, now_ms: i64) -> bool {
        let next: Vec<SmartWatch> = watches
            .into_iter()
            .map(|w| {
                let id = w.id.parse().unwrap_or_default();
                let since_last = if w.last_queued > 0 {
                    u32::try_from((now_ms - w.last_queued).max(0) / 1000).unwrap_or(u32::MAX)
                } else {
                    0
                };
                SmartWatch {
                    id,
                    path: w.source,
                    kinds: w.extensions.iter().map(|e| e.to_uppercase()).collect(),
                    dest: self.watch_dests.get(&id).cloned().unwrap_or_default(),
                    running: w.error.is_none(),
                    detected: u32::try_from(w.queued).unwrap_or(u32::MAX),
                    last_file: w.last_file,
                    since_last,
                    waiting: w.waiting,
                    error: w.error,
                }
            })
            .collect();
        let changed = next != self.watches;
        self.watches = next;
        changed
    }

    pub fn watch_count(&self) -> usize {
        self.watches.len()
    }

    pub fn stop_watch(&mut self, id: u32) {
        self.watches.retain(|w| w.id != id);
    }

    pub fn stop_all_watches(&mut self) {
        self.watches.clear();
    }
}

fn drive_item(
    id: u32,
    parent: Option<u32>,
    entry: DriveEntry,
    starred: bool,
) -> DriveItem {
    let (kind, ext) = if entry.is_dir {
        (ItemKind::Folder, String::new())
    } else if entry.is_google_doc {
        // Tài liệu Google không có đuôi: nhãn là định dạng sẽ xuất ra khi tải về.
        let ext = entry.export_ext.unwrap_or_default().trim_start_matches('.').to_uppercase();
        (ItemKind::Document, ext)
    } else {
        let ext = ext_of(&entry.name);
        (ItemKind::from_ext(&ext), ext)
    };
    let owner = if entry.owned_by_me == Some(false) {
        Owner::Other {
            name: entry.owner.clone().unwrap_or_default(),
            email: String::new(),
        }
    } else {
        Owner::Me
    };
    let access = match (&owner, entry.can_modify) {
        (_, false) => Access::ViewOnly,
        (Owner::Me, true) => Access::Owner,
        (Owner::Other { .. }, true) => Access::Edit,
    };
    DriveItem {
        id,
        parent,
        size: (!entry.is_dir && !entry.is_google_doc).then_some(entry.size),
        modified: entry
            .modified_time
            .as_deref()
            .map(local_time)
            .unwrap_or_default(),
        drive_id: entry.id,
        resource_key: entry.resource_key,
        name: entry.name,
        kind,
        ext,
        owner,
        access,
        starred,
    }
}

/// RFC 3339 -> `YYYY-MM-DD HH:MM` theo giờ máy (sắp theo chuỗi vẫn đúng thứ tự thời gian).
fn local_time(rfc3339: &str) -> String {
    DateTime::parse_from_rfc3339(rfc3339)
        .map(|t| t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use peadrive_core::auth::AccountInfo;
    use peadrive_core::local::LocalItem;

    use super::*;

    fn entry(id: &str, name: &str, is_dir: bool) -> DriveEntry {
        DriveEntry {
            id: id.into(),
            name: name.into(),
            is_dir,
            size: 10,
            modified_time: Some("2026-12-01T08:00:00.000Z".into()),
            is_google_doc: false,
            export_ext: None,
            can_download: true,
            web_view_link: None,
            resource_key: None,
            can_modify: true,
            owned_by_me: Some(true),
            owner: None,
        }
    }

    fn account(id: &str) -> AccountInfo {
        AccountInfo {
            id: id.into(),
            email: format!("{id}@example.com"),
            name: String::new(),
        }
    }

    #[test]
    fn drive_ids_stay_stable_across_reloads() {
        let mut store = Store::default();
        let root = Listing::Root(DriveArea::MyDrive);
        assert!(store.start_loading(root));
        assert!(!store.start_loading(root), "không nạp trùng");
        store.finish_listing(root, Ok(vec![entry("f", "Phim", true), entry("a", "a.mp4", false)]));
        let first: Vec<u32> = store.items_for_area(DriveArea::MyDrive, None).iter().map(|i| i.id).collect();

        store.start_loading(root);
        store.finish_listing(root, Ok(vec![entry("a", "a.mp4", false), entry("f", "Phim", true)]));
        let again = store.items_for_area(DriveArea::MyDrive, None);
        assert_eq!(again[1].id, first[0]);
        assert_eq!(again[0].kind, ItemKind::Video);
        assert_eq!(again[0].size, Some(10));
        assert_eq!(again[1].size, None, "thư mục không có dung lượng");

        store.start_loading(root);
        store.finish_listing(root, Err("mất mạng".into()));
        let state = store.listing(root).unwrap();
        assert_eq!(state.error.as_deref(), Some("mất mạng"));
        assert_eq!(state.items.len(), 2, "lỗi nạp lại không xoá danh sách đang xem");
    }

    #[test]
    fn view_only_and_google_docs_are_mapped() {
        let mut doc = entry("g", "Kế hoạch", false);
        doc.is_google_doc = true;
        doc.export_ext = Some(".docx");
        doc.can_modify = false;
        doc.owned_by_me = Some(false);
        doc.owner = Some("Lan".into());
        let item = drive_item(1, None, doc, false);
        assert_eq!((item.ext.as_str(), item.size), ("DOCX", None));
        assert_eq!(item.access, Access::ViewOnly);
        assert_eq!(item.owner, Owner::Other { name: "Lan".into(), email: String::new() });
    }

    #[test]
    fn link_to_a_file_is_a_virtual_folder_holding_it() {
        let mut store = Store::default();
        let root = store.mount_link(entry("x", "clip.mov", false));
        assert!(store.drive_item(root).unwrap().drive_id.is_empty());
        let items = store.items_for_area(DriveArea::MyDrive, Some(root));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].parent, Some(root));
    }

    #[test]
    fn accounts_keep_quota_and_report_no_active_one() {
        let mut store = Store::default();
        store.set_accounts(AccountList {
            active: Some("b".into()),
            accounts: vec![account("a"), account("b")],
        });
        assert_eq!(store.active_key(), Some("b"));
        store.set_quota("b", 5, 15);
        store.set_accounts(AccountList {
            active: Some("b".into()),
            accounts: vec![account("b")],
        });
        assert_eq!(store.active_account().quota_total, 15);
        store.set_accounts(AccountList {
            active: None,
            accounts: Vec::new(),
        });
        assert_eq!(store.active_key(), None);
        assert!(store.active_account().email.is_empty());
    }

    #[test]
    fn a_deep_path_opens_with_breadcrumbs() {
        let mut store = Store::default();
        let volume = |path: &str| LocalItem {
            name: path.into(),
            path: path.into(),
            is_dir: true,
            size: 0,
            mod_time: String::new(),
            kind: Some("drive"),
            free: 1,
            total: 2,
        };
        store.set_volumes(LocalListing {
            current_path: "::drives".into(),
            parent_path: String::new(),
            items: vec![volume("/"), volume("/media")],
            free: 0,
        });
        let (volume, ids) = store.locate_local("/media/card/DCIM").unwrap();
        assert_eq!(volume, 1, "ổ có điểm gắn dài nhất");
        let names: Vec<_> = ids.iter().map(|&id| store.local_entry(id).unwrap().name.clone()).collect();
        assert_eq!(names, ["card", "DCIM"]);
        assert_eq!(store.local_path_of(ids[1]).as_deref(), Some("/media/card/DCIM"));
    }
}
