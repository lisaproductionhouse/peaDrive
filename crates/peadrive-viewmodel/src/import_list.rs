//! Nhập danh sách (.txt) để chọn hàng loạt.
//!
//! Mỗi mục là một tên file/thư mục (có thể kèm đường dẫn), cách nhau bằng xuống dòng, `,` hoặc `;`. Dòng trống và dòng bắt
//! đầu bằng `#` bị bỏ qua. Khớp không phân biệt hoa/thường. Mục không có đuôi (`DSC00123`) khớp mọi file cùng tên gốc.
//! Nếu cả dòng trùng đúng tên một mục mà tên đó có `,`/`;` thì giữ nguyên, không tách. Chỉ đối chiếu các mục đang hiển thị.

use std::collections::{HashMap, HashSet};

use icu_normalizer::ComposingNormalizerBorrowed;

use crate::entry::Row;

/// Đọc nội dung file: UTF-16 (có BOM) hoặc UTF-8.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], to: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| to([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched {
    /// Khoá các mục khớp, theo thứ tự hiển thị (thay cho vùng chọn hiện tại).
    pub selected: Vec<String>,
    /// Số tên trong file không tìm thấy.
    pub missing: usize,
}

impl Matched {
    /// (câu thông báo, có phải lỗi)
    pub fn message(&self) -> (String, bool) {
        match (self.selected.len(), self.missing) {
            (0, _) => ("Không có mục nào khớp với danh sách".into(), true),
            (n, 0) => (format!("Đã chọn {n} mục khớp với danh sách"), false),
            (n, m) => (format!("Đã chọn {n} mục · còn {m} tên chưa tìm thấy"), false),
        }
    }
}

pub const NOTHING_TO_MATCH: &str = "Khung này chưa có mục nào để đối chiếu";
pub const EMPTY_LIST: &str = "File danh sách trống";
pub const UNREADABLE: &str = "Không đọc được file danh sách";

fn norm(s: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc().normalize(s).trim().to_lowercase()
}

/// Tên cuối của một mục: bỏ ngoặc kép bao quanh, dấu `/` `\` ở cuối và phần đường dẫn phía trước.
fn base(s: &str) -> String {
    let s = s.trim().trim_matches(['"', '\'']).trim_end_matches(['/', '\\']);
    norm(s.rsplit(['/', '\\']).next().unwrap_or(""))
}

/// `visible`: các mục đang hiển thị trong khung. Lỗi là câu thông báo cho người dùng.
pub fn match_list<T: Row>(text: &str, visible: &[&T]) -> Result<Matched, &'static str> {
    let items: Vec<&&T> = visible.iter().filter(|i| !i.is_place()).collect();
    if items.is_empty() {
        return Err(NOTHING_TO_MATCH);
    }
    let mut by_name: HashMap<String, Vec<&str>> = HashMap::new();
    let mut by_stem: HashMap<String, Vec<&str>> = HashMap::new();
    for it in &items {
        let n = norm(it.name());
        if let Some((stem, _)) = n.rsplit_once('.').filter(|(stem, _)| !stem.is_empty() && !it.is_dir()) {
            by_stem.entry(stem.to_string()).or_default().push(it.key());
        }
        by_name.entry(n).or_default().push(it.key());
    }

    let mut names: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |n: String| {
        if !n.is_empty() && seen.insert(n.clone()) {
            names.push(n);
        }
    };
    for line in text.split('\n').map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let whole = base(line);
        if whole.contains([',', ';']) && (by_name.contains_key(&whole) || by_stem.contains_key(&whole)) {
            add(whole);
        } else {
            line.split([',', ';']).for_each(|p| add(base(p)));
        }
    }
    if names.is_empty() {
        return Err(EMPTY_LIST);
    }

    let mut hit: HashSet<&str> = HashSet::new();
    let mut missing = 0;
    for n in &names {
        match by_name.get(n).or_else(|| by_stem.get(n)) {
            Some(found) => hit.extend(found.iter().copied()),
            None => missing += 1,
        }
    }
    let selected = items.iter().map(|i| i.key()).filter(|k| hit.contains(k)).map(str::to_string).collect();
    Ok(Matched { selected, missing })
}

#[cfg(test)]
mod tests {
    use super::*;
    use peadrive_core::service::DriveEntry;

    fn files(names: &[&str]) -> Vec<DriveEntry> {
        names.iter().map(|n| DriveEntry { id: (*n).into(), name: (*n).into(), ..Default::default() }).collect()
    }

    fn run(text: &str, names: &[&str]) -> Result<Matched, &'static str> {
        let all = files(names);
        match_list(text, &all.iter().collect::<Vec<_>>())
    }

    #[test]
    fn names_stems_paths_comments_and_separators() {
        let have = ["DSC1.ARW", "DSC1.JPG", "DSC2.ARW", "Báo cáo, tháng 5.docx", "khac.txt", "Ảnh.png"];
        let m = run("# chọn ảnh\r\n\r\n\"C:\\raw\\dsc1\" ; dsc2.arw,thieu.mov\nBáo cáo, tháng 5.docx\nA\u{309}nh.png\n", &have).unwrap();
        assert_eq!(m.selected, ["DSC1.ARW", "DSC1.JPG", "DSC2.ARW", "Báo cáo, tháng 5.docx", "Ảnh.png"]);
        assert_eq!(m.missing, 1);
        assert_eq!(m.message().0, "Đã chọn 5 mục · còn 1 tên chưa tìm thấy");
        assert_eq!(run("x\ny", &have).unwrap().message(), ("Không có mục nào khớp với danh sách".into(), true));
        assert_eq!(run("# chỉ ghi chú\n \n", &have), Err(EMPTY_LIST));
        assert_eq!(run("a", &[]), Err(NOTHING_TO_MATCH));
    }

    #[test]
    fn decodes_utf16_and_bom() {
        let utf16le = [0xFF, 0xFE, b'a', 0, 0x10, 0x01]; // "a" + "Đ"
        assert_eq!(decode(&utf16le), "aĐ");
        assert_eq!(decode(&[0xFE, 0xFF, 0, b'a']), "a");
        assert_eq!(decode(&[0xEF, 0xBB, 0xBF, b'a']), "a");
    }
}
