//! Mô hình dữ liệu + dữ liệu giả lập.
//!
//! Khi nối Google Drive thật: giữ nguyên `models`, thay `mock` bằng lớp lấy dữ liệu thật
//! (hoặc map kết quả API sang các struct trong `models`). UI không cần đổi.

mod mock;
mod models;

pub use mock::{MockData, SimRng, START_DRIVE_PATH, START_LOCAL_PATH, START_LOCAL_VOLUME};
pub use models::{
    Direction, DriveItem, ItemKind, LinkSession, LocalEntry, NetError, Owner, SmartConfig, SmartDest, DestRoot,
    TaskStatus, TransferTask,
};
