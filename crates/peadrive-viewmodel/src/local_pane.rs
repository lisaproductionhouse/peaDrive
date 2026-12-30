//! Khung "Máy của tôi": thư mục đang mở, tìm kiếm, vùng chọn, breadcrumb, dòng chân.

use peadrive_core::local::{LocalItem, LocalListing, DRIVES};

use crate::entry::Row;
use crate::format;
use crate::selection::{count_label, Selection};
use crate::sort::SortPrefs;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathCrumb {
    pub label: String,
    pub path: String,
    pub current: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LocalPane {
    /// Rỗng = chưa nạp (lần nạp đầu gửi chuỗi rỗng → thư mục Downloads).
    pub path: String,
    pub parent: String,
    pub items: Vec<LocalItem>,
    pub free: u64,
    pub search: String,
    pub selection: Selection,
    request: u64,
}

impl LocalPane {
    /// Gọi trước mỗi lần liệt kê; kết quả của yêu cầu cũ sẽ bị bỏ (chuyển thư mục nhanh không bị ghi đè).
    pub fn begin_load(&mut self) -> u64 {
        self.request += 1;
        self.request
    }

    /// `false` nếu đã có yêu cầu mới hơn. Đổi thư mục thì xoá vùng chọn và ô tìm; nạp lại chỗ cũ thì giữ.
    pub fn finish_load(&mut self, ticket: u64, listing: LocalListing) -> bool {
        if ticket != self.request {
            return false;
        }
        let changed = listing.current_path != self.path;
        self.path = listing.current_path;
        self.parent = listing.parent_path;
        self.items = listing.items;
        self.free = listing.free;
        if changed {
            self.selection.clear();
            self.search.clear();
        } else {
            let keys: Vec<&str> = self.items.iter().map(Row::key).collect();
            self.selection.retain(&keys);
        }
        true
    }

    /// Đang ở một thư mục thật (nơi lưu được file tải về).
    pub fn in_real_folder(&self) -> bool {
        !self.path.is_empty() && self.path != DRIVES
    }

    /// Nút Back: lên thư mục cha (`parent`); tắt ở trang "Máy tính".
    pub fn can_go_up(&self) -> bool {
        self.path != DRIVES
    }

    pub fn crumbs(&self) -> Vec<PathCrumb> {
        path_crumbs(&self.path)
    }

    pub fn visible(&self, sort: &SortPrefs) -> Vec<&LocalItem> {
        let q = self.search.trim().to_lowercase();
        let mut items: Vec<&LocalItem> = self.items.iter().filter(|i| q.is_empty() || i.name.to_lowercase().contains(&q)).collect();
        // Ổ đĩa và lối tắt ở trang "Máy tính" giữ nguyên thứ tự của hệ thống.
        if self.path != DRIVES {
            sort.sort(&mut items);
        }
        items
    }

    pub fn selected(&self, sort: &SortPrefs) -> Vec<&LocalItem> {
        self.visible(sort).into_iter().filter(|i| self.selection.contains(&i.path)).collect()
    }

    /// (trái, phải) của dòng chân.
    pub fn footer(&self, sort: &SortPrefs) -> (String, String) {
        let right = if self.path == DRIVES || self.free == 0 { String::new() } else { format!("{} trống", format::bytes(self.free)) };
        (count_label(&self.selection, &self.visible(sort)), right)
    }

    /// Câu hiện khi danh sách trống.
    pub fn empty_text(&self) -> &'static str {
        if self.search.trim().is_empty() {
            "Không có mục nào"
        } else {
            "Không tìm thấy mục phù hợp"
        }
    }
}

/// "Máy tính" › các thư mục. Đường dẫn Windows (`C:\…`, `\\máy\chia-sẻ`) và macOS (`/Users/…`) đều dựng đúng dấu
/// phân cách (bản cũ luôn ghép `\`, nên bấm breadcrumb trên macOS bị hỏng).
pub fn path_crumbs(path: &str) -> Vec<PathCrumb> {
    let mut out = vec![PathCrumb { label: "Máy tính".into(), path: DRIVES.into(), current: path == DRIVES || path.is_empty() }];
    if path == DRIVES || path.is_empty() {
        return out;
    }
    let (prefix, sep, parts): (&str, char, Vec<&str>) = if path.starts_with('/') {
        ("/", '/', path.split('/').filter(|p| !p.is_empty()).collect())
    } else {
        let prefix = if path.starts_with("\\\\") { "\\\\" } else { "" };
        (prefix, '\\', path.split(['\\', '/']).filter(|p| !p.is_empty()).collect())
    };
    let mut acc = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            acc = format!("{prefix}{part}");
            if part.ends_with(':') {
                acc.push(sep);
            }
        } else {
            acc = format!("{}{sep}{part}", acc.trim_end_matches(sep));
        }
        out.push(PathCrumb { label: part.to_string(), path: acc.clone(), current: i + 1 == parts.len() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, is_dir: bool, size: u64) -> LocalItem {
        LocalItem { name: name.into(), path: format!("/d/{name}"), is_dir, size, mod_time: String::new(), kind: None, free: 0, total: 0 }
    }

    fn listing(path: &str, items: Vec<LocalItem>) -> LocalListing {
        LocalListing { current_path: path.into(), parent_path: "::drives".into(), items, free: 3 << 30 }
    }

    fn crumb_paths(p: &str) -> Vec<String> {
        path_crumbs(p).into_iter().skip(1).map(|c| c.path).collect()
    }

    #[test]
    fn breadcrumbs_on_every_platform() {
        assert_eq!(crumb_paths(r"C:\Users\me"), [r"C:\", r"C:\Users", r"C:\Users\me"]);
        assert_eq!(crumb_paths("/Users/me/Downloads"), ["/Users", "/Users/me", "/Users/me/Downloads"]);
        assert_eq!(crumb_paths(r"\\nas\share\a"), [r"\\nas", r"\\nas\share", r"\\nas\share\a"]);
        assert_eq!(path_crumbs("::drives").len(), 1);
    }

    #[test]
    fn stale_results_are_ignored_and_reloading_keeps_the_selection() {
        let mut p = LocalPane::default();
        let sort = SortPrefs::default();
        let first = p.begin_load();
        let second = p.begin_load();
        assert!(!p.finish_load(first, listing("/old", vec![])));
        assert!(p.finish_load(second, listing("/d", vec![item("b.txt", false, 10), item("a", true, 0)])));
        p.selection.click(&["/d/a", "/d/b.txt"], "/d/b.txt", false, false);
        assert_eq!(p.footer(&sort), ("1 mục đã chọn: 10 B".into(), "3,0 GB trống".into()));
        let t = p.begin_load();
        p.finish_load(t, listing("/d", vec![item("b.txt", false, 10)]));
        assert_eq!(p.selected(&sort).len(), 1);
        p.search = "zzz".into();
        assert_eq!((p.visible(&sort).len(), p.empty_text()), (0, "Không tìm thấy mục phù hợp"));
        let t = p.begin_load();
        p.finish_load(t, listing("/khac", vec![]));
        assert!(p.selection.is_empty() && p.search.is_empty());
    }
}
