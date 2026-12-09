//! Các struct dữ liệu dùng chung cho toàn bộ giao diện.

/// Loại mục - quyết định màu/nhãn badge trong danh sách.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Folder,
    Video,
    RawPhoto,
    Image,
    Document,
    Archive,
    Audio,
    Other,
}

impl ItemKind {
    pub fn is_folder(self) -> bool {
        matches!(self, ItemKind::Folder)
    }
}

/// Chủ sở hữu của một mục trên Drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    Me,
    Other { name: String, email: String },
}

impl Owner {
    pub fn is_me(&self) -> bool {
        matches!(self, Owner::Me)
    }
}

/// Quyền của tài khoản hiện tại trên mục đó.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    Owner,
    Edit,
    ViewOnly,
}

impl Access {
    /// Được phép sửa / xóa / chia sẻ?
    pub fn can_modify(self) -> bool {
        !matches!(self, Access::ViewOnly)
    }
}

/// Một tệp hoặc thư mục trên Google Drive.
#[derive(Clone, Debug)]
pub struct DriveItem {
    pub id: u32,
    pub name: String,
    pub kind: ItemKind,
    /// Phần mở rộng (viết hoa), rỗng với thư mục.
    pub ext: String,
    /// `None` với thư mục.
    pub size: Option<u64>,
    /// Dạng `YYYY-MM-DD HH:MM` (sắp xếp theo chuỗi vẫn đúng thứ tự thời gian).
    pub modified: String,
    pub owner: Owner,
    pub access: Access,
    pub starred: bool,
    pub trashed: bool,
}

/// Một tệp hoặc thư mục trên máy tính.
#[derive(Clone, Debug)]
pub struct LocalEntry {
    pub id: u32,
    pub name: String,
    pub kind: ItemKind,
    pub ext: String,
    pub size: Option<u64>,
    pub modified: String,
}

/// Một ổ đĩa trên máy tính (kèm dung lượng trống).
#[derive(Clone, Debug)]
pub struct LocalVolume {
    pub label: String,
    pub mount: String,
    pub free: u64,
    pub total: u64,
}

/// Tài khoản Google đã lưu.
#[derive(Clone, Debug)]
pub struct Account {
    pub id: u32,
    pub name: String,
    pub email: String,
    pub quota_used: u64,
    pub quota_total: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Upload,
    Download,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TaskStatus {
    Queued,
    Running,
    Paused,
    Done,
    /// Lý do lỗi.
    Failed(String),
}

/// Một tác vụ trong hàng đợi truyền tải.
#[derive(Clone, Debug)]
pub struct TransferTask {
    pub id: u32,
    pub name: String,
    pub direction: Direction,
    /// Email tài khoản thực hiện.
    pub account: String,
    pub total: u64,
    pub done: u64,
    /// Byte / giây.
    pub speed: u64,
    pub status: TaskStatus,
}

impl TransferTask {
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.done as f64 / self.total as f64) as f32
        }
    }
}

/// Một thư mục đang được Smart Upload theo dõi.
#[derive(Clone, Debug)]
pub struct SmartWatch {
    pub path: String,
    pub kinds: Vec<String>,
    pub running: bool,
}
