//! Dữ liệu giả lập. Toàn bộ UI chỉ đọc / ghi qua `MockData`.

use std::collections::HashSet;

use super::models::{
    Access, Account, Direction, DriveItem, ItemKind, LocalEntry, LocalVolume, Owner, SmartWatch,
    TaskStatus, TransferTask, ext_of,
};
use crate::state::DriveArea;

/// Vị trí ban đầu của hai khung (khớp với cây dữ liệu bên dưới).
pub const START_DRIVE_PATH: [u32; 2] = [100, 110];
pub const START_LOCAL_VOLUME: usize = 1;
pub const START_LOCAL_PATH: [u32; 2] = [2001, 2002];

/// "Bây giờ" của dữ liệu giả lập, dùng cho mục vừa tạo / vừa sửa.
const MOCK_NOW: &str = "2026-12-10 09:41";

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
    /// Toàn bộ cây Drive (liên kết bằng `parent`); lọc theo khu vực bằng `items_for_area`.
    pub drive_items: Vec<DriveItem>,
    pub local_volumes: Vec<LocalVolume>,
    /// Toàn bộ cây tệp cục bộ của mọi ổ đĩa (liên kết bằng `volume` + `parent`).
    pub local_entries: Vec<LocalEntry>,
    pub download_dir: String,
    pub tasks: Vec<TransferTask>,
    pub watches: Vec<SmartWatch>,
    next_id: u32,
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
            lfolder(1010, 0, None, "Windows", "2026-11-05 07:12"),
            lfolder(1011, 0, None, "Program Files", "2026-10-01 12:00"),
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
            lfolder(3006, 2, None, "Archive 2025", "2026-01-05 12:00"),
            lfile(3007, 2, Some(3006), "client_deliveries_2025.zip", gib(12.0), "2026-01-05 12:00"),
        ];

        let tasks = vec![
            task(1, "A001_C007_1129.MP4", Direction::Upload, "pea.studio@gmail.com", gib(3.8), gib(2.1), mib(18.4), TaskStatus::Running),
            task(2, "A001_C003_1129.MXF", Direction::Download, "minhanh.media@gmail.com", gib(8.7), gib(1.2), mib(22.1), TaskStatus::Running),
            task(3, "DSC04512.ARW", Direction::Upload, "pea.studio@gmail.com", mib(48.3), 0, 0, TaskStatus::Queued),
            task(4, "Project_backup.zip", Direction::Download, "pea.studio@gmail.com", gib(1.9), gib(1.0), 0, TaskStatus::Paused),
            task(5, "Budget 2026.xlsx", Direction::Upload, "pea.studio@gmail.com", mib(1.1), mib(1.1), 0, TaskStatus::Done),
            task(6, "Voiceover_take3.wav", Direction::Upload, "archive.vn@gmail.com", mib(118.0), mib(42.0), 0, TaskStatus::Failed("Network timeout".to_string())),
        ];

        let watches = vec![
            SmartWatch {
                path: "D:\\Camera\\Incoming".to_string(),
                kinds: vec!["MP4".to_string(), "MOV".to_string()],
                running: true,
            },
            SmartWatch {
                path: "E:\\Photos\\Cards".to_string(),
                kinds: vec!["ARW".to_string(), "CR3".to_string(), "JPG".to_string()],
                running: true,
            },
        ];

        Self {
            accounts,
            drive_items,
            local_volumes,
            local_entries,
            download_dir: "C:\\Users\\Pea\\Downloads\\peaDrive".to_string(),
            tasks,
            watches,
            next_id: 10_000,
        }
    }

    // ── Truy vấn ──────────────────────────────────────────────────────────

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
            DriveArea::Starred => self
                .drive_items
                .iter()
                .filter(|i| i.starred && !i.trashed)
                .collect(),
            DriveArea::Trash => self.drive_items.iter().filter(|i| i.trashed).collect(),
            DriveArea::Storage => self
                .drive_items
                .iter()
                .filter(|i| i.owner.is_me() && !i.trashed && !i.kind.is_folder())
                .collect(),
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

    pub fn next_task_id(&self) -> u32 {
        self.tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1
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
    }

    pub fn set_trashed(&mut self, ids: &[u32], trashed: bool) {
        for item in self.drive_items.iter_mut().filter(|i| ids.contains(&i.id)) {
            item.trashed = trashed;
        }
    }

    /// Xóa vĩnh viễn các mục và toàn bộ mục con của chúng.
    pub fn delete_drive_items(&mut self, ids: &[u32]) {
        let mut doomed: HashSet<u32> = ids.iter().copied().collect();
        loop {
            let before = doomed.len();
            for item in &self.drive_items {
                if let Some(parent) = item.parent {
                    if doomed.contains(&parent) {
                        doomed.insert(item.id);
                    }
                }
            }
            if doomed.len() == before {
                break;
            }
        }
        self.drive_items.retain(|i| !doomed.contains(&i.id));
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
        });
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
    }

    // ── Hàng đợi ──────────────────────────────────────────────────────────

    pub fn active_task_count(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Running)
            .count()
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
}
