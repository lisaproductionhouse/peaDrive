//! Icon dùng trong app, gom về một chỗ để đổi nhanh.
//!
//! * `IconName` (component): bộ icon mặc định của GPUI Kit (`gpui_kit::assets::Assets`).
//! * `Lucide` (`gpui_kit::assets::IconName`): icon ngoài bộ mặc định. Khai báo trong `lucide_icons!`
//!   là được nhúng tự động (xem `crate::assets`), không cần nhúng cả catalog như `AllAssets`.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{Icon, IconName};

/// Mỗi dòng sinh một hàm dựng icon và đưa icon đó vào danh sách được nhúng vào tệp chạy.
macro_rules! lucide_icons {
    ($($name:ident => $variant:ident),* $(,)?) => {
        $(pub fn $name() -> Icon {
            Icon::new(Lucide::$variant)
        })*

        gpui_kit::assets::icon_assets!(pub LucideAssets, [$($variant),*]);

        #[cfg(test)]
        pub const LUCIDE: &[Lucide] = &[$(Lucide::$variant),*];
    };
}

lucide_icons! {
    // Khu vực Drive
    shared => Users,
    trash => Trash,
    storage => Cloud,
    // Thao tác tệp
    new_folder => FolderPlus,
    upload => Upload,
    upload_folder => FolderUp,
    download => Download,
    share_link => Link,
    rename => Pencil,
    restore => RotateCcw,
    // Máy tính
    drives => HardDrive,
    search => Search,
    // Chế độ Link
    lock => Lock,
    paste => ClipboardPaste,
    // Hàng đợi
    transfers => ArrowDownUp,
    pause => Pause,
    play => Play,
    retry => RotateCw,
    eraser => Eraser,
    // Smart Upload
    smart => Zap,
    // Khác
    keyboard => Keyboard,
    coffee => Coffee,
    offline => WifiOff,
    no_results => SearchX,
    select_all => ListChecks,
}

pub fn link_mode() -> Icon {
    share_link()
}

pub fn my_drive() -> Icon {
    Icon::new(IconName::Folder)
}
pub fn starred() -> Icon {
    Icon::new(IconName::Star)
}
pub fn open() -> Icon {
    Icon::new(IconName::FolderOpen)
}
pub fn delete_forever() -> Icon {
    Icon::new(IconName::CircleX)
}
pub fn owned_only() -> Icon {
    Icon::new(IconName::CircleUser)
}
pub fn invert() -> Icon {
    Icon::new(IconName::Replace)
}
pub fn import_list() -> Icon {
    Icon::new(IconName::File)
}
pub fn copy() -> Icon {
    Icon::new(IconName::Copy)
}
