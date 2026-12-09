//! Mô hình dữ liệu + dữ liệu giả lập.
//!
//! Khi nối Google Drive thật: giữ nguyên `models`, thay `mock` bằng lớp lấy dữ liệu thật
//! (hoặc map kết quả API sang các struct trong `models`). UI không cần đổi.

mod mock;
mod models;

pub use mock::MockData;
pub use models::{
    Access, Account, Direction, DriveItem, ItemKind, LocalEntry, LocalVolume, Owner, SmartWatch,
    TaskStatus, TransferTask,
};
