//! Smart Upload: chọn định dạng và danh sách thư mục đang theo dõi.

use peadrive_core::engine::{SmartStarted, WatchInfo};

use crate::dialogs::{self, Dialog};
use crate::drive_pane::{DrivePane, Mode};
use peadrive_core::service::Location;

pub const TITLE: &str = "Smart Upload";
pub const SUBTITLE: &str = "Quét thư mục đã chọn và chỉ tải lên các định dạng bạn chọn";
pub const HINT_CUSTOM: &str = "Nhập đuôi file, cách nhau bằng dấu phẩy. Không cần dấu chấm.";
pub const HINT_SETTLE: &str = "File chỉ được tải lên khi lần sửa đổi cuối cách hiện tại ít nhất 2 phút, để không tải file đang render dở.";
pub const START: &str = "Bắt đầu tải lên";
pub const RUNNING_TITLE: &str = "Smart Upload đang chạy";
pub const RUNNING_SUBTITLE: &str = "Tự tải lên file mới sau khi file không bị sửa đổi trong 2 phút (render xong)";
pub const NOTHING_WATCHED: &str = "Chưa có thư mục nào đang được theo dõi";
pub const STOPPED: &str = "Đã dừng Smart Upload";
/// Danh sách đang theo dõi được làm mới mỗi 2 giây.
pub const REFRESH_SECS: u64 = 2;

/// (nhãn, các đuôi cách nhau bằng dấu phẩy). Thêm/bớt định dạng chỉ cần sửa bảng này.
pub const GROUPS: [(&str, &[(&str, &str)]); 2] = [
    ("Video", &[("MP4", "mp4"), ("MOV", "mov"), ("MXF", "mxf"), ("AVI", "avi")]),
    ("Ảnh", &[("ARW", "arw"), ("CR2", "cr2"), ("CR3", "cr3"), ("NEF", "nef"), ("DNG", "dng"), ("JPG/JPEG", "jpg,jpeg"), ("PNG", "png")]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupState {
    All,
    Some,
    None,
}

/// Ô chọn định dạng (mặc định chọn hết).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatPicker {
    checked: [Vec<bool>; 2],
    /// Đuôi tự nhập.
    pub custom: String,
}

impl Default for FormatPicker {
    fn default() -> Self {
        Self { checked: GROUPS.map(|(_, opts)| vec![true; opts.len()]), custom: String::new() }
    }
}

impl FormatPicker {
    pub fn is_checked(&self, group: usize, option: usize) -> bool {
        self.checked[group][option]
    }

    pub fn toggle(&mut self, group: usize, option: usize) {
        self.checked[group][option] ^= true;
    }

    /// Ô ở đầu nhóm: chọn hết ↔ bỏ hết.
    pub fn set_group(&mut self, group: usize, on: bool) {
        self.checked[group].fill(on);
    }

    pub fn group_state(&self, group: usize) -> GroupState {
        match self.checked[group].iter().filter(|c| **c).count() {
            0 => GroupState::None,
            n if n == self.checked[group].len() => GroupState::All,
            _ => GroupState::Some,
        }
    }

    /// Các đuôi sẽ gửi cho `Service::smart_start`; rỗng → nút Bắt đầu bị khoá.
    pub fn extensions(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let ticked = GROUPS.iter().enumerate().flat_map(|(g, (_, opts))| {
            opts.iter().enumerate().filter(move |(o, _)| self.checked[g][*o]).flat_map(|(_, (_, exts))| exts.split(',').map(str::to_string))
        });
        for e in ticked.chain(parse_custom(&self.custom)) {
            if !out.contains(&e) {
                out.push(e);
            }
        }
        out
    }
}

/// "*.MP4, .braw;r3d" → ["mp4", "braw", "r3d"].
pub fn parse_custom(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|s| s.strip_prefix('*').filter(|r| r.starts_with('.')).unwrap_or(s))
        .map(|s| s.strip_prefix('.').unwrap_or(s).to_string())
        .filter(|s| (1..=10).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
        .collect()
}

/// Kiểm tra trước khi mở hộp thoại Smart Upload.
pub fn can_open(connected: bool, drive: &DrivePane) -> Result<(), Dialog> {
    if !connected {
        Err(dialogs::not_connected_smart_upload())
    } else if drive.mode == Mode::Link {
        Err(dialogs::link_mode_upload())
    } else if drive.location != Location::My && drive.crumbs.is_empty() {
        Err(dialogs::no_drive_folder())
    } else {
        Ok(())
    }
}

/// Dòng đích trong hộp thoại: "Dự án › Cảnh quay (+2)".
pub fn target_line(drive: &DrivePane, dir_names: &[&str]) -> String {
    let more = if dir_names.len() > 1 { format!(" (+{})", dir_names.len() - 1) } else { String::new() };
    format!("{} › {}{more}", drive.destination_name(), dir_names.first().copied().unwrap_or(""))
}

pub fn started_message(r: &SmartStarted, dirs: usize) -> (String, bool) {
    if r.warnings.is_empty() {
        (format!("Đã gửi Smart Upload cho {dirs} thư mục"), false)
    } else {
        (r.warnings.join(" · "), true)
    }
}

pub fn stats_line(w: &WatchInfo) -> String {
    format!("Đã tải lên {} · Đã có trên Drive {} · Chờ ổn định {}", w.uploaded, w.skipped, w.waiting)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_formats() {
        let mut p = FormatPicker::default();
        assert_eq!(p.extensions().len(), 12);
        assert_eq!(p.group_state(0), GroupState::All);
        p.set_group(0, false);
        p.set_group(1, false);
        assert!(p.extensions().is_empty());
        p.toggle(1, 5); // JPG/JPEG
        assert_eq!(p.group_state(1), GroupState::Some);
        p.custom = "*.BRAW, .r3d;mp4 jpg toolongextension a.b".into();
        assert_eq!(p.extensions(), ["jpg", "jpeg", "braw", "r3d", "mp4"]);
    }
}
