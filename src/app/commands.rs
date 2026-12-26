//! Phím tắt và lệnh menu chuột phải. Cả hai phát cùng các hành động (`keys.rs`); ở đây chỉ chuyển
//! chúng tới đúng hàm `action_*` mà nút trên thanh công cụ vẫn gọi, nên điều kiện khóa (Chế độ Link,
//! quyền, khu vực) chỉ nằm ở một chỗ.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::PeaDriveApp;
use super::select::Step;
use crate::keys::*;
use crate::state::{DriveArea, PaneKind};

/// Gắn một hành động vào view gốc. Đang mở menu phủ hoặc hộp thoại thì bỏ qua lệnh.
fn on<A: Action>(
    root: Div,
    cx: &mut Context<PeaDriveApp>,
    run: fn(&mut PeaDriveApp, &mut Window, &mut Context<PeaDriveApp>),
) -> Div {
    root.on_action(cx.listener(move |this, _: &A, window, cx| {
        if this.account_menu_open || this.smart_menu_open || window.has_active_dialog(cx) {
            return;
        }
        run(this, window, cx);
    }))
}

impl PeaDriveApp {
    pub(crate) fn with_commands(&self, root: Div, cx: &mut Context<Self>) -> Div {
        // Esc luôn nhận, kể cả khi đang mở menu phủ (để đóng menu).
        let root = root.on_action(cx.listener(|this, _: &Dismiss, window, cx| {
            this.dismiss(window, cx);
        }));

        // ── Toàn ứng dụng ──
        let root = on::<OpenSettings>(root, cx, |this, window, cx| {
            this.action_open_settings(window, cx)
        });
        let root = on::<ShowShortcuts>(root, cx, |this, window, cx| {
            this.action_open_shortcuts(window, cx)
        });
        let root = on::<FocusSearch>(root, cx, |this, window, cx| this.focus_search(window, cx));
        let root = on::<FocusLink>(root, cx, |this, window, cx| this.focus_link(window, cx));
        let root = on::<ToggleQueue>(root, cx, |this, _, cx| this.toggle_queue(cx));
        let root =
            on::<ToggleColumns>(root, cx, |this, window, cx| this.toggle_columns(window, cx));
        let root = on::<SwitchPane>(root, cx, |this, window, cx| this.switch_pane(window, cx));

        // ── Danh sách: tác động lên khung đang dùng ──
        let root = on::<SelectAll>(root, cx, |this, _, cx| {
            this.select_all(this.active_pane, cx)
        });
        let root = on::<InvertSelection>(root, cx, |this, _, cx| {
            this.invert_selection(this.active_pane, cx)
        });
        let root = on::<ImportList>(root, cx, |this, window, cx| {
            this.action_import_list(this.active_pane, window, cx)
        });
        let root = on::<OpenSelected>(root, cx, |this, window, cx| {
            this.open_selected(this.active_pane, window, cx)
        });
        let root = on::<GoBack>(root, cx, |this, window, cx| {
            this.go_back(this.active_pane, window, cx)
        });
        let root = on::<NewFolder>(root, cx, |this, window, cx| {
            this.action_new_folder(this.active_pane, window, cx)
        });
        let root = on::<RenameSelected>(root, cx, |this, window, cx| {
            this.action_rename(this.active_pane, window, cx)
        });
        let root = on::<DeleteSelected>(root, cx, |this, window, cx| {
            // Khung Máy tính không có thao tác xóa; trong thùng rác thì "xóa" là xóa vĩnh viễn.
            if this.active_pane == PaneKind::Drive {
                if this.area == DriveArea::Trash {
                    this.action_delete_forever(window, cx)
                } else {
                    this.action_trash(window, cx)
                }
            }
        });

        // ── Riêng khung Drive / Máy tính ──
        let root = on::<DownloadSelected>(root, cx, |this, window, cx| {
            this.action_download(window, cx)
        });
        let root = on::<ShareSelected>(root, cx, |this, window, cx| this.action_share(window, cx));
        let root = on::<UploadFiles>(root, cx, |this, window, cx| {
            this.action_upload(false, window, cx)
        });
        let root = on::<UploadFolders>(root, cx, |this, window, cx| {
            this.action_upload(true, window, cx)
        });
        let root = on::<UploadToDrive>(root, cx, |this, window, cx| {
            this.action_upload_local(window, cx)
        });
        let root =
            on::<RestoreSelected>(root, cx, |this, window, cx| this.action_restore(window, cx));
        let root = on::<DeleteForever>(root, cx, |this, window, cx| {
            this.action_delete_forever(window, cx)
        });
        let root = on::<EmptyTrash>(root, cx, |this, window, cx| {
            this.action_empty_trash(window, cx)
        });

        // ── Con trỏ bàn phím ──
        let root = on::<CursorUp>(root, cx, |this, _, cx| {
            this.move_cursor(Step::Up, false, cx)
        });
        let root = on::<CursorDown>(root, cx, |this, _, cx| {
            this.move_cursor(Step::Down, false, cx)
        });
        let root = on::<CursorPageUp>(root, cx, |this, _, cx| {
            this.move_cursor(Step::PageUp, false, cx)
        });
        let root = on::<CursorPageDown>(root, cx, |this, _, cx| {
            this.move_cursor(Step::PageDown, false, cx)
        });
        let root = on::<CursorFirst>(root, cx, |this, _, cx| {
            this.move_cursor(Step::First, false, cx)
        });
        let root = on::<CursorLast>(root, cx, |this, _, cx| {
            this.move_cursor(Step::Last, false, cx)
        });
        let root = on::<ExtendUp>(root, cx, |this, _, cx| this.move_cursor(Step::Up, true, cx));
        let root = on::<ExtendDown>(root, cx, |this, _, cx| {
            this.move_cursor(Step::Down, true, cx)
        });
        let root = on::<ExtendPageUp>(root, cx, |this, _, cx| {
            this.move_cursor(Step::PageUp, true, cx)
        });
        let root = on::<ExtendPageDown>(root, cx, |this, _, cx| {
            this.move_cursor(Step::PageDown, true, cx)
        });
        let root = on::<ExtendFirst>(root, cx, |this, _, cx| {
            this.move_cursor(Step::First, true, cx)
        });
        on::<ExtendLast>(root, cx, |this, _, cx| {
            this.move_cursor(Step::Last, true, cx)
        })
    }

    /// Esc: đóng menu phủ, rời ô nhập (xóa từ khóa), hoặc bỏ chọn.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.account_menu_open || self.smart_menu_open {
            self.account_menu_open = false;
            self.smart_menu_open = false;
        } else if let Some(kind) = [PaneKind::Drive, PaneKind::Local]
            .into_iter()
            .find(|kind| self.pane_search(*kind).focus_handle(cx).is_focused(window))
        {
            self.reset_search(kind, window, cx);
            self.focus_handle.focus(window, cx);
        } else if self.link_input.focus_handle(cx).is_focused(window) {
            self.focus_handle.focus(window, cx);
        } else {
            self.clear_selection(self.active_pane);
        }
        cx.notify();
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kind = self.active_pane;
        if kind == PaneKind::Local && self.local_show_drives {
            return;
        }
        let input = self.pane_search(kind).clone();
        input.update(cx, |input, cx| input.focus(window, cx));
    }

    /// Ctrl/Cmd+L: vào Chế độ Link (nếu chưa) và đặt con trỏ vào ô dán link.
    fn focus_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.link_mode {
            self.toggle_link_mode(window, cx);
        }
        self.active_pane = PaneKind::Drive;
        let input = self.link_input.clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn switch_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.layout.is_dual() {
            return;
        }
        self.active_pane = match self.active_pane {
            PaneKind::Drive => PaneKind::Local,
            PaneKind::Local => PaneKind::Drive,
        };
        self.focus_handle.focus(window, cx);
        cx.notify();
    }
}
