//! Các enum / struct trạng thái giao diện (không chứa dữ liệu Drive).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::UniformListScrollHandle;

use crate::data::NetError;
use crate::i18n::Key;
use crate::rows::Row;

/// Bố cục làm việc: 1 cột (mặc định) hoặc 2 cột (Drive + Máy tính).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LayoutMode {
    #[default]
    SingleColumn,
    DualColumn,
}

impl LayoutMode {
    pub fn toggled(self) -> Self {
        match self {
            Self::SingleColumn => Self::DualColumn,
            Self::DualColumn => Self::SingleColumn,
        }
    }

    pub fn is_dual(self) -> bool {
        matches!(self, Self::DualColumn)
    }
}

/// Các khu vực trên Drive (cột điều hướng bên trái).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum DriveArea {
    #[default]
    MyDrive,
    SharedWithMe,
    Starred,
    Trash,
    Storage,
}

impl DriveArea {
    pub const ALL: [DriveArea; 5] = [
        DriveArea::MyDrive,
        DriveArea::SharedWithMe,
        DriveArea::Starred,
        DriveArea::Trash,
        DriveArea::Storage,
    ];

    pub fn label_key(self) -> Key {
        match self {
            DriveArea::MyDrive => Key::NavMyDrive,
            DriveArea::SharedWithMe => Key::NavShared,
            DriveArea::Starred => Key::NavStarred,
            DriveArea::Trash => Key::NavTrash,
            DriveArea::Storage => Key::NavStorage,
        }
    }

    /// Cách sắp xếp mặc định khi vào khu vực.
    pub fn default_sort(self) -> SortSpec {
        match self {
            DriveArea::Storage => SortSpec {
                key: SortKey::Size,
                dir: SortDir::Desc,
            },
            DriveArea::Trash => SortSpec {
                key: SortKey::Modified,
                dir: SortDir::Desc,
            },
            _ => SortSpec::default(),
        }
    }
}

/// Trạng thái kết nối hiển thị bằng chấm ở góc phải thanh trạng thái.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Connection {
    Ready,
    /// Lý do mất kết nối (hiện trong tooltip).
    Lost(NetError),
}

/// Hai khung làm việc.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaneKind {
    Drive,
    Local,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    Name,
    Modified,
    Size,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SortSpec {
    pub key: SortKey,
    pub dir: SortDir,
}

impl Default for SortSpec {
    fn default() -> Self {
        Self {
            key: SortKey::Name,
            dir: SortDir::Asc,
        }
    }
}

impl SortSpec {
    /// Bấm tiêu đề cột: cùng cột => đảo chiều; cột mới => chiều mặc định của cột đó.
    pub fn after_click(self, key: SortKey) -> Self {
        if self.key == key {
            let dir = match self.dir {
                SortDir::Asc => SortDir::Desc,
                SortDir::Desc => SortDir::Asc,
            };
            Self { key, dir }
        } else {
            let dir = match key {
                SortKey::Name => SortDir::Asc,
                SortKey::Modified | SortKey::Size => SortDir::Desc,
            };
            Self { key, dir }
        }
    }
}

/// Vùng chọn, cách sắp xếp, vị trí cuộn và danh sách dòng đã dựng của một khung.
#[derive(Default)]
pub struct ListState {
    pub selected: HashSet<u32>,
    /// Mốc cho chọn dải bằng Shift.
    pub anchor: Option<u32>,
    /// Dòng đang được điều khiển bằng bàn phím.
    pub cursor: Option<u32>,
    pub sort: SortSpec,
    /// Nhấn chuột vào một dòng đang nằm trong vùng chọn nhiều dòng thì chưa thu vùng chọn ngay
    /// (còn phải kéo được cả nhóm). Nếu rốt cuộc chỉ là nhấp (không kéo) thì `row_click`
    /// mới thu vùng chọn về đúng dòng này.
    pub collapse_on_click: Option<u32>,
    /// Vị trí cuộn của danh sách ảo.
    pub scroll: UniformListScrollHandle,
    /// Các dòng đã lọc + sắp xếp ở lần dựng gần nhất (xem `PeaDriveApp::rows`).
    pub cache: RefCell<Option<(RowsKey, Rc<Vec<Row>>)>>,
    /// Ô tìm kiếm đang mở? Mặc định thu gọn thành icon kính lúp.
    pub search_open: bool,
}

/// Mọi thứ quyết định danh sách dòng của một khung: khóa đổi thì dựng lại danh sách.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowsKey {
    /// `MockData::revision`.
    pub revision: u64,
    /// Khu vực Drive, hoặc chỉ số ổ đĩa.
    pub source: usize,
    pub folder: Option<u32>,
    /// Khung Drive: lượt mở link (0 = không ở Chế độ Link). Khung Máy tính: đang xem danh sách ổ đĩa?
    pub mode: u64,
    pub owned_only: bool,
    pub sort: SortSpec,
    /// Chữ đang tìm (chữ thường).
    pub query: String,
}

/// Bốn thông số hiệu năng (Modal Cài đặt - Phần 7 sẽ cho sửa). Hàng đợi đã dùng `parallel_files`.
#[derive(Clone, Debug)]
pub struct AppSettings {
    /// Số luồng (worker) tải cho mỗi tệp.
    pub workers_per_file: u32,
    /// Kích thước mỗi khúc (chunk), MiB.
    pub chunk_mib: u32,
    /// Bộ đệm vòng (ring buffer) của mỗi tệp, MiB.
    pub ring_buffer_mib: u32,
    /// Số tệp truyền song song.
    pub parallel_files: u32,
    /// Tệp hết quota tải: copy vào Drive cá nhân rồi tải bản copy.
    pub copy_fallback: bool,
    /// Giữ bản copy đó lại sau khi tải xong.
    pub keep_copy: bool,
    /// So MD5 với Drive sau khi tải.
    pub verify_md5: bool,
    /// Mở app là tự chạy tiếp tác vụ dở, không hỏi.
    pub auto_resume: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            workers_per_file: 4,
            chunk_mib: 16,
            ring_buffer_mib: 64,
            parallel_files: 3,
            copy_fallback: true,
            keep_copy: false,
            verify_md5: false,
            auto_resume: false,
        }
    }
}

/// Định dạng có sẵn trong modal Smart Upload.
pub const VIDEO_KINDS: [&str; 4] = ["MP4", "MOV", "MXF", "AVI"];
pub const PHOTO_KINDS: [&str; 7] = ["ARW", "CR2", "CR3", "NEF", "DNG", "JPG", "PNG"];

/// Trạng thái cập nhật phiên bản.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UpdateState {
    UpToDate,
    /// Có bản mới (không bắt buộc): chỉ hiện banner, dùng tiếp được.
    Available(String),
    /// Bản đang dùng không còn được hỗ trợ: khóa toàn bộ thao tác tới khi cập nhật.
    Required(String),
}
