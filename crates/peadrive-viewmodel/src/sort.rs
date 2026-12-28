//! Sắp xếp danh sách như menu "Sắp xếp" của Google Drive. Tên so theo quy tắc tiếng Việt, không phân biệt hoa/thường và
//! dấu thanh, số trong tên so theo giá trị (giống `Intl.Collator('vi', {numeric: true, sensitivity: 'base'})` bản cũ).

use std::cmp::Ordering;
use std::sync::LazyLock;

use chrono::DateTime;
use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use icu_locale_core::locale;
use serde::{Deserialize, Serialize};

use crate::entry::Row;

static COLLATOR: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let mut prefs = CollatorPreferences::from(&locale!("vi"));
    prefs.numeric_ordering = Some(CollationNumericOrdering::True);
    let mut options = CollatorOptions::default();
    options.strength = Some(Strength::Primary);
    Collator::try_new(prefs, options).expect("dữ liệu so chuỗi được nhúng sẵn")
});

pub fn compare_names(a: &str, b: &str) -> Ordering {
    COLLATOR.compare(a, b)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    #[default]
    Name,
    Modified,
    Size,
    Kind,
}

impl SortKey {
    pub const ALL: [SortKey; 4] = [Self::Name, Self::Modified, Self::Size, Self::Kind];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Tên",
            Self::Modified => "Ngày sửa đổi",
            Self::Size => "Dung lượng",
            Self::Kind => "Loại file",
        }
    }

    pub fn direction_label(self, asc: bool) -> &'static str {
        match (self, asc) {
            (Self::Modified, true) => "Cũ đến mới",
            (Self::Modified, false) => "Mới đến cũ",
            (Self::Size, true) => "Nhỏ đến lớn",
            (Self::Size, false) => "Lớn đến nhỏ",
            (_, true) => "A → Z",
            (_, false) => "Z → A",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SortPrefs {
    pub key: SortKey,
    pub asc: bool,
    pub folders_first: bool,
}

impl Default for SortPrefs {
    fn default() -> Self {
        Self { key: SortKey::Name, asc: true, folders_first: true }
    }
}

impl SortPrefs {
    /// Bấm tiêu đề cột: cột đang chọn thì đảo chiều; cột khác thì chuyển sang (tên tăng dần, còn lại giảm dần).
    pub fn click_column(&mut self, key: SortKey) {
        if self.key == key {
            self.asc = !self.asc;
        } else {
            self.key = key;
            self.asc = key == SortKey::Name;
        }
    }

    pub fn compare<T: Row>(&self, a: &T, b: &T) -> Ordering {
        if self.folders_first && a.is_dir() != b.is_dir() {
            return if a.is_dir() { Ordering::Less } else { Ordering::Greater };
        }
        let c = match self.key {
            SortKey::Name => compare_names(a.name(), b.name()),
            SortKey::Modified => millis(a.modified()).cmp(&millis(b.modified())),
            SortKey::Size => a.size().cmp(&b.size()),
            SortKey::Kind => compare_names(&kind_of(a), &kind_of(b)),
        };
        match c {
            // Bằng nhau thì theo tên tăng dần, để thứ tự luôn ổn định.
            Ordering::Equal => compare_names(a.name(), b.name()),
            c if self.asc => c,
            c => c.reverse(),
        }
    }

    pub fn sort<T: Row>(&self, items: &mut [&T]) {
        items.sort_by(|a, b| self.compare(*a, *b));
    }
}

fn millis(t: &str) -> i64 {
    DateTime::parse_from_rfc3339(t).map_or(0, |d| d.timestamp_millis())
}

fn kind_of<T: Row>(i: &T) -> String {
    match i.name().rsplit_once('.') {
        Some((_, ext)) if !i.is_dir() && !i.is_place() => ext.to_lowercase(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use peadrive_core::service::DriveEntry;

    fn e(name: &str, is_dir: bool, size: u64, t: &str) -> DriveEntry {
        DriveEntry { id: name.into(), name: name.into(), is_dir, size, modified_time: Some(t.into()), ..Default::default() }
    }

    fn sorted(items: &[DriveEntry], p: SortPrefs) -> Vec<&str> {
        let mut v: Vec<&DriveEntry> = items.iter().collect();
        p.sort(&mut v);
        v.iter().map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn vietnamese_and_numeric_name_order() {
        let mut names = ["đa", "da", "Ân", "an", "ăn", "file10", "file2", "Zoo", "ảnh 2", "anh 10"];
        names.sort_by(|a, b| compare_names(a, b));
        // a < ă < â và d < đ là chữ cái khác nhau; dấu thanh và hoa/thường bị bỏ qua; "2" đứng trước "10".
        assert_eq!(names, ["an", "ảnh 2", "anh 10", "ăn", "Ân", "da", "đa", "file2", "file10", "Zoo"]);
        assert_eq!(compare_names("Ánh", "anh"), Ordering::Equal);
    }

    #[test]
    fn folders_first_direction_and_ties() {
        let items = [e("b.txt", false, 5, "2026-01-02T00:00:00Z"), e("a.zip", false, 5, "2026-01-03T00:00:00Z"), e("Z", true, 0, "2026-01-01T00:00:00Z")];
        let p = SortPrefs::default();
        assert_eq!(sorted(&items, p), ["Z", "a.zip", "b.txt"]);
        assert_eq!(sorted(&items, SortPrefs { asc: false, ..p }), ["Z", "b.txt", "a.zip"]);
        assert_eq!(sorted(&items, SortPrefs { folders_first: false, ..p }), ["a.zip", "b.txt", "Z"]);
        // Bằng dung lượng → theo tên tăng dần kể cả khi chiều giảm.
        assert_eq!(sorted(&items, SortPrefs { key: SortKey::Size, asc: false, ..p }), ["Z", "a.zip", "b.txt"]);
        assert_eq!(sorted(&items, SortPrefs { key: SortKey::Modified, asc: false, ..p }), ["Z", "a.zip", "b.txt"]);
        assert_eq!(sorted(&items, SortPrefs { key: SortKey::Kind, asc: false, ..p }), ["Z", "a.zip", "b.txt"]);
    }

    #[test]
    fn clicking_a_column_toggles_or_switches() {
        let mut p = SortPrefs::default();
        p.click_column(SortKey::Name);
        assert!(!p.asc);
        p.click_column(SortKey::Size);
        assert_eq!((p.key, p.asc), (SortKey::Size, false));
        p.click_column(SortKey::Name);
        assert_eq!((p.key, p.asc), (SortKey::Name, true));
    }
}
