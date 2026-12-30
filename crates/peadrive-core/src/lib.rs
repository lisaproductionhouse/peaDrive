//! peadrive-core: lõi của peaDrive.
//!
//! * `auth`    – OAuth 2.0 PKCE (trình duyệt hệ điều hành + loopback một lần) và lưu token trong keychain
//! * `drive`   – client Drive API v3, bóc link, phân loại lỗi quota
//! * `engine`  – chunked streaming: worker pool → ring buffer (SPSC) → disk writer, resume, hàng đợi
//! * `local`   – duyệt thư mục trên máy
//! * `service` – mặt cắt nghiệp vụ mà giao diện gọi (kiểu Rust)
//! * `backend` – runtime Tokio riêng để giao diện GPUI gọi `service`
//! * `paths`   – tên app, thư mục dữ liệu và nơi thường dùng

pub mod auth;
pub mod backend;
pub mod config;
pub mod drive;
pub mod engine;
pub mod error;
pub mod local;
pub mod paths;
pub mod service;
pub mod update;
pub mod util;

pub use error::{Error, Result};
