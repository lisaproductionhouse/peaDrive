//! Các enum trạng thái giao diện (không chứa dữ liệu Drive).

use gpui_kit::component::IconName;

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

    pub fn icon(self) -> IconName {
        match self {
            DriveArea::MyDrive => IconName::Folder,
            DriveArea::SharedWithMe => IconName::CircleUser,
            DriveArea::Starred => IconName::Star,
            DriveArea::Trash => IconName::Delete,
            DriveArea::Storage => IconName::Inbox,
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
