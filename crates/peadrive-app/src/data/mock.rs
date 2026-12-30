//! Dữ liệu giả lập. Toàn bộ UI chỉ đọc / ghi qua `MockData`.

use std::collections::{HashMap, HashSet};

use super::models::{
    Access, Account, Direction, DriveItem, ItemKind, LinkSession, LinkTarget, LocalEntry,
    LocalVolume, NetError, Owner, QueueCounts, SmartDest, SmartWatch, TaskStatus, TransferTask, ext_of,
};
use crate::state::DriveArea;

/// Vị trí ban đầu của hai khung (khớp với cây dữ liệu bên dưới).
pub const START_DRIVE_PATH: [u32; 2] = [100, 110];
pub const START_LOCAL_VOLUME: usize = 1;
pub const START_LOCAL_PATH: [u32; 2] = [2001, 2002];

/// "Bây giờ" của dữ liệu giả lập, dùng cho mục vừa tạo / vừa sửa.
const MOCK_NOW: &str = "2026-12-10 09:41";

/// Thư mục "Drone Library" được chèn thêm chừng này tệp để thử danh sách ảo với thư mục rất lớn.
const DRONE_LIBRARY: u32 = 112;
const DRONE_LIBRARY_FILES: u32 = 5_000;

/// "Cha" của thư mục gốc mọi link đã mở. Không phải id của mục nào, nên nội dung link không lẫn vào
/// "Drive của tôi" / "Được chia sẻ với tôi" mà vẫn dùng được mọi thao tác trên cây Drive.
const LINK_SPACE: u32 = u32::MAX;

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;
const GIB: u64 = 1024 * MIB;
const TIB: u64 = 1024 * GIB;

fn kib(v: f64) -> u64 {
    (v * KIB as f64) as u64
}
fn mib(v: f64) -> u64 {
    (v * MIB as f64) as u64
}
fn gib(v: f64) -> u64 {
    (v * GIB as f64) as u64
}
fn tib(v: f64) -> u64 {
    (v * TIB as f64) as u64
}

const LINH: (&str, &str) = ("Linh Tran", "linh.tran@studio.vn");
const NAM: (&str, &str) = ("Hoang Nam", "nam.hoang@studio.vn");
const QUANG: (&str, &str) = ("Quang Vu", "quang.vu@studio.vn");
const MAI: (&str, &str) = ("Mai Le", "mai.le@agency.com");

pub struct MockData {
    pub accounts: Vec<Account>,
    /// Chỉ số tài khoản đang dùng trong `accounts`.
    pub active: usize,
    /// Toàn bộ cây Drive CỦA TÀI KHOẢN ĐANG DÙNG (liên kết bằng `parent`);
    /// lọc theo khu vực bằng `items_for_area`. Dữ liệu các tài khoản khác nằm trong `stash`.
    pub drive_items: Vec<DriveItem>,
    /// Cây Drive của từng tài khoản; chỗ của tài khoản đang dùng để trống (dữ liệu đang ở `drive_items`).
    stash: Vec<Vec<DriveItem>>,
    /// Link đã mở trong phiên này và thư mục gốc của nó (nằm trong cây của tài khoản đã mở link).
    links: Vec<(LinkTarget, u32)>,
    pub local_volumes: Vec<LocalVolume>,
    /// Toàn bộ cây tệp cục bộ của mọi ổ đĩa (liên kết bằng `volume` + `parent`).
    pub local_entries: Vec<LocalEntry>,
    pub download_dir: String,
    /// Thư mục riêng của app (nơi lưu dự phòng khi thư mục đích không có quyền ghi).
    pub fallback_dir: String,
    pub tasks: Vec<TransferTask>,
    pub watches: Vec<SmartWatch>,
    next_id: u32,
    next_task_id: u32,
    /// Tăng mỗi khi cây Drive / máy tính đổi; giao diện dùng để biết lúc nào phải dựng lại danh sách.
    revision: u64,
}

// ── Hàm dựng nhanh ────────────────────────────────────────────────────────

fn dfolder(id: u32, parent: Option<u32>, name: &str, modified: &str) -> DriveItem {
    DriveItem {
        id,
        parent,
        name: name.to_string(),
        kind: ItemKind::Folder,
        ext: String::new(),
        size: None,
        modified: modified.to_string(),
        owner: Owner::Me,
        access: Access::Owner,
        starred: false,
        trashed: false,
    }
}

/// Loại tệp và phần mở rộng được suy ra từ tên.
fn dfile(id: u32, parent: Option<u32>, name: &str, size: u64, modified: &str) -> DriveItem {
    let ext = ext_of(name);
    DriveItem {
        id,
        parent,
        name: name.to_string(),
        kind: ItemKind::from_ext(&ext),
        ext,
        size: Some(size),
        modified: modified.to_string(),
        owner: Owner::Me,
        access: Access::Owner,
        starred: false,
        trashed: false,
    }
}

impl DriveItem {
    fn starred(mut self) -> Self {
        self.starred = true;
        self
    }

    fn trashed(mut self) -> Self {
        self.trashed = true;
        self
    }

    /// Mục của người khác chia sẻ cho mình, kèm quyền của mình.
    fn by(mut self, who: (&str, &str), access: Access) -> Self {
        self.owner = Owner::Other {
            name: who.0.to_string(),
            email: who.1.to_string(),
        };
        self.access = access;
        self
    }
}

fn lfolder(id: u32, volume: usize, parent: Option<u32>, name: &str, modified: &str) -> LocalEntry {
    LocalEntry {
        id,
        volume,
        parent,
        name: name.to_string(),
        kind: ItemKind::Folder,
        ext: String::new(),
        size: None,
        modified: modified.to_string(),
        writable: true,
    }
}

impl LocalEntry {
    /// Đánh dấu thư mục không có quyền ghi (ví dụ thư mục hệ thống, ổ chỉ-đọc).
    fn readonly(mut self) -> Self {
        self.writable = false;
        self
    }
}

fn lfile(
    id: u32,
    volume: usize,
    parent: Option<u32>,
    name: &str,
    size: u64,
    modified: &str,
) -> LocalEntry {
    let ext = ext_of(name);
    LocalEntry {
        id,
        volume,
        parent,
        name: name.to_string(),
        kind: ItemKind::from_ext(&ext),
        ext,
        size: Some(size),
        modified: modified.to_string(),
        writable: true,
    }
}

#[allow(clippy::too_many_arguments)]
fn task(
    id: u32,
    name: &str,
    direction: Direction,
    account: &str,
    total: u64,
    done: u64,
    speed: u64,
    status: TaskStatus,
) -> TransferTask {
    TransferTask {
        id,
        name: name.to_string(),
        direction,
        account: account.to_string(),
        total,
        done,
        speed,
        status,
    }
}

impl MockData {
    pub fn new() -> Self {
        let accounts = vec![
            Account {
                id: 1,
                name: "Pea Studio".to_string(),
                email: "pea.studio@gmail.com".to_string(),
                quota_used: gib(14.4),
                quota_total: gib(15.0),
            },
            Account {
                id: 2,
                name: "Minh Anh".to_string(),
                email: "minhanh.media@gmail.com".to_string(),
                quota_used: gib(6.2),
                quota_total: gib(15.0),
            },
            Account {
                id: 3,
                name: "Archive Team".to_string(),
                email: "archive.vn@gmail.com".to_string(),
                quota_used: gib(61.5),
                quota_total: gib(100.0),
            },
        ];

        let drive_items = vec![
            // ═══ Drive của tôi ═══════════════════════════════════════════
            dfolder(100, None, "Footage 2026", "2026-12-02 11:20"),
            dfolder(101, None, "Photos", "2026-11-18 20:05"),
            dfolder(102, None, "Client Deliveries", "2026-12-04 09:30"),
            dfolder(103, None, "Invoices", "2026-12-01 14:12"),
            dfile(104, None, "Roadmap 2027.pdf", mib(2.4), "2026-12-06 10:00"),
            dfile(105, None, "Contract_template.docx", mib(0.2), "2026-10-21 16:40"),
            // Footage 2026
            dfolder(110, Some(100), "Hanoi Shoot", "2026-12-04 22:48"),
            dfolder(111, Some(100), "Ha Long Shoot", "2026-10-12 18:30"),
            dfolder(112, Some(100), "Drone Library", "2026-11-30 21:35"),
            dfile(113, Some(100), "Footage index.xlsx", mib(0.3), "2026-12-02 11:20"),
            // Footage 2026 / Hanoi Shoot
            dfolder(1, Some(110), "Day 01 – Old Quarter", "2026-11-28 09:12"),
            dfolder(2, Some(110), "Day 02 – West Lake", "2026-11-29 18:40"),
            dfolder(3, Some(110), "Day 03 – Drone", "2026-11-30 21:05").starred(),
            dfolder(4, Some(110), "Exports", "2026-12-02 11:20"),
            dfile(5, Some(110), "A001_C003_1129.MXF", gib(8.7), "2026-11-29 19:02"),
            dfile(6, Some(110), "A001_C007_1129.MP4", gib(3.8), "2026-11-29 19:44").starred(),
            dfile(7, Some(110), "DJI_0193.MOV", gib(1.2), "2026-11-30 21:30"),
            dfile(8, Some(110), "DSC04512.ARW", mib(48.3), "2026-11-28 10:03"),
            dfile(9, Some(110), "IMG_9081.CR3", mib(31.7), "2026-11-28 10:41"),
            dfile(10, Some(110), "Cover_final.PNG", mib(5.2), "2026-12-01 16:15"),
            dfile(11, Some(110), "Shot list.docx", mib(0.4), "2026-11-27 08:00"),
            dfile(12, Some(110), "Budget 2026.xlsx", mib(1.1), "2026-12-03 13:33"),
            dfile(13, Some(110), "Voiceover_take3.wav", mib(118.0), "2026-12-02 10:10"),
            dfile(14, Some(110), "Project_backup.zip", gib(1.9), "2026-12-04 22:48"),
            // … / Day 01 – Old Quarter
            dfile(120, Some(1), "A001_C001_1128.MXF", gib(5.1), "2026-11-28 09:40"),
            dfile(121, Some(1), "A001_C002_1128.MXF", gib(4.4), "2026-11-28 11:15"),
            dfile(122, Some(1), "DSC04501.ARW", mib(47.9), "2026-11-28 09:58"),
            dfile(123, Some(1), "notes.txt", kib(3.0), "2026-11-28 18:20"),
            // … / Day 02 – West Lake
            dfile(124, Some(2), "B001_C001_1129.MP4", gib(2.7), "2026-11-29 08:30"),
            dfile(125, Some(2), "B001_C002_1129.MP4", gib(2.9), "2026-11-29 09:10"),
            // … / Day 03 – Drone
            dfile(126, Some(3), "DJI_0190.MOV", gib(1.1), "2026-11-30 20:40"),
            dfile(127, Some(3), "DJI_0191.MOV", gib(1.3), "2026-11-30 20:52"),
            dfile(128, Some(3), "DJI_0192.MOV", gib(0.9), "2026-11-30 21:01"),
            // … / Exports
            dfile(129, Some(4), "Teaser_v2.mp4", mib(420.0), "2026-12-02 10:50"),
            dfile(130, Some(4), "Teaser_v3.mp4", mib(436.0), "2026-12-02 11:20"),
            dfile(131, Some(4), "Poster.PNG", mib(8.0), "2026-12-02 11:05"),
            // Footage 2026 / Ha Long Shoot
            dfolder(140, Some(111), "Day 01", "2026-10-12 18:30"),
            dfolder(141, Some(111), "Day 02", "2026-10-13 18:10"),
            dfile(142, Some(111), "HL_A001.MXF", gib(6.2), "2026-10-12 17:55"),
            dfile(143, Some(140), "HL_0001.MP4", gib(1.6), "2026-10-12 10:05"),
            dfile(144, Some(140), "HL_0002.MP4", gib(1.8), "2026-10-12 10:42"),
            dfile(146, Some(141), "HL_0101.MP4", gib(2.1), "2026-10-13 09:15"),
            // Footage 2026 / Drone Library
            dfile(145, Some(112), "Sunrise_DJI_0301.MOV", gib(1.4), "2026-11-30 05:48"),
            // Photos
            dfolder(150, Some(101), "Wedding Hanoi", "2026-11-18 20:05"),
            dfolder(151, Some(101), "Portraits", "2026-11-02 15:22"),
            dfile(152, Some(101), "Contact sheet.pdf", mib(6.4), "2026-11-18 21:00"),
            dfile(153, Some(150), "IMG_3001.CR3", mib(29.0), "2026-11-16 14:03"),
            dfile(154, Some(150), "IMG_3002.CR3", mib(29.4), "2026-11-16 14:03"),
            dfile(155, Some(150), "IMG_3003.CR3", mib(28.8), "2026-11-16 14:04"),
            dfile(156, Some(150), "Selects.zip", mib(640.0), "2026-11-18 20:05"),
            dfile(157, Some(151), "Portrait_001.JPG", mib(7.9), "2026-11-02 15:22"),
            dfile(158, Some(151), "Portrait_002.JPG", mib(8.2), "2026-11-02 15:30"),
            // Client Deliveries
            dfolder(160, Some(102), "Acme Corp", "2026-12-04 09:30"),
            dfile(161, Some(102), "Delivery_checklist.xlsx", mib(0.1), "2026-12-03 17:12"),
            dfile(162, Some(160), "Acme_Brand_Film_v4.mp4", gib(1.8), "2026-12-04 09:30"),
            dfile(163, Some(160), "Invoice_0042.pdf", mib(0.3), "2026-12-04 09:35"),
            // Invoices
            dfile(164, Some(103), "Invoice_0041.pdf", mib(0.3), "2026-11-20 10:10"),
            dfile(165, Some(103), "Invoice_0042.pdf", mib(0.3), "2026-12-01 14:12"),
            dfile(166, Some(103), "Invoice_0043.pdf", mib(0.3), "2026-12-08 09:02"),
            // ═══ Được chia sẻ với tôi (chủ sở hữu khác) ═══════════════════
            dfolder(21, None, "Brand Guidelines", "2026-11-20 10:00")
                .by(LINH, Access::ViewOnly)
                .starred(),
            dfolder(170, Some(21), "Logo pack", "2026-11-20 10:00").by(LINH, Access::ViewOnly),
            dfile(171, Some(21), "Brand book.pdf", mib(14.2), "2026-11-19 16:30")
                .by(LINH, Access::ViewOnly),
            dfile(172, Some(21), "Colors.png", mib(0.8), "2026-11-19 16:41").by(LINH, Access::ViewOnly),
            dfile(173, Some(170), "logo_primary.png", mib(0.1), "2026-11-18 11:00")
                .by(LINH, Access::ViewOnly),
            dfile(174, Some(170), "logo_mono.png", mib(0.1), "2026-11-18 11:02")
                .by(LINH, Access::ViewOnly),
            dfile(22, None, "Episode 12 – shot list.docx", mib(0.6), "2026-12-05 09:20")
                .by(NAM, Access::Edit),
            dfile(23, None, "Moodboard.png", mib(12.4), "2026-12-01 15:00").by(LINH, Access::ViewOnly),
            dfolder(24, None, "Raw dump – Day 3", "2026-11-30 23:59").by(QUANG, Access::Edit),
            dfile(175, Some(24), "A002_C001.MXF", gib(6.6), "2026-11-30 22:10").by(QUANG, Access::Edit),
            dfile(176, Some(24), "A002_C002.MXF", gib(6.1), "2026-11-30 22:48").by(QUANG, Access::Edit),
            dfile(177, Some(24), "notes.txt", kib(2.0), "2026-11-30 23:59").by(QUANG, Access::Edit),
            dfile(25, None, "Sponsor_Deck.pdf", mib(8.9), "2026-11-18 17:45").by(MAI, Access::ViewOnly),
            // ═══ Thùng rác ════════════════════════════════════════════════
            dfile(31, Some(110), "old_render_v1.mp4", gib(2.4), "2026-10-30 12:00").trashed(),
            dfolder(32, None, "Untitled folder", "2026-10-12 08:30").trashed(),
            dfile(33, Some(100), "draft_v0.docx", mib(0.2), "2026-09-28 14:05").trashed(),
        ];

        let local_volumes = vec![
            LocalVolume {
                label: "System".to_string(),
                mount: "C:".to_string(),
                free: gib(112.0),
                total: gib(476.0),
            },
            LocalVolume {
                label: "Media".to_string(),
                mount: "D:".to_string(),
                free: tib(1.4),
                total: tib(3.6),
            },
            LocalVolume {
                label: "Backup".to_string(),
                mount: "E:".to_string(),
                free: gib(640.0),
                total: tib(2.0),
            },
        ];

        let local_entries = vec![
            // ═══ C: ═══════════════════════════════════════════════════════
            lfolder(1001, 0, None, "Users", "2026-01-10 09:00"),
            lfolder(1002, 0, Some(1001), "Pea", "2026-01-10 09:00"),
            lfolder(1003, 0, Some(1002), "Downloads", "2026-12-08 18:20"),
            lfolder(1004, 0, Some(1003), "peaDrive", "2026-12-08 18:20"),
            lfile(1005, 0, Some(1004), "Contract_template.docx", mib(0.2), "2026-12-08 18:21"),
            lfile(1006, 0, Some(1004), "Moodboard.png", mib(12.4), "2026-12-08 18:22"),
            lfolder(1010, 0, None, "Windows", "2026-11-05 07:12").readonly(),
            lfolder(1011, 0, None, "Program Files", "2026-10-01 12:00").readonly(),
            // ═══ D: ═══════════════════════════════════════════════════════
            lfolder(2001, 1, None, "Footage", "2026-12-06 19:30"),
            lfolder(2002, 1, Some(2001), "2026-12 Hanoi", "2026-12-06 19:30"),
            lfolder(2003, 1, Some(2001), "2026-11 Ha Long", "2026-11-14 20:10"),
            lfolder(2004, 1, None, "Camera", "2026-12-09 08:00"),
            lfolder(2005, 1, Some(2004), "Incoming", "2026-12-09 08:00"),
            lfolder(2006, 1, None, "Exports", "2026-12-02 11:20"),
            lfile(2007, 1, None, "readme.txt", kib(1.2), "2026-09-01 10:00"),
            // D: / Footage / 2026-12 Hanoi
            lfolder(2010, 1, Some(2002), "Day 04", "2026-12-05 08:00"),
            lfolder(2011, 1, Some(2002), "Day 05", "2026-12-06 08:00"),
            lfolder(2012, 1, Some(2002), "Exports", "2026-12-06 19:30"),
            lfile(2013, 1, Some(2002), "A002_C001_1205.MXF", gib(6.4), "2026-12-05 11:02"),
            lfile(2014, 1, Some(2002), "B002_C011.MP4", gib(2.2), "2026-12-05 15:48"),
            lfile(2015, 1, Some(2002), "IMG_2201.ARW", mib(51.0), "2026-12-05 09:14"),
            lfile(2016, 1, Some(2002), "IMG_2201.JPG", mib(9.8), "2026-12-05 09:14"),
            lfile(2017, 1, Some(2002), "thumbnail.PNG", mib(1.4), "2026-12-06 20:01"),
            lfile(2018, 1, Some(2002), "selects.txt", kib(2.0), "2026-12-06 20:15"),
            lfile(2019, 1, Some(2002), "notes.txt", kib(5.5), "2026-12-04 21:40"),
            lfile(2023, 1, Some(2010), "A003_C001_1206.MXF", gib(5.9), "2026-12-05 10:20"),
            lfile(2024, 1, Some(2010), "A003_C002_1206.MXF", gib(6.1), "2026-12-05 12:45"),
            lfile(2025, 1, Some(2012), "teaser_wip.mp4", mib(388.0), "2026-12-06 19:30"),
            // D: / Footage / 2026-11 Ha Long
            lfile(2020, 1, Some(2003), "HL_0001.MP4", gib(1.6), "2026-11-12 10:05"),
            lfile(2021, 1, Some(2003), "HL_0002.MP4", gib(1.8), "2026-11-12 10:42"),
            lfile(2022, 1, Some(2003), "HL_notes.txt", kib(4.0), "2026-11-14 20:10"),
            // D: / Camera / Incoming
            lfile(2026, 1, Some(2005), "CLIP0001.MP4", gib(1.2), "2026-12-09 08:00"),
            lfile(2027, 1, Some(2005), "CLIP0002.MP4", gib(1.3), "2026-12-09 08:07"),
            // ═══ E: ═══════════════════════════════════════════════════════
            lfolder(3001, 2, None, "Photos", "2026-12-01 18:00"),
            lfolder(3002, 2, Some(3001), "Cards", "2026-12-01 18:00"),
            lfile(3003, 2, Some(3002), "DSC05001.ARW", mib(50.2), "2026-12-01 17:30"),
            lfile(3004, 2, Some(3002), "DSC05002.ARW", mib(50.4), "2026-12-01 17:31"),
            lfile(3005, 2, Some(3002), "DSC05003.ARW", mib(49.9), "2026-12-01 17:31"),
            lfolder(3006, 2, None, "Archive 2025", "2026-01-05 12:00").readonly(),
            lfile(3007, 2, Some(3006), "client_deliveries_2025.zip", gib(12.0), "2026-01-05 12:00"),
        ];

        let tasks = vec![
            task(1, "A001_C007_1129.MP4", Direction::Upload, "pea.studio@gmail.com", gib(3.8), gib(2.1), mib(18.4), TaskStatus::Running),
            task(2, "A001_C003_1129.MXF", Direction::Download, "minhanh.media@gmail.com", gib(8.7), gib(1.2), mib(22.1), TaskStatus::Running),
            task(3, "DSC04512.ARW", Direction::Upload, "pea.studio@gmail.com", mib(48.3), 0, 0, TaskStatus::Queued),
            task(4, "Project_backup.zip", Direction::Download, "pea.studio@gmail.com", gib(1.9), gib(1.0), 0, TaskStatus::Paused),
            task(5, "Budget 2026.xlsx", Direction::Upload, "pea.studio@gmail.com", mib(1.1), mib(1.1), 0, TaskStatus::Done),
            task(6, "Voiceover_take3.wav", Direction::Upload, "archive.vn@gmail.com", mib(118.0), mib(42.0), 0, TaskStatus::Failed(NetError::Timeout)),
        ];

        // Bắt đầu chưa theo dõi thư mục nào; người dùng thêm bằng modal Smart Upload.
        let watches: Vec<SmartWatch> = Vec::new();

        let mut drive_items = drive_items;
        drive_items.extend(drone_library());
        let next_task_id = tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1;

        Self {
            accounts,
            active: 0,
            drive_items,
            stash: vec![Vec::new(), tree_minh(), tree_archive()],
            links: Vec::new(),
            local_volumes,
            local_entries,
            download_dir: "C:\\Users\\Pea\\Downloads\\peaDrive".to_string(),
            fallback_dir: "C:\\Users\\Pea\\Documents\\peaDrive".to_string(),
            tasks,
            watches,
            next_id: 10_000,
            next_task_id,
            revision: 0,
        }
    }

    // ── Tài khoản ─────────────────────────────────────────────────────────

    pub fn active_account(&self) -> &Account {
        &self.accounts[self.active]
    }

    /// Đổi tài khoản đang dùng: cất cây Drive hiện tại vào `stash`, lấy cây của tài khoản đích ra.
    pub fn switch_account(&mut self, to: usize) {
        if to == self.active || to >= self.accounts.len() {
            return;
        }
        let current = std::mem::take(&mut self.drive_items);
        self.stash[self.active] = current;
        self.drive_items = std::mem::take(&mut self.stash[to]);
        self.active = to;
        self.touch();
    }

    /// Thêm tài khoản mới (dữ liệu khởi đầu nhỏ). Trả về chỉ số của tài khoản vừa thêm.
    pub fn add_account(&mut self, email: &str) -> usize {
        let id = self.accounts.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        self.accounts.push(Account {
            id,
            name: name_from_email(email),
            email: email.to_string(),
            quota_used: mib(380.0),
            quota_total: gib(15.0),
        });
        self.stash.push(tree_starter());
        self.accounts.len() - 1
    }

    pub fn has_account(&self, email: &str) -> bool {
        self.accounts
            .iter()
            .any(|a| a.email.eq_ignore_ascii_case(email))
    }

    /// Gỡ một tài khoản (luôn giữ lại ít nhất một) cùng các tác vụ hàng đợi và thư mục theo dõi của nó.
    /// Gỡ đúng tài khoản đang dùng thì tự chuyển sang tài khoản kề. Trả về `false` nếu không gỡ được.
    pub fn remove_account(&mut self, index: usize) -> bool {
        if self.accounts.len() <= 1 || index >= self.accounts.len() {
            return false;
        }
        let email = self.accounts[index].email.clone();
        self.tasks.retain(|t| t.account != email);
        self.watches.retain(|w| w.account != email);

        if index == self.active {
            let next = if index == 0 { 1 } else { index - 1 };
            self.switch_account(next);
        }
        self.accounts.remove(index);
        self.stash.remove(index);
        if self.active > index {
            self.active -= 1;
        }
        self.touch();
        true
    }

    // ── Link Drive ────────────────────────────────────────────────────────

    /// Nhận dạng một link chia sẻ Drive. `None` nếu không phải link Drive hợp lệ.
    pub fn parse_link(url: &str) -> Option<LinkTarget> {
        parse_drive_link(url)
    }

    /// Tải nội dung của link vào cây Drive (giả lập) và trả về phiên xem. Mở lại một link đã mở thì
    /// dùng lại đúng nội dung đó, kể cả những thay đổi đã làm.
    pub fn mount_link(&mut self, target: &LinkTarget) -> LinkSession {
        // Mỗi tài khoản có cây riêng nên chỉ dùng lại khi gốc còn nằm trong cây đang dùng.
        let known = self
            .links
            .iter()
            .find(|(seen, root)| seen == target && self.drive_item(*root).is_some())
            .map(|(_, root)| *root);
        let root = known.unwrap_or_else(|| {
            // Id trong `mock_link_content` tính từ 0 (= gốc); dời sang dải id còn trống.
            let mut items = mock_link_content(target);
            let base = self.next_id;
            self.next_id = base + items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
            for item in &mut items {
                item.id += base;
                item.parent = Some(item.parent.map_or(LINK_SPACE, |parent| parent + base));
            }
            self.drive_items.extend(items);
            self.links.push((target.clone(), base));
            self.touch();
            base
        });
        LinkSession {
            root,
            is_folder: target.is_folder,
            path: Vec::new(),
        }
    }

    // ── Truy vấn ──────────────────────────────────────────────────────────

    /// Số phiên bản dữ liệu (đổi sau mỗi lần cây Drive / máy tính thay đổi).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn has_trash(&self) -> bool {
        self.drive_items.iter().any(|i| i.trashed)
    }

    /// Id của mọi mục nằm trong một thư mục đã vào thùng rác (ở bất kỳ cấp nào).
    /// Không tính chính mục được đánh dấu `trashed`, trừ khi cha của nó cũng đã vào thùng rác.
    pub fn buried_ids(&self) -> HashSet<u32> {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for item in &self.drive_items {
            if let Some(parent) = item.parent {
                children.entry(parent).or_default().push(item.id);
            }
        }
        let mut buried = HashSet::new();
        let mut stack = self.trashed_ids();
        while let Some(id) = stack.pop() {
            for child in children.get(&id).into_iter().flatten() {
                if buried.insert(*child) {
                    stack.push(*child);
                }
            }
        }
        buried
    }

    /// Số thư mục đầu của `path` còn mở được (chưa bị xóa, chưa vào thùng rác).
    pub fn live_path_len(&self, path: &[u32]) -> usize {
        path.iter()
            .take_while(|id| self.drive_item(**id).is_some_and(|item| !item.trashed))
            .count()
    }

    pub fn trashed_ids(&self) -> Vec<u32> {
        self.drive_items
            .iter()
            .filter(|i| i.trashed)
            .map(|i| i.id)
            .collect()
    }

    pub fn drive_item(&self, id: u32) -> Option<&DriveItem> {
        self.drive_items.iter().find(|i| i.id == id)
    }

    pub fn local_entry(&self, id: u32) -> Option<&LocalEntry> {
        self.local_entries.iter().find(|e| e.id == id)
    }

    /// Chuỗi id thư mục từ ngoài cùng tới `id` (gồm cả `id`).
    pub fn path_to(&self, id: u32) -> Vec<u32> {
        let mut path = Vec::new();
        let mut current = Some(id);
        while let Some(cid) = current {
            path.push(cid);
            if path.len() > 64 {
                break; // phòng dữ liệu bị vòng
            }
            current = self.drive_item(cid).and_then(|i| i.parent);
        }
        path.reverse();
        path
    }

    /// Các mục hiển thị cho một khu vực. `folder` là thư mục đang mở (None = gốc)
    /// và chỉ có nghĩa với "Drive của tôi" / "Được chia sẻ với tôi".
    pub fn items_for_area(&self, area: DriveArea, folder: Option<u32>) -> Vec<&DriveItem> {
        match area {
            DriveArea::MyDrive => self
                .drive_items
                .iter()
                .filter(|i| {
                    !i.trashed
                        && match folder {
                            Some(f) => i.parent == Some(f),
                            None => i.parent.is_none() && i.owner.is_me(),
                        }
                })
                .collect(),
            DriveArea::SharedWithMe => self
                .drive_items
                .iter()
                .filter(|i| {
                    !i.trashed
                        && match folder {
                            Some(f) => i.parent == Some(f),
                            None => i.parent.is_none() && !i.owner.is_me(),
                        }
                })
                .collect(),
            // Danh sách phẳng: bỏ cả những mục nằm trong một thư mục đã vào thùng rác.
            DriveArea::Starred => {
                let buried = self.buried_ids();
                self.drive_items
                    .iter()
                    .filter(|i| i.starred && !i.trashed && !buried.contains(&i.id))
                    .collect()
            }
            DriveArea::Trash => self.drive_items.iter().filter(|i| i.trashed).collect(),
            DriveArea::Storage => {
                let buried = self.buried_ids();
                self.drive_items
                    .iter()
                    .filter(|i| {
                        i.owner.is_me()
                            && !i.trashed
                            && !i.kind.is_folder()
                            && !buried.contains(&i.id)
                    })
                    .collect()
            }
        }
    }

    pub fn local_children(&self, volume: usize, parent: Option<u32>) -> Vec<&LocalEntry> {
        self.local_entries
            .iter()
            .filter(|e| e.volume == volume && e.parent == parent)
            .collect()
    }

    pub fn local_name_exists(
        &self,
        volume: usize,
        parent: Option<u32>,
        name: &str,
        exclude: Option<u32>,
    ) -> bool {
        let wanted = name.to_lowercase();
        self.local_entries.iter().any(|e| {
            e.volume == volume
                && e.parent == parent
                && Some(e.id) != exclude
                && e.name.to_lowercase() == wanted
        })
    }

    /// Tổng dung lượng các tệp bên trong một thư mục (đệ quy).
    pub fn folder_size(&self, id: u32) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            for item in self
                .drive_items
                .iter()
                .filter(|i| i.parent == Some(current) && !i.trashed)
            {
                match item.size {
                    Some(size) => total += size,
                    None => stack.push(item.id),
                }
            }
        }
        total
    }

    /// Tổng dung lượng các tệp bên trong một thư mục cục bộ (đệ quy).
    pub fn local_folder_size(&self, id: u32) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            for entry in self.local_entries.iter().filter(|e| e.parent == Some(current)) {
                match entry.size {
                    Some(size) => total += size,
                    None => stack.push(entry.id),
                }
            }
        }
        total
    }

    // ── Thao tác (chỉ đổi dữ liệu trong bộ nhớ) ───────────────────────────

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Thêm một tác vụ mới vào cuối hàng đợi (trạng thái chờ).
    pub fn enqueue(&mut self, name: String, direction: Direction, account: String, total: u64) {
        let id = self.next_task_id;
        self.next_task_id += 1;
        self.tasks.push(TransferTask {
            id,
            name,
            direction,
            account,
            total,
            done: 0,
            speed: 0,
            status: TaskStatus::Queued,
        });
    }

    pub fn create_drive_folder(&mut self, parent: Option<u32>, name: String) -> u32 {
        let id = self.alloc_id();
        self.drive_items.push(DriveItem {
            id,
            parent,
            name,
            kind: ItemKind::Folder,
            ext: String::new(),
            size: None,
            modified: MOCK_NOW.to_string(),
            owner: Owner::Me,
            access: Access::Owner,
            starred: false,
            trashed: false,
        });
        self.touch();
        id
    }

    pub fn rename_drive_item(&mut self, id: u32, name: String) {
        if let Some(item) = self.drive_items.iter_mut().find(|i| i.id == id) {
            if !item.kind.is_folder() {
                item.ext = ext_of(&name);
                item.kind = ItemKind::from_ext(&item.ext);
            }
            item.name = name;
            item.modified = MOCK_NOW.to_string();
        }
        self.touch();
    }

    /// Chuyển các mục vào thùng rác.
    pub fn trash_drive_items(&mut self, ids: &[u32]) {
        let ids: HashSet<u32> = ids.iter().copied().collect();
        for item in self.drive_items.iter_mut().filter(|i| ids.contains(&i.id)) {
            item.trashed = true;
        }
        self.touch();
    }

    /// Khôi phục khỏi thùng rác. Mục mà thư mục chứa (ở cấp nào đó) vẫn còn trong thùng rác được đưa về
    /// gốc, nếu không nó "khôi phục" xong lại chẳng thấy ở đâu. Trả về số mục phải đưa về gốc.
    pub fn restore_drive_items(&mut self, ids: &[u32]) -> usize {
        let restoring: HashSet<u32> = ids.iter().copied().collect();
        for item in self.drive_items.iter_mut().filter(|i| restoring.contains(&i.id)) {
            item.trashed = false;
        }

        let tree: HashMap<u32, (Option<u32>, bool)> = self
            .drive_items
            .iter()
            .map(|i| (i.id, (i.parent, i.trashed)))
            .collect();
        // Đi ngược lên: gặp một mục cùng được khôi phục trước thì để nguyên (mục đó tự lo vị trí,
        // nhờ vậy thư mục và nội dung không bị tách rời); gặp mục còn trong thùng rác thì phải dời.
        let stranded = |id: u32| {
            let mut parent = tree.get(&id).and_then(|node| node.0);
            for _ in 0..tree.len() {
                let Some(current) = parent else { break };
                if restoring.contains(&current) {
                    break;
                }
                match tree.get(&current) {
                    Some((_, true)) => return true,
                    Some((next, false)) => parent = *next,
                    None => break,
                }
            }
            false
        };
        let moving: HashSet<u32> = restoring.iter().copied().filter(|id| stranded(*id)).collect();
        for item in self.drive_items.iter_mut().filter(|i| moving.contains(&i.id)) {
            item.parent = None;
        }
        self.touch();
        moving.len()
    }

    /// Xóa vĩnh viễn các mục và toàn bộ mục con của chúng.
    pub fn delete_drive_items(&mut self, ids: &[u32]) {
        let mut doomed: HashSet<u32> = ids.iter().copied().collect();
        loop {
            let before = doomed.len();
            for item in &self.drive_items {
                if let Some(parent) = item.parent
                    && doomed.contains(&parent)
                {
                    doomed.insert(item.id);
                }
            }
            if doomed.len() == before {
                break;
            }
        }
        self.drive_items.retain(|i| !doomed.contains(&i.id));
        self.touch();
    }

    pub fn create_local_folder(&mut self, volume: usize, parent: Option<u32>, name: String) -> u32 {
        let id = self.alloc_id();
        self.local_entries.push(LocalEntry {
            id,
            volume,
            parent,
            name,
            kind: ItemKind::Folder,
            ext: String::new(),
            size: None,
            modified: MOCK_NOW.to_string(),
            writable: true,
        });
        self.touch();
        id
    }

    pub fn rename_local_entry(&mut self, id: u32, name: String) {
        if let Some(entry) = self.local_entries.iter_mut().find(|e| e.id == id) {
            if !entry.kind.is_folder() {
                entry.ext = ext_of(&name);
                entry.kind = ItemKind::from_ext(&entry.ext);
            }
            entry.name = name;
            entry.modified = MOCK_NOW.to_string();
        }
        self.touch();
    }

    // ── Smart Upload ──────────────────────────────────────────────────────

    /// Mọi thư mục có quyền sửa trong "Drive của tôi" (`mine`) hoặc "Được chia sẻ với tôi", xếp theo cây
    /// (tên A→Z ở mỗi cấp). Mỗi phần tử: (id, tên các thư mục từ gốc tới nó).
    pub fn writable_folders(&self, mine: bool) -> Vec<(u32, Vec<String>)> {
        let mut children: HashMap<Option<u32>, Vec<&DriveItem>> = HashMap::new();
        for item in self
            .drive_items
            .iter()
            .filter(|i| i.kind.is_folder() && !i.trashed)
        {
            children.entry(item.parent).or_default().push(item);
        }
        // Ngăn xếp lấy từ cuối nên sắp xếp ngược để ra đúng thứ tự A→Z.
        for list in children.values_mut() {
            list.sort_by_cached_key(|item| std::cmp::Reverse(item.name.to_lowercase()));
        }
        let mut stack: Vec<(&DriveItem, Vec<String>)> = children
            .get(&None)
            .into_iter()
            .flatten()
            .filter(|item| item.owner.is_me() == mine)
            .map(|item| (*item, vec![item.name.clone()]))
            .collect();
        let mut folders = Vec::new();
        while let Some((folder, names)) = stack.pop() {
            for child in children.get(&Some(folder.id)).into_iter().flatten() {
                let mut path = names.clone();
                path.push(child.name.clone());
                stack.push((*child, path));
            }
            if folder.access.can_modify() {
                folders.push((folder.id, names));
            }
        }
        folders
    }

    pub fn watch_count(&self) -> usize {
        self.watches.len()
    }

    /// Thêm một thư mục theo dõi. `false` nếu thư mục đó đã được theo dõi.
    pub fn add_watch(&mut self, path: String, kinds: Vec<String>, dest: SmartDest) -> bool {
        if self
            .watches
            .iter()
            .any(|w| w.path.eq_ignore_ascii_case(&path))
        {
            return false;
        }
        let id = self.watches.iter().map(|w| w.id).max().unwrap_or(0) + 1;
        let account = self.active_account().email.clone();
        self.watches.push(SmartWatch {
            id,
            path,
            kinds,
            dest,
            account,
            running: true,
            detected: 0,
            last_file: None,
            since_last: 0.0,
            next_in: 4.0,
        });
        true
    }

    /// Dừng theo dõi một thư mục (các tác vụ đã đưa vào hàng đợi vẫn giữ nguyên).
    pub fn stop_watch(&mut self, id: u32) {
        self.watches.retain(|w| w.id != id);
    }

    pub fn stop_all_watches(&mut self) {
        self.watches.clear();
    }

    /// MOCK: thỉnh thoảng "phát hiện" một tệp mới (đuôi lấy trong số đã chọn) và đưa vào hàng đợi
    /// dưới dạng tác vụ tải lên. Bản thật: theo dõi hệ thống tệp (hoặc quét định kỳ), chỉ lấy tệp xuất
    /// hiện sau khi bắt đầu theo dõi và đã ghi xong. Trả về `true` nếu có thay đổi.
    pub fn tick_smart_upload(&mut self, dt: f32, rng: &mut SimRng) -> bool {
        let mut found: Vec<(String, String, u64)> = Vec::new();

        for w in self.watches.iter_mut().filter(|w| w.running) {
            w.since_last += dt;
            w.next_in -= dt;
            if w.next_in > 0.0 || w.kinds.is_empty() {
                continue;
            }
            w.next_in = 6.0 + rng.next_f32() * 9.0;

            let pick = ((rng.next_f32() * w.kinds.len() as f32) as usize).min(w.kinds.len() - 1);
            let ext = w.kinds[pick].clone();
            w.detected += 1;
            let (prefix, size) = match ItemKind::from_ext(&ext) {
                ItemKind::Video => ("CLIP", mib(200.0 + rng.next_f32() as f64 * 1800.0)),
                ItemKind::RawPhoto | ItemKind::Image => {
                    ("IMG_", mib(8.0 + rng.next_f32() as f64 * 52.0))
                }
                _ => ("FILE", mib(1.0 + rng.next_f32() as f64 * 49.0)),
            };
            let name = format!("{prefix}{:04}.{ext}", w.detected);
            w.last_file = Some(name.clone());
            w.since_last = 0.0;
            found.push((name, w.account.clone(), size));
        }
        let changed = !found.is_empty();
        for (name, account, size) in found {
            self.enqueue(name, Direction::Upload, account, size);
        }
        changed
    }

    // ── Hàng đợi ──────────────────────────────────────────────────────────

    pub fn active_task_count(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Running)
            .count()
    }

    /// Số tác vụ chưa kết thúc (không tính Hoàn tất / Đã hủy) - hiện trên nút "Hàng đợi".
    pub fn pending_count(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| !matches!(t.status, TaskStatus::Done | TaskStatus::Canceled))
            .count()
    }

    pub fn queue_counts(&self) -> QueueCounts {
        let mut c = QueueCounts::default();
        for t in &self.tasks {
            match t.status {
                TaskStatus::Running => c.running += 1,
                TaskStatus::Queued => c.queued += 1,
                TaskStatus::Paused => c.paused += 1,
                TaskStatus::Failed(_) => c.failed += 1,
                TaskStatus::Done => c.done += 1,
                TaskStatus::Canceled => c.canceled += 1,
            }
        }
        c
    }

    /// (tốc độ tải xuống, tốc độ tải lên) tổng, byte/giây.
    pub fn speeds(&self) -> (u64, u64) {
        let mut down = 0u64;
        let mut up = 0u64;
        for t in &self.tasks {
            if t.status == TaskStatus::Running {
                match t.direction {
                    Direction::Download => down += t.speed,
                    Direction::Upload => up += t.speed,
                }
            }
        }
        (down, up)
    }

    fn task_mut(&mut self, id: u32) -> Option<&mut TransferTask> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    /// Tạm dừng một tác vụ đang chạy / đang chờ.
    pub fn pause_task(&mut self, id: u32) {
        if let Some(t) = self.task_mut(id)
            && matches!(t.status, TaskStatus::Running | TaskStatus::Queued)
        {
            t.status = TaskStatus::Paused;
            t.speed = 0;
        }
    }

    /// Tiếp tục: quay lại hàng chờ (bộ xếp lịch sẽ cho chạy khi còn chỗ).
    pub fn resume_task(&mut self, id: u32) {
        if let Some(t) = self.task_mut(id)
            && t.status == TaskStatus::Paused
        {
            t.status = TaskStatus::Queued;
        }
    }

    /// Thử lại: tác vụ lỗi làm tiếp từ chỗ dừng; tác vụ đã hủy làm lại từ đầu.
    pub fn retry_task(&mut self, id: u32) {
        if let Some(t) = self.task_mut(id) {
            match t.status {
                TaskStatus::Failed(_) => t.status = TaskStatus::Queued,
                TaskStatus::Canceled => {
                    t.done = 0;
                    t.status = TaskStatus::Queued;
                }
                _ => {}
            }
        }
    }

    pub fn cancel_task(&mut self, id: u32) {
        if let Some(t) = self.task_mut(id)
            && !matches!(t.status, TaskStatus::Done | TaskStatus::Canceled)
        {
            t.status = TaskStatus::Canceled;
            t.speed = 0;
        }
    }

    pub fn pause_all(&mut self) {
        for t in &mut self.tasks {
            if matches!(t.status, TaskStatus::Running | TaskStatus::Queued) {
                t.status = TaskStatus::Paused;
                t.speed = 0;
            }
        }
    }

    pub fn resume_all(&mut self) {
        for t in &mut self.tasks {
            if t.status == TaskStatus::Paused {
                t.status = TaskStatus::Queued;
            }
        }
    }

    /// Dọn các tác vụ đã xong (Hoàn tất / Đã hủy). Trả về số tác vụ đã dọn.
    pub fn clear_finished(&mut self) -> usize {
        let before = self.tasks.len();
        self.tasks
            .retain(|t| !matches!(t.status, TaskStatus::Done | TaskStatus::Canceled));
        before - self.tasks.len()
    }

    /// Bước mô phỏng tiến trình (MOCK - bản thật nhận tiến độ từ bộ truyền tải):
    /// tăng `done` của các tác vụ đang chạy theo tốc độ dao động, đánh dấu hoàn tất, rồi cho các tác vụ
    /// đang chờ chạy nếu còn chỗ (tối đa `max_parallel`). Mất kết nối (`online == false`) thì mọi thứ đứng
    /// yên. Trả về `true` nếu có gì thay đổi.
    pub fn tick_transfers(
        &mut self,
        dt: f32,
        max_parallel: usize,
        online: bool,
        rng: &mut SimRng,
    ) -> bool {
        let mut changed = false;
        if !online {
            for t in self
                .tasks
                .iter_mut()
                .filter(|t| t.status == TaskStatus::Running && t.speed > 0)
            {
                t.speed = 0;
                changed = true;
            }
            return changed;
        }

        // Vừa giảm "số tệp song song" trong Cài đặt: trả phần dư về hàng chờ, giữ nguyên tiến độ.
        for t in self
            .tasks
            .iter_mut()
            .filter(|t| t.status == TaskStatus::Running)
            .skip(max_parallel)
        {
            t.status = TaskStatus::Queued;
            t.speed = 0;
            changed = true;
        }

        for t in self
            .tasks
            .iter_mut()
            .filter(|t| t.status == TaskStatus::Running)
        {
            let target = (6.0 + rng.next_f32() * 30.0) * MIB as f32; // 6..36 MiB/s
            let current = t.speed as f32;
            let speed = if current <= 0.0 {
                target
            } else {
                current * 0.7 + target * 0.3
            };
            t.speed = speed as u64;
            t.done = (t.done + (speed * dt) as u64).min(t.total);
            if t.done >= t.total {
                t.status = TaskStatus::Done;
                t.speed = 0;
            }
            changed = true;
        }

        let mut running = self
            .tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Running)
            .count();
        for t in self.tasks.iter_mut() {
            if running >= max_parallel {
                break;
            }
            if t.status == TaskStatus::Queued {
                if t.done >= t.total {
                    t.status = TaskStatus::Done; // tác vụ rỗng (thư mục trống...) xong ngay
                } else {
                    t.status = TaskStatus::Running;
                    t.speed = ((6.0 + rng.next_f32() * 30.0) * MIB as f32) as u64;
                    running += 1;
                }
                changed = true;
            }
        }
        changed
    }
}

// ── Thư mục rất lớn ───────────────────────────────────────────────────────

/// Đoạn phim / ảnh drone sinh tự động cho "Drone Library" (cố định giữa các lần chạy).
fn drone_library() -> Vec<DriveItem> {
    let mut rng = SimRng::new(0x5EA_D20E);
    (0..DRONE_LIBRARY_FILES)
        .map(|n| {
            let (ext, size) = match n % 5 {
                0 | 1 => ("MP4", mib(6.0 + rng.next_f32() as f64 * 24.0)),
                2 | 3 => ("JPG", mib(4.0 + rng.next_f32() as f64 * 5.0)),
                _ => ("DNG", mib(22.0 + rng.next_f32() as f64 * 4.0)),
            };
            let modified = format!(
                "2026-{:02}-{:02} {:02}:{:02}",
                1 + n * 10 / DRONE_LIBRARY_FILES,
                1 + n % 28,
                6 + n % 12,
                (n * 7) % 60,
            );
            let name = format!("DJI_{:04}.{ext}", 1_000 + n);
            dfile(100_001 + n, Some(DRONE_LIBRARY), &name, size, &modified)
        })
        .collect()
}

// ── Dữ liệu của các tài khoản khác ────────────────────────────────────────

/// "pea.studio@gmail.com" -> "Pea Studio".
fn name_from_email(email: &str) -> String {
    let local = email.split('@').next().unwrap_or(email);
    local
        .split(['.', '_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Tài khoản "Minh Anh".
fn tree_minh() -> Vec<DriveItem> {
    vec![
        dfolder(1, None, "Wedding 2026", "2026-11-22 20:10"),
        dfolder(11, Some(1), "Ceremony", "2026-11-22 20:10"),
        dfile(111, Some(11), "CER_0001.MP4", gib(1.9), "2026-11-21 10:05"),
        dfile(112, Some(11), "CER_0002.MP4", gib(2.1), "2026-11-21 10:41"),
        dfolder(12, Some(1), "Reception", "2026-11-22 19:00"),
        dfile(121, Some(12), "REC_0001.MP4", gib(1.4), "2026-11-21 18:20"),
        dfile(13, Some(1), "Contract_Hoa-Binh.pdf", mib(1.2), "2026-10-02 09:00"),
        dfolder(2, None, "Receipts", "2026-12-01 08:15"),
        dfile(21, Some(2), "Receipt_Nov.pdf", mib(0.2), "2026-11-30 17:30"),
        dfile(22, Some(2), "Receipt_Dec.pdf", mib(0.2), "2026-12-01 08:15"),
        dfolder(3, None, "Photos Hanoi", "2026-10-18 16:40"),
        dfile(31, Some(3), "IMG_0101.JPG", mib(6.2), "2026-10-18 16:40"),
        dfile(32, Some(3), "IMG_0102.JPG", mib(6.0), "2026-10-18 16:41"),
        dfile(33, Some(3), "IMG_0103.JPG", mib(6.4), "2026-10-18 16:42"),
        dfile(4, None, "Budget_2026.xlsx", mib(0.9), "2026-12-05 11:00"),
        dfile(5, None, "Show_reel_v7.mp4", gib(2.2), "2026-12-07 22:30").starred(),
        dfolder(6, None, "Client brief", "2026-12-03 10:00").by(LINH, Access::ViewOnly),
        dfile(61, Some(6), "brief_v2.docx", mib(0.5), "2026-12-03 10:00").by(LINH, Access::ViewOnly),
        dfile(7, None, "old_cut.mp4", gib(1.1), "2026-09-14 12:00").trashed(),
    ]
}

/// Tài khoản "Archive Team": toàn tệp nén lớn.
fn tree_archive() -> Vec<DriveItem> {
    vec![
        dfolder(1, None, "Archive 2019", "2026-01-12 09:00"),
        dfile(11, Some(1), "projects_2019.zip", gib(6.8), "2026-01-12 09:00"),
        dfile(12, Some(1), "raw_dump_2019.zip", gib(11.2), "2026-01-12 09:30"),
        dfolder(2, None, "Archive 2020", "2026-01-12 10:00"),
        dfile(21, Some(2), "projects_2020.zip", gib(9.4), "2026-01-12 10:00"),
        dfolder(3, None, "Archive 2021", "2026-01-13 09:00"),
        dfile(31, Some(3), "projects_2021.zip", gib(12.5), "2026-01-13 09:00"),
        dfile(32, Some(3), "masters_2021.mxf", gib(8.1), "2026-01-13 09:40"),
        dfile(4, None, "Index.xlsx", mib(2.0), "2026-12-02 16:00"),
        dfile(5, None, "README.txt", kib(1.0), "2026-01-12 08:50"),
        dfolder(6, None, "Partner assets", "2026-11-11 14:20").by(MAI, Access::Edit),
        dfile(61, Some(6), "logo_pack.zip", mib(120.0), "2026-11-11 14:20").by(MAI, Access::Edit),
    ]
}

/// Dữ liệu khởi đầu của tài khoản vừa thêm.
fn tree_starter() -> Vec<DriveItem> {
    vec![
        dfolder(1, None, "My first folder", MOCK_NOW),
        dfile(2, None, "Getting started.pdf", mib(0.4), MOCK_NOW),
        dfolder(3, None, "Photos", MOCK_NOW),
        dfile(4, Some(3), "welcome.jpg", mib(2.1), MOCK_NOW),
    ]
}

// ── Link chia sẻ (giả lập) ────────────────────────────────────────────────

/// Nhận dạng link Drive. Hỗ trợ `.../folders/<id>`, `.../file/d/<id>/...` và `...?id=<id>`;
/// thêm `role=viewer` (hoặc `role=reader`) để giả lập link chỉ xem.
fn parse_drive_link(url: &str) -> Option<LinkTarget> {
    let url = url.trim();
    let lower = url.to_lowercase();
    if !(lower.contains("drive.google.com") || lower.contains("docs.google.com")) {
        return None;
    }
    let (is_folder, rest) = if let Some(pos) = url.find("/folders/") {
        (true, &url[pos + "/folders/".len()..])
    } else if let Some(pos) = url.find("/d/") {
        (false, &url[pos + "/d/".len()..])
    } else {
        let pos = url.find("id=")?;
        (false, &url[pos + "id=".len()..])
    };
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    (token.len() >= 6).then(|| LinkTarget {
        is_folder,
        token,
        view_only: lower.contains("role=viewer") || lower.contains("role=reader"),
    })
}

/// Nội dung giả lập của một link: thư mục có vài thư mục con + tệp, hoặc một tệp đơn.
/// Id tính từ 0 (gốc); `mount_link` dời sang id thật.
fn mock_link_content(target: &LinkTarget) -> Vec<DriveItem> {
    let short: String = target.token.chars().take(6).collect();
    let access = if target.view_only {
        Access::ViewOnly
    } else {
        Access::Edit
    };
    let by = |item: DriveItem| item.by(("Link owner", "owner@example.com"), access);
    let folder = |id, parent, name: &str, modified| by(dfolder(id, parent, name, modified));
    let file = |id, parent, name, size, modified| by(dfile(id, Some(parent), name, size, modified));

    if !target.is_folder {
        let name = "Interview_Final_v3.mp4";
        return vec![
            folder(0, None, &format!("{name} · {short}"), "2026-12-04 18:20"),
            file(1, 0, name, gib(2.4), "2026-12-04 18:20"),
        ];
    }
    vec![
        folder(0, None, &format!("Shared folder · {short}"), "2026-12-01 09:45"),
        folder(1, Some(0), "Raw", "2026-11-30 22:10"),
        folder(2, Some(0), "Selects", "2026-12-01 09:30"),
        file(3, 0, "Brief.pdf", mib(3.1), "2026-11-28 10:00"),
        file(4, 0, "Reference_cut.mp4", gib(1.3), "2026-12-01 09:45"),
        file(5, 0, "Notes.txt", kib(2.0), "2026-11-28 10:05"),
        file(11, 1, "A001_C001.MXF", gib(5.2), "2026-11-30 21:40"),
        file(12, 1, "A001_C002.MXF", gib(4.8), "2026-11-30 22:00"),
        file(13, 1, "A001_C003.MXF", gib(5.0), "2026-11-30 22:10"),
        file(21, 2, "select_01.MOV", gib(1.2), "2026-12-01 09:10"),
        file(22, 2, "select_02.MOV", gib(0.9), "2026-12-01 09:30"),
    ]
}

/// Bộ sinh số giả ngẫu nhiên nhỏ (xorshift64) cho phần mô phỏng, khỏi phải thêm crate `rand`.
pub struct SimRng(u64);

impl SimRng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// Số thực trong [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        ((x >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(items: Vec<&DriveItem>) -> Vec<u32> {
        items.iter().map(|i| i.id).collect()
    }

    #[test]
    fn flat_views_hide_what_sits_in_a_trashed_folder() {
        let mut data = MockData::new();
        assert!(ids(data.items_for_area(DriveArea::Starred, None)).contains(&6));
        let before = data.revision();
        data.trash_drive_items(&[100]);
        assert_ne!(data.revision(), before);
        // Mục 6 (gắn sao) nằm sâu trong thư mục 100 vừa bỏ vào thùng rác.
        assert!(!ids(data.items_for_area(DriveArea::Starred, None)).contains(&6));
        assert!(!ids(data.items_for_area(DriveArea::Storage, None)).contains(&6));
        assert_eq!(data.live_path_len(&START_DRIVE_PATH), 0);
    }

    #[test]
    fn restoring_out_of_a_trashed_folder_moves_the_item_to_the_top() {
        let mut data = MockData::new();
        data.trash_drive_items(&[110, 5]);
        assert_eq!(data.restore_drive_items(&[5]), 1);
        assert_eq!(data.drive_item(5).unwrap().parent, None);

        // Khôi phục cùng lúc cả thư mục lẫn mục bên trong thì giữ nguyên cấu trúc.
        let mut data = MockData::new();
        data.trash_drive_items(&[110, 5]);
        assert_eq!(data.restore_drive_items(&[5, 110]), 0);
        assert_eq!(data.drive_item(5).unwrap().parent, Some(110));
    }

    #[test]
    fn writable_folders_lists_live_editable_folders_with_their_paths() {
        let data = MockData::new();
        let mine = data.writable_folders(true);
        let current = START_DRIVE_PATH[START_DRIVE_PATH.len() - 1];
        let (_, names) = mine.iter().find(|(id, _)| *id == current).unwrap();
        assert_eq!(names.len(), START_DRIVE_PATH.len());
        for (id, _) in mine.iter().chain(data.writable_folders(false).iter()) {
            let item = data.drive_item(*id).unwrap();
            assert!(item.kind.is_folder() && !item.trashed && item.access.can_modify());
        }
    }

    #[test]
    fn removing_an_account_drops_its_watches_and_tasks() {
        let mut data = MockData::new();
        let email = data.active_account().email.clone();
        assert!(data.add_watch("D:/Cam".into(), vec!["MP4".into()], SmartDest::default()));
        assert!(data.remove_account(0));
        assert_eq!(data.watch_count(), 0);
        assert!(data.tasks.iter().all(|t| t.account != email));
    }

    #[test]
    fn transfers_respect_the_limit_and_stand_still_offline() {
        let mut data = MockData::new();
        let mut rng = SimRng::new(7);
        data.tick_transfers(0.25, 1, true, &mut rng);
        let running = |data: &MockData| {
            data.tasks
                .iter()
                .filter(|t| t.status == TaskStatus::Running)
                .count()
        };
        assert_eq!(running(&data), 1);

        let done: Vec<u64> = data.tasks.iter().map(|t| t.done).collect();
        assert!(data.tick_transfers(0.25, 1, false, &mut rng));
        assert_eq!(data.tasks.iter().map(|t| t.done).collect::<Vec<_>>(), done);
        assert!(data.tasks.iter().all(|t| t.speed == 0));
        // Không còn gì thay đổi thì không yêu cầu vẽ lại.
        assert!(!data.tick_transfers(0.25, 1, false, &mut rng));
    }

    #[test]
    fn link_content_is_an_ordinary_folder_kept_out_of_my_drive() {
        let mut data = MockData::new();
        let target =
            MockData::parse_link("https://drive.google.com/drive/folders/1AbCdEfGh?usp=sharing")
                .unwrap();
        assert!(target.is_folder && !target.view_only);
        let link = data.mount_link(&target);
        assert!(!data.items_for_area(DriveArea::MyDrive, Some(link.root)).is_empty());
        for area in [DriveArea::MyDrive, DriveArea::SharedWithMe, DriveArea::Storage] {
            assert!(!ids(data.items_for_area(area, None)).contains(&(link.root + 3)));
        }

        // Mở lại cùng link: dùng lại nội dung, giữ thay đổi.
        let made = data.create_drive_folder(Some(link.root), "Mới".into());
        let again = data.mount_link(&target);
        assert_eq!(again.root, link.root);
        assert!(ids(data.items_for_area(DriveArea::MyDrive, Some(again.root))).contains(&made));
    }

    #[test]
    fn viewer_links_give_no_write_access() {
        let target = MockData::parse_link(
            "https://drive.google.com/file/d/1AbCdEfGh/view?usp=sharing&role=viewer",
        )
        .unwrap();
        assert!(target.view_only && !target.is_folder);
        let mut data = MockData::new();
        let link = data.mount_link(&target);
        let items = data.items_for_area(DriveArea::MyDrive, Some(link.root));
        assert_eq!(items.len(), 1);
        assert!(!items[0].access.can_modify());
        assert_eq!(MockData::parse_link("https://example.com/folders/1AbCdEfGh"), None);
    }

    #[test]
    fn task_ids_are_never_reused() {
        let mut data = MockData::new();
        data.enqueue("a".into(), Direction::Upload, "x@y.z".into(), 1);
        let first = data.tasks.last().unwrap().id;
        data.cancel_task(first);
        data.clear_finished();
        data.enqueue("b".into(), Direction::Upload, "x@y.z".into(), 1);
        assert!(data.tasks.last().unwrap().id > first);
    }
}
