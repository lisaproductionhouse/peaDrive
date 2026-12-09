//! Icon dùng trong app, gom về một chỗ để đổi nhanh.
//!
//! * `IconName` (component): 101 icon mặc định của GPUI Kit.
//! * `Lucide` (`gpui_kit::assets::IconName`): toàn bộ catalog Lucide. Cần `AllAssets`
//!   đã đăng ký ở `main.rs` - nếu một icon hiện trống thì kiểm tra lại chỗ đó.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{Icon, IconName};

// Khu vực Drive
pub fn my_drive() -> Icon {
    Icon::new(IconName::Folder)
}
pub fn shared() -> Icon {
    Icon::new(Lucide::Users)
}
pub fn starred() -> Icon {
    Icon::new(IconName::Star)
}
pub fn trash() -> Icon {
    Icon::new(Lucide::Trash2)
}
pub fn storage() -> Icon {
    Icon::new(Lucide::Cloud)
}

// Thao tác tệp
pub fn new_folder() -> Icon {
    Icon::new(Lucide::FolderPlus)
}
pub fn upload() -> Icon {
    Icon::new(Lucide::Upload)
}
pub fn download() -> Icon {
    Icon::new(Lucide::Download)
}
pub fn share_link() -> Icon {
    Icon::new(Lucide::Link)
}
pub fn rename() -> Icon {
    Icon::new(Lucide::Pencil)
}

// Máy tính
pub fn drives() -> Icon {
    Icon::new(Lucide::HardDrive)
}
