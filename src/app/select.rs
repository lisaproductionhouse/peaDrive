//! Chọn dòng: nhấp, Ctrl/Cmd (thêm/bớt), Shift (chọn dải), tick, chọn tất cả, đảo vùng chọn;
//! cùng sắp xếp và bộ lọc "Chỉ mục tôi sở hữu".

use gpui_kit::*;

use super::PeaDriveApp;
use crate::state::{PaneKind, SortKey};

impl PeaDriveApp {
    /// Bấm chuột trái vào một dòng.
    /// * nhấp đúp (không phím bổ trợ) trên thư mục => mở thư mục
    /// * Shift => chọn dải từ mốc tới dòng này (Shift+Ctrl => cộng thêm vào vùng chọn cũ)
    /// * Ctrl/Cmd => thêm / bớt dòng này
    /// * còn lại => chỉ chọn dòng này
    pub(crate) fn row_mouse_down(
        &mut self,
        kind: PaneKind,
        id: u32,
        click_count: usize,
        shift: bool,
        toggle: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.rows(kind, cx);

        if click_count >= 2 && !shift && !toggle {
            if rows.iter().any(|r| r.id == id && r.is_folder()) {
                self.open_folder(kind, id, window, cx);
            }
            return;
        }

        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        let list = self.pane_list_mut(kind);
        if shift {
            let from_anchor = list.anchor.filter(|a| ids.contains(a));
            let anchor = match from_anchor {
                Some(a) => a,
                None => ids
                    .iter()
                    .copied()
                    .find(|i| list.selected.contains(i))
                    .unwrap_or(id),
            };
            let start = ids.iter().position(|i| *i == anchor);
            let end = ids.iter().position(|i| *i == id);
            if let (Some(a), Some(b)) = (start, end) {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                if !toggle {
                    list.selected.clear();
                }
                for i in &ids[lo..=hi] {
                    list.selected.insert(*i);
                }
            }
            list.anchor = Some(anchor);
        } else if toggle {
            if !list.selected.remove(&id) {
                list.selected.insert(id);
            }
            list.anchor = Some(id);
        } else {
            list.selected.clear();
            list.selected.insert(id);
            list.anchor = Some(id);
        }
        cx.notify();
    }

    /// Bấm ô tick của một dòng: thêm / bớt dòng đó, giữ nguyên các dòng khác.
    pub(crate) fn toggle_row(&mut self, kind: PaneKind, id: u32, cx: &mut Context<Self>) {
        let list = self.pane_list_mut(kind);
        if !list.selected.remove(&id) {
            list.selected.insert(id);
        }
        list.anchor = Some(id);
        cx.notify();
    }

    /// Ô tick ở tiêu đề: chọn tất cả dòng đang hiển thị; nếu đã chọn hết thì bỏ chọn hết.
    pub(crate) fn toggle_select_all(&mut self, kind: PaneKind, cx: &mut Context<Self>) {
        let ids: Vec<u32> = self.rows(kind, cx).iter().map(|r| r.id).collect();
        let list = self.pane_list_mut(kind);
        let all = !ids.is_empty() && ids.iter().all(|id| list.selected.contains(id));
        if all {
            for id in &ids {
                list.selected.remove(id);
            }
        } else {
            for id in &ids {
                list.selected.insert(*id);
            }
        }
        cx.notify();
    }

    /// Đảo vùng chọn trong số các dòng đang hiển thị.
    pub(crate) fn invert_selection(&mut self, kind: PaneKind, cx: &mut Context<Self>) {
        let ids: Vec<u32> = self.rows(kind, cx).iter().map(|r| r.id).collect();
        let list = self.pane_list_mut(kind);
        for id in &ids {
            if !list.selected.remove(id) {
                list.selected.insert(*id);
            }
        }
        list.anchor = None;
        cx.notify();
    }

    pub(crate) fn set_sort(&mut self, kind: PaneKind, key: SortKey, cx: &mut Context<Self>) {
        let list = self.pane_list_mut(kind);
        list.sort = list.sort.after_click(key);
        cx.notify();
    }

    pub(crate) fn toggle_owned_only(&mut self, cx: &mut Context<Self>) {
        self.owned_only = !self.owned_only;
        cx.notify();
    }
}
