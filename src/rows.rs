//! Dòng hiển thị (view-model) dùng chung cho khung Drive và khung Máy tính,
//! cùng logic sắp xếp theo tên "tự nhiên" và khớp tên khi nhập danh sách.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::iter::Peekable;
use std::str::Chars;

use crate::data::{DriveItem, ItemKind, LocalEntry, Owner};
use crate::state::{SortDir, SortKey, SortSpec};

#[derive(Clone, Debug)]
pub struct Row {
    pub id: u32,
    pub name: String,
    pub kind: ItemKind,
    pub ext: String,
    pub size: Option<u64>,
    pub modified: String,
    /// `Some(tên)` nếu mục thuộc sở hữu người khác (hiện chấm cam + tooltip).
    pub other_owner: Option<String>,
    /// `false` = chỉ có quyền xem (làm mờ thao tác sửa / xóa / chia sẻ).
    pub can_modify: bool,
}

impl Row {
    pub fn from_drive(item: &DriveItem) -> Self {
        Self {
            id: item.id,
            name: item.name.clone(),
            kind: item.kind,
            ext: item.ext.clone(),
            size: item.size,
            modified: item.modified.clone(),
            other_owner: match &item.owner {
                Owner::Me => None,
                Owner::Other { name, .. } => Some(name.clone()),
            },
            can_modify: item.access.can_modify(),
        }
    }

    /// Dòng của nội dung mở qua link. Việc khóa chỉnh sửa do Chế độ Link lo (thanh thao tác bị
    /// thu gọn + các `action_*` từ chối), nên không gắn chấm cam / biểu tượng mắt cho từng dòng.
    pub fn from_link(item: &DriveItem) -> Self {
        Self {
            other_owner: None,
            can_modify: true,
            ..Self::from_drive(item)
        }
    }

    /// `parent_writable`: thư mục chứa mục này có ghi được không (đổi tên cần quyền ghi ở đó).
    pub fn from_local(entry: &LocalEntry, parent_writable: bool) -> Self {
        Self {
            id: entry.id,
            name: entry.name.clone(),
            kind: entry.kind,
            ext: entry.ext.clone(),
            size: entry.size,
            modified: entry.modified.clone(),
            other_owner: None,
            can_modify: parent_writable && entry.writable,
        }
    }

    pub fn is_folder(&self) -> bool {
        self.kind.is_folder()
    }
}

// ── Sắp xếp ───────────────────────────────────────────────────────────────

/// Thư mục luôn nằm trước tệp; trong mỗi nhóm sắp theo cột đã chọn.
pub fn sort_rows(rows: &mut [Row], spec: SortSpec) {
    rows.sort_by(|a, b| compare_rows(a, b, spec));
}

fn compare_rows(a: &Row, b: &Row, spec: SortSpec) -> Ordering {
    match (a.is_folder(), b.is_folder()) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        // Thư mục không có dung lượng: giữ thứ tự theo tên.
        (true, true) if spec.key == SortKey::Size => return natural_cmp(&a.name, &b.name),
        _ => {}
    }
    let ord = match spec.key {
        SortKey::Name => natural_cmp(&a.name, &b.name),
        SortKey::Modified => a
            .modified
            .cmp(&b.modified)
            .then_with(|| natural_cmp(&a.name, &b.name)),
        SortKey::Size => a
            .size
            .cmp(&b.size)
            .then_with(|| natural_cmp(&a.name, &b.name)),
    };
    match spec.dir {
        SortDir::Asc => ord,
        SortDir::Desc => ord.reverse(),
    }
}

/// So sánh tên không phân biệt hoa thường, các cụm số so theo giá trị ("Day 2" < "Day 10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let na = take_number(&mut ai);
                    let nb = take_number(&mut bi);
                    if na != nb {
                        return na.cmp(&nb);
                    }
                } else {
                    let la = fold(ca);
                    let lb = fold(cb);
                    if la != lb {
                        return la.cmp(&lb);
                    }
                    ai.next();
                    bi.next();
                }
            }
        }
    }
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn take_number(it: &mut Peekable<Chars<'_>>) -> u128 {
    let mut n: u128 = 0;
    while let Some(d) = it.peek().and_then(|c| c.to_digit(10)) {
        n = n.saturating_mul(10).saturating_add(d as u128);
        it.next();
    }
    n
}

// ── Khớp tên (nhập danh sách .txt) ────────────────────────────────────────

fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// Tách danh sách tên trong ô nhập / tệp `.txt`: chỉ ngăn cách bằng dấu phẩy, chấm phẩy hoặc xuống dòng
/// (KHÔNG tách theo dấu cách vì tên tệp thường có dấu cách). Bỏ BOM, khoảng trắng thừa và tên trùng.
pub fn split_name_list(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    text.trim_start_matches('\u{feff}')
        .split([',', ';', '\n', '\r'])
        .map(str::trim)
        .filter(|name| !name.is_empty() && seen.insert(name.to_lowercase()))
        .map(str::to_string)
        .collect()
}

/// Chỉ mục tên của một danh sách dòng để khớp nhanh cả khi thư mục và danh sách đều lớn.
pub struct NameIndex {
    full: HashMap<String, Vec<u32>>,
    stem: HashMap<String, Vec<u32>>,
}

impl NameIndex {
    pub fn new(rows: &[Row]) -> Self {
        let mut full: HashMap<String, Vec<u32>> = HashMap::new();
        let mut stems: HashMap<String, Vec<u32>> = HashMap::new();
        for row in rows {
            let name = row.name.to_lowercase();
            let short = stem(&name);
            if short != name {
                stems.entry(short.to_string()).or_default().push(row.id);
            }
            full.entry(name).or_default().push(row.id);
        }
        Self { full, stem: stems }
    }

    /// Id các dòng khớp `wanted`: trùng tên (không phân biệt hoa thường); tên trong danh sách không có
    /// đuôi thì khớp thêm các tệp trùng phần tên (bỏ đuôi).
    pub fn find(&self, wanted: &str) -> Vec<u32> {
        let wanted = wanted.trim().to_lowercase();
        let mut ids = self.full.get(&wanted).cloned().unwrap_or_default();
        if !wanted.contains('.')
            && let Some(more) = self.stem.get(&wanted)
        {
            ids.extend_from_slice(more);
        }
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::ItemKind;

    fn row(id: u32, name: &str) -> Row {
        Row {
            id,
            name: name.to_string(),
            kind: ItemKind::Other,
            ext: String::new(),
            size: None,
            modified: String::new(),
            other_owner: None,
            can_modify: true,
        }
    }

    #[test]
    fn numbers_in_names_sort_by_value() {
        assert_eq!(natural_cmp("Day 2", "Day 10"), Ordering::Less);
        assert_eq!(natural_cmp("a001.mov", "A001.MOV"), Ordering::Equal);
    }

    #[test]
    fn name_list_splits_on_commas_semicolons_and_lines_but_not_spaces() {
        let text = "\u{feff}Shot list.docx, DJI_0193.MOV;notes.txt\r\n\n  dji_0193.mov ";
        assert_eq!(
            split_name_list(text),
            ["Shot list.docx", "DJI_0193.MOV", "notes.txt"]
        );
    }

    #[test]
    fn names_match_with_or_without_extension() {
        let rows = [row(1, "Cover.PNG"), row(2, "cover.jpg"), row(3, "Cover")];
        let index = NameIndex::new(&rows);
        assert_eq!(index.find("cover.png"), [1]);
        let mut all = index.find("COVER");
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3]);
        assert!(index.find("cover.gif").is_empty());
    }
}
