//! Một dòng của khung "Máy của tôi" hoặc "Google Drive", nhìn theo cùng một cách.

use peadrive_core::local::LocalItem;
use peadrive_core::service::DriveEntry;

use crate::format;

pub trait Row {
    /// Khoá dùng cho vùng chọn: đường dẫn (máy) hoặc ID (Drive).
    fn key(&self) -> &str;
    fn name(&self) -> &str;
    fn is_dir(&self) -> bool;
    fn size(&self) -> u64;
    /// RFC 3339; rỗng nếu không có.
    fn modified(&self) -> &str;
    /// Ổ đĩa / lối tắt ở trang "Máy tính": không phải file thật (không chọn hàng loạt, không kéo, không tải).
    fn is_place(&self) -> bool {
        false
    }
}

impl Row for DriveEntry {
    fn key(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn is_dir(&self) -> bool {
        self.is_dir
    }
    fn size(&self) -> u64 {
        self.size
    }
    fn modified(&self) -> &str {
        self.modified_time.as_deref().unwrap_or("")
    }
}

impl Row for LocalItem {
    fn key(&self) -> &str {
        &self.path
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn is_dir(&self) -> bool {
        self.is_dir
    }
    fn size(&self) -> u64 {
        self.size
    }
    fn modified(&self) -> &str {
        &self.mod_time
    }
    fn is_place(&self) -> bool {
        self.kind.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    HardDrive,
    Folder,
    GoogleDoc,
    Image,
    Video,
    Archive,
    Pdf,
    Document,
    File,
}

fn icon_for(name: &str, is_dir: bool) -> Icon {
    if is_dir {
        return Icon::Folder;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "tif" | "tiff" | "jfif" | "raw" | "cr2" | "cr3" | "nef"
        | "arw" | "dng" | "psd" | "svg" => Icon::Image,
        "mp4" | "mov" | "avi" | "mkv" | "wmv" | "m4v" | "webm" | "mts" | "mxf" | "flv" => Icon::Video,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" => Icon::Archive,
        "pdf" => Icon::Pdf,
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "rtf" | "odt" | "ods" => Icon::Document,
        _ => Icon::File,
    }
}

pub fn drive_icon(e: &DriveEntry) -> Icon {
    if e.is_google_doc && !e.is_dir {
        Icon::GoogleDoc
    } else {
        icon_for(&e.name, e.is_dir)
    }
}

pub fn local_icon(i: &LocalItem) -> Icon {
    if i.kind == Some("drive") {
        Icon::HardDrive
    } else {
        icon_for(&i.name, i.is_dir)
    }
}

/// Cột "Dung lượng" của khung Drive.
pub fn drive_size_label(e: &DriveEntry) -> String {
    match (e.is_google_doc, e.is_dir) {
        (true, _) => "Google Docs".into(),
        (_, true) => "—".into(),
        _ => format::bytes(e.size),
    }
}

/// Cột "Dung lượng" của khung máy (ổ đĩa hiện dung lượng trống).
pub fn local_size_label(i: &LocalItem) -> String {
    match i.kind {
        Some("drive") if i.total > 0 => format!("{} trống", format::bytes(i.free)),
        Some("drive") => "—".into(),
        Some(_) => String::new(),
        None if i.is_dir => "—".into(),
        None => format::bytes(i.size),
    }
}

/// File Google không xuất được (Forms, Sites…) hiện mờ.
pub fn is_dimmed(e: &DriveEntry) -> bool {
    e.is_google_doc && !e.downloadable()
}

/// Chỉ mục KHÔNG phải của mình mới có chấm báo; trả về nội dung tooltip.
pub fn owner_tip(e: &DriveEntry) -> Option<String> {
    (e.owned_by_me == Some(false)).then(|| match &e.owner {
        Some(o) => format!("Chủ sở hữu: {o}"),
        None => "Không phải của bạn".into(),
    })
}
