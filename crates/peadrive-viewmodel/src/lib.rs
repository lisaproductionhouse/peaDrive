//! Logic giao diện của peaDrive, chuyển từ `app.js` / `bridge.js` của bản Tauri sang Rust thuần (không phụ thuộc GPUI):
//! giao diện chỉ vẽ và chuyển sự kiện vào đây. Chuỗi trả về là tiếng Việt; dịch bằng [`i18n::tr`].

pub mod about;
pub mod account;
pub mod actions;
pub mod dialogs;
pub mod donate;
pub mod drive_pane;
pub mod entry;
pub mod format;
pub mod i18n;
mod i18n_table;
pub mod import_list;
pub mod local_pane;
pub mod prefs;
pub mod selection;
pub mod settings_form;
pub mod smart;
pub mod sort;
pub mod transfers;
pub mod update_bar;
