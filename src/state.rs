//! Các enum / struct trạng thái giao diện (không chứa dữ liệu Drive).

use std::collections::HashSet;

use crate::i18n::Key;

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
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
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

    /// Khu vực có cây thư mục để đi vào / quay ra (các khu vực còn lại là danh sách phẳng).
    pub fn is_browsable(self) -> bool {
        matches!(self, DriveArea::MyDrive | DriveArea::SharedWithMe)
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
    Lost(String),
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

/// Vùng chọn + cách sắp xếp của một khung.
#[derive(Default)]
pub struct ListState {
    pub selected: HashSet<u32>,
    /// Mốc cho chọn dải bằng Shift.
    pub anchor: Option<u32>,
    pub sort: SortSpec,
    /// Nhấn chuột vào một dòng đang nằm trong vùng chọn nhiều dòng thì chưa thu vùng chọn ngay
    /// (còn phải kéo được cả nhóm). Nếu rốt cuộc chỉ là nhấp (không kéo) thì `row_click`
    /// mới thu vùng chọn về đúng dòng này.
    pub collapse_on_click: Option<u32>,
}

/// Bốn thông số hiệu năng (Modal Cài đặt - Phần 7 sẽ cho sửa). Hàng đợi đã dùng `parallel_files`.
#[derive(Clone, Debug)]
pub struct AppSettings {
    /// Số luồng (worker) tải cho mỗi tệp.
    pub workers_per_file: u32,
    /// Kích thước mỗi khúc (chunk), MiB.
    pub chunk_mib: u32,
    /// Bộ đệm vòng (ring buffer), MiB.
    pub ring_buffer_mib: u32,
    /// Số tệp truyền song song.
    pub parallel_files: u32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            workers_per_file: 4,
            chunk_mib: 16,
            ring_buffer_mib: 64,
            parallel_files: 3,
        }
    }
}

/// Định dạng có sẵn trong modal Smart Upload.
pub const VIDEO_KINDS: [&str; 4] = ["MP4", "MOV", "MXF", "AVI"];
pub const PHOTO_KINDS: [&str; 7] = ["ARW", "CR2", "CR3", "NEF", "DNG", "JPG", "PNG"];

/// Phiên bản giả lập "mới nhất" dùng để thử banner cập nhật / màn hình khóa.
pub const MOCK_NEW_VERSION: &str = "0.1.0";

/// Trạng thái cập nhật phiên bản.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UpdateState {
    UpToDate,
    /// Có bản mới (không bắt buộc): chỉ hiện banner, dùng tiếp được.
    Available(String),
    /// Bản đang dùng không còn được hỗ trợ: khóa toàn bộ thao tác tới khi cập nhật.
    Required(String),
}
