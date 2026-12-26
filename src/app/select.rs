//! Chọn dòng: nhấp, Ctrl/Cmd (thêm/bớt), Shift (chọn dải), tick, chọn tất cả, đảo vùng chọn,
//! chuột phải và bàn phím; cùng sắp xếp và bộ lọc "Chỉ mục tôi sở hữu".

use gpui_kit::*;

use super::PeaDriveApp;
use crate::state::{DriveArea, PaneKind, SortKey};

/// Bước di chuyển của con trỏ bàn phím.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
}

/// Số dòng của một lần PageUp / PageDown.
const PAGE: usize = 10;

/// Vị trí mới của con trỏ trong danh sách `len > 0` dòng.
fn step_index(current: Option<usize>, step: Step, len: usize) -> usize {
    let last = len - 1;
    let Some(ix) = current else {
        // Chưa có con trỏ: End nhảy xuống cuối, còn lại bắt đầu từ đầu.
        return if step == Step::Last { last } else { 0 };
    };
    match step {
        Step::Up => ix.saturating_sub(1),
        Step::Down => (ix + 1).min(last),
        Step::PageUp => ix.saturating_sub(PAGE),
        Step::PageDown => (ix + PAGE).min(last),
        Step::First => 0,
        Step::Last => last,
    }
}

impl PeaDriveApp {
    /// Bấm chuột trái vào một dòng.
    /// * nhấp đúp (không phím bổ trợ) trên thư mục => mở thư mục
    /// * Shift => chọn dải từ mốc tới dòng này (Shift+Ctrl => cộng thêm vào vùng chọn cũ)
    /// * Ctrl/Cmd => thêm / bớt dòng này
    /// * còn lại => chỉ chọn dòng này
    #[allow(clippy::too_many_arguments)]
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
            self.pane_list_mut(kind).collapse_on_click = None;
            if rows.iter().any(|r| r.id == id && r.is_folder()) {
                self.open_folder(kind, id, window, cx);
            }
            return;
        }

        let ids: Vec<u32> = rows.iter().map(|r| r.id).collect();
        let list = self.pane_list_mut(kind);
        list.collapse_on_click = None;
        list.cursor = Some(id);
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
        } else if list.selected.contains(&id) && list.selected.len() > 1 {
            // Giữ nguyên vùng chọn để còn kéo được cả nhóm; nếu chỉ nhấp thì `row_click` sẽ thu lại.
            list.collapse_on_click = Some(id);
            list.anchor = Some(id);
        } else {
            list.selected.clear();
            list.selected.insert(id);
            list.anchor = Some(id);
        }
        cx.notify();
    }

    /// Một cú nhấp trọn vẹn (nhấn + nhả trên cùng dòng, KHÔNG kéo) vào dòng đang nằm trong vùng chọn
    /// nhiều dòng => thu vùng chọn về đúng dòng đó, như trình quản lý tệp thông thường.
    pub(crate) fn row_click(&mut self, kind: PaneKind, id: u32, cx: &mut Context<Self>) {
        let list = self.pane_list_mut(kind);
        if list.collapse_on_click == Some(id) {
            list.collapse_on_click = None;
            list.selected.clear();
            list.selected.insert(id);
            list.anchor = Some(id);
            cx.notify();
        }
    }

    /// Bấm ô tick của một dòng: thêm / bớt dòng đó, giữ nguyên các dòng khác.
    pub(crate) fn toggle_row(&mut self, kind: PaneKind, id: u32, cx: &mut Context<Self>) {
        let list = self.pane_list_mut(kind);
        if !list.selected.remove(&id) {
            list.selected.insert(id);
        }
        list.anchor = Some(id);
        list.cursor = Some(id);
        cx.notify();
    }

    /// Chuột phải vào một dòng: dòng chưa được chọn thì chọn riêng nó; đã nằm trong vùng chọn thì
    /// giữ nguyên để lệnh trong menu tác động cả nhóm.
    pub(crate) fn row_right_mouse_down(&mut self, kind: PaneKind, id: u32, cx: &mut Context<Self>) {
        self.row_right_clicked = true;
        let list = self.pane_list_mut(kind);
        if !list.selected.contains(&id) {
            list.selected.clear();
            list.selected.insert(id);
        }
        list.anchor = Some(id);
        list.cursor = Some(id);
        cx.notify();
    }

    /// Chuột phải trong vùng danh sách (chạy sau `row_right_mouse_down`): trúng chỗ trống thì bỏ chọn
    /// để menu hiện các lệnh chung.
    pub(crate) fn list_right_mouse_down(&mut self, kind: PaneKind, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.row_right_clicked) {
            self.clear_selection(kind);
        }
        cx.notify();
    }

    pub(crate) fn clear_selection(&mut self, kind: PaneKind) {
        let list = self.pane_list_mut(kind);
        list.selected.clear();
        list.anchor = None;
        list.cursor = None;
        list.collapse_on_click = None;
    }

    /// Ctrl/Cmd+A: chọn mọi dòng đang hiển thị.
    pub(crate) fn select_all(&mut self, kind: PaneKind, cx: &mut Context<Self>) {
        let rows = self.rows(kind, cx);
        self.pane_list_mut(kind).selected = rows.iter().map(|r| r.id).collect();
        cx.notify();
    }

    /// Phím mũi tên / PageUp / PageDown / Home / End trên khung đang dùng. `extend` = giữ Shift.
    pub(crate) fn move_cursor(&mut self, step: Step, extend: bool, cx: &mut Context<Self>) {
        let kind = self.active_pane;
        let rows = self.rows(kind, cx);
        if rows.is_empty() {
            return;
        }
        let position = |id: Option<u32>| id.and_then(|id| rows.iter().position(|r| r.id == id));
        let list = self.pane_list_mut(kind);
        let current = position(list.cursor);
        let next = step_index(current, step, rows.len());
        list.collapse_on_click = None;
        if extend {
            let anchor = position(list.anchor).or(current).unwrap_or(next);
            let (lo, hi) = (anchor.min(next), anchor.max(next));
            list.selected = rows[lo..=hi].iter().map(|r| r.id).collect();
            list.anchor = Some(rows[anchor].id);
        } else {
            list.selected.clear();
            list.selected.insert(rows[next].id);
            list.anchor = Some(rows[next].id);
        }
        list.cursor = Some(rows[next].id);
        list.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Enter / lệnh "Mở": mở thư mục khi đang chọn đúng một thư mục.
    pub(crate) fn open_selected(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == PaneKind::Local && self.local_show_drives {
            return;
        }
        let rows = self.selected_rows(kind, cx);
        if let [row] = rows.as_slice()
            && row.is_folder()
        {
            self.open_folder(kind, row.id, window, cx);
        }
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
        list.cursor = None;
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

    /// Bộ lọc "Chỉ mục tôi sở hữu" có đang tác dụng không? Không áp dụng cho "Được chia sẻ với tôi"
    /// (nút bị khóa ở đó nên nếu lọc thì danh sách trống mà không tắt được) và nội dung link.
    pub(crate) fn owned_filter_active(&self) -> bool {
        self.owned_only && !self.link_mode && self.area != DriveArea::SharedWithMe
    }

    /// Nút "Xóa bộ lọc" ở màn hình không có kết quả.
    pub(crate) fn clear_filters(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reset_search(kind, window, cx);
        if kind == PaneKind::Drive {
            self.owned_only = false;
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, step_index};

    #[test]
    fn cursor_steps_stay_inside_the_list() {
        assert_eq!(step_index(None, Step::Down, 3), 0);
        assert_eq!(step_index(None, Step::Up, 3), 0);
        assert_eq!(step_index(None, Step::Last, 3), 2);
        assert_eq!(step_index(Some(0), Step::Up, 3), 0);
        assert_eq!(step_index(Some(2), Step::Down, 3), 2);
        assert_eq!(step_index(Some(1), Step::PageDown, 100), 11);
        assert_eq!(step_index(Some(4), Step::PageUp, 100), 0);
        assert_eq!(step_index(Some(95), Step::PageDown, 100), 99);
        assert_eq!(step_index(Some(50), Step::First, 100), 0);
    }
}
