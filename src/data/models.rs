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

    /// Đoán loại tệp từ phần mở rộng (không phân biệt hoa thường).
    pub fn from_ext(ext: &str) -> ItemKind {
        match ext.to_ascii_lowercase().as_str() {
            "mp4" | "mov" | "mxf" | "avi" | "mkv" | "mts" | "m4v" => ItemKind::Video,
            "arw" | "cr2" | "cr3" | "nef" | "dng" | "raf" | "orf" => ItemKind::RawPhoto,
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "tif" | "tiff" | "heic" => ItemKind::Image,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv" => {
                ItemKind::Document
            }
            "zip" | "rar" | "7z" | "tar" | "gz" => ItemKind::Archive,
            "wav" | "mp3" | "aac" | "flac" | "m4a" => ItemKind::Audio,
            _ => ItemKind::Other,
        }
    }
}

/// Phần mở rộng viết hoa của một tên tệp (`"clip.mp4"` -> `"MP4"`); rỗng nếu không có.
pub fn ext_of(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[i + 1..].to_uppercase(),
        _ => String::new(),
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
    /// Thư mục chứa mục này (`None` = ngoài cùng của cây).
    pub parent: Option<u32>,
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
    /// Chỉ số ổ đĩa trong `MockData::local_volumes`.
    pub volume: usize,
    /// Thư mục chứa (`None` = gốc của ổ đĩa).
    pub parent: Option<u32>,
    pub name: String,
    pub kind: ItemKind,
    pub ext: String,
    pub size: Option<u64>,
    pub modified: String,
    /// Có quyền ghi vào thư mục này không? (`false`: tải về đây sẽ hỏi chuyển sang thư mục của app).
    pub writable: bool,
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

/// Lỗi mạng (giả lập). Giao diện dịch sang ngôn ngữ đang chọn (xem `i18n::net_error`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetError {
    Timeout,
    Unreachable,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TaskStatus {
    Queued,
    Running,
    Paused,
    Done,
    /// Lý do lỗi.
    Failed(NetError),
    Canceled,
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
            // Tác vụ rỗng (thư mục trống, tệp 0 byte): xong là 100%.
            if self.status == TaskStatus::Done {
                1.0
            } else {
                0.0
            }
        } else {
            (self.done as f64 / self.total as f64) as f32
        }
    }
}

/// Một thư mục đang được Smart Upload theo dõi.
#[derive(Clone, Debug)]
pub struct SmartWatch {
    pub id: u32,
    /// Thư mục nguồn trên máy.
    pub path: String,
    /// Đuôi tệp được theo dõi, viết hoa (MP4, ARW...).
    pub kinds: Vec<String>,
    /// Thư mục Drive nhận tệp.
    pub dest: SmartDest,
    /// Email tài khoản đã bật theo dõi (các tác vụ tải lên dùng tài khoản này).
    pub account: String,
    pub running: bool,
    /// Số tệp mới đã phát hiện (và đưa vào hàng đợi).
    pub detected: u32,
    pub last_file: Option<String>,
    /// Giây kể từ lần phát hiện gần nhất.
    pub since_last: f32,
    /// MOCK: giây còn lại tới lần "phát hiện tệp mới" kế tiếp.
    pub next_in: f32,
}

/// Gốc của đường dẫn đích Smart Upload (để dịch tên gốc theo ngôn ngữ đang chọn).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DestRoot {
    #[default]
    MyDrive,
    Shared,
    /// Thư mục trong Link Drive: `names` bắt đầu bằng thư mục gốc của link.
    Link,
}

/// Thư mục Drive nhận tệp của Smart Upload. Mặc định: gốc "Drive của tôi".
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SmartDest {
    /// `None` = gốc "Drive của tôi".
    pub folder: Option<u32>,
    pub root: DestRoot,
    /// Tên các thư mục từ gốc tới đích (rỗng = chính gốc).
    pub names: Vec<String>,
}

/// Cấu hình người dùng chọn trong modal Smart Upload.
#[derive(Clone, Debug)]
pub struct SmartConfig {
    /// Thư mục nguồn (None = chưa chọn).
    pub source: Option<String>,
    /// Các đuôi tệp đã chọn (chuẩn hóa, viết hoa, không trùng).
    pub kinds: Vec<String>,
    /// Thư mục Drive nhận tệp.
    pub dest: SmartDest,
}

/// Link Drive đã nhận dạng được, chưa tải nội dung.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinkTarget {
    /// Link tới một thư mục (không phải một tệp)?
    pub is_folder: bool,
    /// Mã thư mục / tệp trong link.
    pub token: String,
    /// MOCK: link có `role=viewer` là link chỉ xem. Bản thật đọc quyền từ Drive API
    /// (`capabilities` của từng mục).
    pub view_only: bool,
}

/// Một link đã mở. Nội dung của link nằm ngay trong cây Drive, dưới thư mục `root`, nên tạo / đổi tên /
/// thùng rác / tải dùng chung đường code với "Drive của tôi"; được làm gì do `access` của từng mục quyết định.
#[derive(Clone, Debug)]
pub struct LinkSession {
    /// Thư mục gốc của link (thư mục ảo nếu link tới một tệp); tên của nó là gốc của breadcrumb.
    pub root: u32,
    /// Link tới một tệp thì không có chỗ để tạo / tải lên.
    pub is_folder: bool,
    /// Chuỗi id thư mục đang mở bên dưới `root` (rỗng = đang ở gốc).
    pub path: Vec<u32>,
}

/// Số tác vụ theo từng trạng thái (cho dòng tóm tắt và việc bật / tắt nút điều khiển chung).
#[derive(Clone, Copy, Debug, Default)]
pub struct QueueCounts {
    pub running: usize,
    pub queued: usize,
    pub paused: usize,
    pub failed: usize,
    pub done: usize,
    pub canceled: usize,
}
