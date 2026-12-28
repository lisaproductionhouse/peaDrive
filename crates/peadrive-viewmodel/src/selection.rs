//! Chọn nhiều trong một danh sách (click, Shift/Ctrl, đảo chiều, phím mũi tên), dùng chung cho hai khung.
//! `visible` là các khoá đang hiển thị, theo đúng thứ tự trên màn hình.

use std::collections::HashSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    keys: HashSet<String>,
    anchor: Option<String>,
}

impl Selection {
    pub fn contains(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.anchor = None;
    }

    pub fn set(&mut self, keys: impl IntoIterator<Item = String>, anchor: Option<String>) {
        self.keys = keys.into_iter().collect();
        self.anchor = anchor;
    }

    /// Click một dòng. `ctrl` = Ctrl (Windows) hoặc ⌘ (macOS).
    pub fn click(&mut self, visible: &[&str], key: &str, shift: bool, ctrl: bool) {
        if let (true, Some(anchor)) = (shift, self.anchor.clone()) {
            let pos = |k: &str| visible.iter().position(|v| *v == k);
            if !ctrl {
                self.keys.clear();
            }
            if let (Some(a), Some(b)) = (pos(&anchor), pos(key)) {
                self.keys.extend(visible[a.min(b)..=a.max(b)].iter().map(|s| s.to_string()));
            }
            return;
        }
        if ctrl {
            if !self.keys.remove(key) {
                self.keys.insert(key.to_string());
            }
        } else {
            self.keys.clear();
            self.keys.insert(key.to_string());
        }
        self.anchor = Some(key.to_string());
    }

    /// Chuột phải / bắt đầu kéo: dòng chưa chọn thì chỉ chọn dòng đó; đã chọn thì giữ nguyên vùng chọn.
    pub fn press(&mut self, key: &str) {
        if !self.keys.contains(key) {
            self.keys.clear();
            self.keys.insert(key.to_string());
            self.anchor = Some(key.to_string());
        }
    }

    /// Nút ở đầu danh sách: chưa chọn gì → chọn tất cả; đã có mục được chọn → đảo ngược. `real` không gồm ổ đĩa / lối tắt.
    pub fn toggle_all(&mut self, real: &[&str]) {
        if real.is_empty() {
            return;
        }
        for k in real {
            if !self.keys.remove(*k) {
                self.keys.insert(k.to_string());
            }
        }
        self.anchor = None;
    }

    /// Ctrl+A.
    pub fn select_all(&mut self, visible: &[&str]) {
        self.keys.extend(visible.iter().map(|s| s.to_string()));
    }

    /// Mũi tên lên/xuống; trả về khoá mới để cuộn tới.
    pub fn move_by(&mut self, visible: &[&str], down: bool, shift: bool) -> Option<String> {
        let current = self.anchor.as_deref().and_then(|a| visible.iter().position(|v| *v == a));
        let next = match (current, down) {
            (Some(i), true) => (i + 1).min(visible.len().saturating_sub(1)),
            (None, true) => 0,
            (i, false) => i.map_or(0, |i| i.saturating_sub(1)),
        };
        let key = visible.get(next)?.to_string();
        if !shift {
            self.keys.clear();
        }
        self.keys.insert(key.clone());
        self.anchor = Some(key.clone());
        Some(key)
    }

    /// Bỏ khỏi vùng chọn những khoá không còn (sau khi nạp lại hoặc lọc).
    pub fn retain(&mut self, visible: &[&str]) {
        let keep: HashSet<&str> = visible.iter().copied().collect();
        self.keys.retain(|k| keep.contains(k.as_str()));
    }
}

/// Dòng chân: "12 mục" hoặc "3 mục đã chọn: 1,2 GB" (thư mục không tính dung lượng).
pub(crate) fn count_label<T: crate::entry::Row>(sel: &Selection, visible: &[&T]) -> String {
    let picked: Vec<&&T> = visible.iter().filter(|i| sel.contains(i.key())).collect();
    if picked.is_empty() {
        format!("{} mục", visible.len())
    } else {
        let bytes = picked.iter().filter(|i| !i.is_dir()).map(|i| i.size()).sum();
        format!("{} mục đã chọn: {}", picked.len(), crate::format::bytes(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: [&str; 5] = ["a", "b", "c", "d", "e"];

    fn picked(s: &Selection) -> Vec<&str> {
        V.iter().copied().filter(|k| s.contains(k)).collect()
    }

    #[test]
    fn click_shift_ctrl_and_arrows() {
        let mut s = Selection::default();
        s.click(&V, "b", false, false);
        s.click(&V, "d", true, false);
        assert_eq!(picked(&s), ["b", "c", "d"]);
        s.click(&V, "a", true, false); // neo vẫn ở "b"
        assert_eq!(picked(&s), ["a", "b"]);
        s.click(&V, "e", false, true);
        assert_eq!(picked(&s), ["a", "b", "e"]);
        s.click(&V, "e", false, true);
        assert_eq!(picked(&s), ["a", "b"]);
        s.press("a");
        assert_eq!(picked(&s), ["a", "b"], "chuột phải trên dòng đã chọn giữ vùng chọn");
        s.press("c");
        assert_eq!(picked(&s), ["c"]);
        assert_eq!(s.move_by(&V, true, false).as_deref(), Some("d"));
        s.move_by(&V, true, true);
        assert_eq!(picked(&s), ["d", "e"]);
        s.clear();
        assert_eq!(s.move_by(&V, false, false).as_deref(), Some("a"));
    }

    #[test]
    fn toggle_all_selects_then_inverts() {
        let mut s = Selection::default();
        s.toggle_all(&V);
        assert_eq!(picked(&s), V);
        s.click(&V, "a", false, false);
        s.toggle_all(&V);
        assert_eq!(picked(&s), ["b", "c", "d", "e"]);
        s.retain(&["b", "x"]);
        assert_eq!(picked(&s), ["b"]);
    }
}
