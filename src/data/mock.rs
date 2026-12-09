//! Dữ liệu giả lập. Toàn bộ UI chỉ đọc qua `MockData`.

use super::models::{
    Access, Account, Direction, DriveItem, ItemKind, LocalEntry, LocalVolume, Owner, SmartWatch,
    TaskStatus, TransferTask,
};
use crate::state::DriveArea;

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

pub struct MockData {
    pub accounts: Vec<Account>,
    /// Mọi mục Drive của tài khoản (lọc theo khu vực bằng `items_for_area`).
    pub drive_items: Vec<DriveItem>,
    /// Thư mục đang mở trong "Drive của tôi" (không gồm gốc).
    pub drive_path: Vec<String>,
    pub local_entries: Vec<LocalEntry>,
    pub local_path: Vec<String>,
    pub local_volumes: Vec<LocalVolume>,
    pub download_dir: String,
    pub tasks: Vec<TransferTask>,
    pub watches: Vec<SmartWatch>,
}

// ── Hàm dựng nhanh ────────────────────────────────────────────────────────

fn mine(
    id: u32,
    name: &str,
    kind: ItemKind,
    ext: &str,
    size: Option<u64>,
    modified: &str,
) -> DriveItem {
    DriveItem {
        id,
        name: name.to_string(),
        kind,
        ext: ext.to_string(),
        size,
        modified: modified.to_string(),
        owner: Owner::Me,
        access: Access::Owner,
        starred: false,
        trashed: false,
    }
}

fn shared(
    id: u32,
    name: &str,
    kind: ItemKind,
    ext: &str,
    size: Option<u64>,
    modified: &str,
    owner: (&str, &str),
    access: Access,
) -> DriveItem {
    DriveItem {
        owner: Owner::Other {
            name: owner.0.to_string(),
            email: owner.1.to_string(),
        },
        access,
        ..mine(id, name, kind, ext, size, modified)
    }
}

fn local(
    id: u32,
    name: &str,
    kind: ItemKind,
    ext: &str,
    size: Option<u64>,
    modified: &str,
) -> LocalEntry {
    LocalEntry {
        id,
        name: name.to_string(),
        kind,
        ext: ext.to_string(),
        size,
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
            // ── Của tôi ──────────────────────────────────────────────
            mine(1, "Day 01 – Old Quarter", ItemKind::Folder, "", None, "2026-11-28 09:12"),
            mine(2, "Day 02 – Ha Long Bay", ItemKind::Folder, "", None, "2026-11-29 18:40"),
            DriveItem {
                starred: true,
                ..mine(3, "Day 03 – Drone", ItemKind::Folder, "", None, "2026-11-30 21:05")
            },
            mine(4, "Exports", ItemKind::Folder, "", None, "2026-12-02 11:20"),
            mine(5, "A001_C003_1129.MXF", ItemKind::Video, "MXF", Some(gib(8.7)), "2026-11-29 19:02"),
            DriveItem {
                starred: true,
                ..mine(6, "A001_C007_1129.MP4", ItemKind::Video, "MP4", Some(gib(3.8)), "2026-11-29 19:44")
            },
            mine(7, "DJI_0193.MOV", ItemKind::Video, "MOV", Some(gib(1.2)), "2026-11-30 21:30"),
            mine(8, "DSC04512.ARW", ItemKind::RawPhoto, "ARW", Some(mib(48.3)), "2026-11-28 10:03"),
            mine(9, "IMG_9081.CR3", ItemKind::RawPhoto, "CR3", Some(mib(31.7)), "2026-11-28 10:41"),
            mine(10, "Cover_final.PNG", ItemKind::Image, "PNG", Some(mib(5.2)), "2026-12-01 16:15"),
            mine(11, "Shot list.docx", ItemKind::Document, "DOCX", Some(mib(0.4)), "2026-11-27 08:00"),
            mine(12, "Budget 2026.xlsx", ItemKind::Document, "XLSX", Some(mib(1.1)), "2026-12-03 13:33"),
            mine(13, "Voiceover_take3.wav", ItemKind::Audio, "WAV", Some(mib(118.0)), "2026-12-02 10:10"),
            mine(14, "Project_backup.zip", ItemKind::Archive, "ZIP", Some(gib(1.9)), "2026-12-04 22:48"),
            // ── Được chia sẻ với tôi (chủ sở hữu khác) ───────────────
            DriveItem {
                starred: true,
                ..shared(
                    21,
                    "Brand Guidelines",
                    ItemKind::Folder,
                    "",
                    None,
                    "2026-11-20 10:00",
                    ("Linh Tran", "linh.tran@studio.vn"),
                    Access::ViewOnly,
                )
            },
            shared(
                22,
                "Episode 12 – shot list.docx",
                ItemKind::Document,
                "DOCX",
                Some(mib(0.6)),
                "2026-12-05 09:20",
                ("Hoang Nam", "nam.hoang@studio.vn"),
                Access::Edit,
            ),
            shared(
                23,
                "Moodboard.png",
                ItemKind::Image,
                "PNG",
                Some(mib(12.4)),
                "2026-12-01 15:00",
                ("Linh Tran", "linh.tran@studio.vn"),
                Access::ViewOnly,
            ),
            shared(
                24,
                "Raw dump – Day 3",
                ItemKind::Folder,
                "",
                None,
                "2026-11-30 23:59",
                ("Quang Vu", "quang.vu@studio.vn"),
                Access::Edit,
            ),
            shared(
                25,
                "Sponsor_Deck.pdf",
                ItemKind::Document,
                "PDF",
                Some(mib(8.9)),
                "2026-11-18 17:45",
                ("Mai Le", "mai.le@agency.com"),
                Access::ViewOnly,
            ),
            // ── Thùng rác ────────────────────────────────────────────
            DriveItem {
                trashed: true,
                ..mine(31, "old_render_v1.mp4", ItemKind::Video, "MP4", Some(gib(2.4)), "2026-10-30 12:00")
            },
            DriveItem {
                trashed: true,
                ..mine(32, "Untitled folder", ItemKind::Folder, "", None, "2026-10-12 08:30")
            },
            DriveItem {
                trashed: true,
                ..mine(33, "draft_v0.docx", ItemKind::Document, "DOCX", Some(mib(0.2)), "2026-09-28 14:05")
            },
        ];

        let local_entries = vec![
            local(1, "Day 04", ItemKind::Folder, "", None, "2026-12-05 08:00"),
            local(2, "Day 05", ItemKind::Folder, "", None, "2026-12-06 08:00"),
            local(3, "Exports", ItemKind::Folder, "", None, "2026-12-06 19:30"),
            local(4, "A002_C001_1205.MXF", ItemKind::Video, "MXF", Some(gib(6.4)), "2026-12-05 11:02"),
            local(5, "B002_C011.MP4", ItemKind::Video, "MP4", Some(gib(2.2)), "2026-12-05 15:48"),
            local(6, "IMG_2201.ARW", ItemKind::RawPhoto, "ARW", Some(mib(51.0)), "2026-12-05 09:14"),
            local(7, "IMG_2201.JPG", ItemKind::Image, "JPG", Some(mib(9.8)), "2026-12-05 09:14"),
            local(8, "thumbnail.PNG", ItemKind::Image, "PNG", Some(mib(1.4)), "2026-12-06 20:01"),
            local(9, "selects.txt", ItemKind::Document, "TXT", Some(kib(2.0)), "2026-12-06 20:15"),
            local(10, "notes.txt", ItemKind::Document, "TXT", Some(kib(5.5)), "2026-12-04 21:40"),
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
            drive_path: vec!["Footage 2026".to_string(), "Hanoi Shoot".to_string()],
            local_entries,
            local_path: vec![
                "D:".to_string(),
                "Footage".to_string(),
                "2026-12 Hanoi".to_string(),
            ],
            local_volumes,
            download_dir: "C:\\Users\\Pea\\Downloads\\peaDrive".to_string(),
            tasks,
            watches,
        }
    }

    /// Các mục hiển thị cho từng khu vực Drive.
    pub fn items_for_area(&self, area: DriveArea) -> Vec<&DriveItem> {
        match area {
            DriveArea::MyDrive => self
                .drive_items
                .iter()
                .filter(|i| i.owner.is_me() && !i.trashed)
                .collect(),
            DriveArea::SharedWithMe => self
                .drive_items
                .iter()
                .filter(|i| !i.owner.is_me() && !i.trashed)
                .collect(),
            DriveArea::Starred => self
                .drive_items
                .iter()
                .filter(|i| i.starred && !i.trashed)
                .collect(),
            DriveArea::Trash => self.drive_items.iter().filter(|i| i.trashed).collect(),
            DriveArea::Storage => {
                // Tệp lớn nhất mà tài khoản sở hữu, giảm dần theo dung lượng.
                let mut files: Vec<&DriveItem> = self
                    .drive_items
                    .iter()
                    .filter(|i| i.owner.is_me() && !i.trashed && !i.kind.is_folder())
                    .collect();
                files.sort_by(|a, b| b.size.cmp(&a.size));
                files
            }
        }
    }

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
