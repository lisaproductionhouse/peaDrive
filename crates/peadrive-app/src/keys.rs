//! Hành động và phím tắt. Phím tắt và menu chuột phải dùng chung các hành động này;
//! view gốc nhận và xử lý chúng ở `app/commands.rs`.

use gpui_kit::*;

use crate::i18n::{Key, Lang, t};

gpui_kit::actions!(
    peadrive,
    [
        // Toàn ứng dụng
        OpenSettings,
        ShowShortcuts,
        FocusSearch,
        FocusLink,
        ToggleQueue,
        ToggleColumns,
        SwitchPane,
        Dismiss,
        // Trên danh sách tệp
        SelectAll,
        InvertSelection,
        ImportList,
        OpenSelected,
        GoBack,
        NewFolder,
        RenameSelected,
        DeleteSelected,
        DownloadSelected,
        ShareSelected,
        UploadFiles,
        UploadFolders,
        UploadToDrive,
        RestoreSelected,
        DeleteForever,
        EmptyTrash,
        // Con trỏ bàn phím (bản `Extend*` là giữ thêm Shift)
        CursorUp,
        CursorDown,
        CursorPageUp,
        CursorPageDown,
        CursorFirst,
        CursorLast,
        ExtendUp,
        ExtendDown,
        ExtendPageUp,
        ExtendPageDown,
        ExtendFirst,
        ExtendLast,
    ]
);

/// Ngữ cảnh phím của view gốc; hành động chỉ nhận khi tiêu điểm nằm trong view này.
pub const APP_KEY_CONTEXT: &str = "PeaDrive";

/// Phím thao tác trên danh sách: không nhận khi đang gõ trong ô nhập hay đang mở menu.
const LIST_CONTEXT: &str = "PeaDrive && !Input && !PopupMenu";

const MAC: bool = cfg!(target_os = "macos");

/// Tổ hợp với phím bổ trợ chính: Cmd trên macOS, Ctrl trên Windows / Linux.
/// `KeyBinding::new` cần chuỗi `'static` và không hiểu bí danh `secondary-`, nên chọn lúc biên dịch.
macro_rules! secondary {
    ($key:literal) => {
        if MAC {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(bindings());
}

fn bindings() -> Vec<KeyBinding> {
    let app = Some(APP_KEY_CONTEXT);
    let list = Some(LIST_CONTEXT);

    let mut bindings = vec![
        KeyBinding::new(secondary!(","), OpenSettings, app),
        KeyBinding::new("f1", ShowShortcuts, app),
        KeyBinding::new(secondary!("f"), FocusSearch, app),
        KeyBinding::new(secondary!("l"), FocusLink, app),
        KeyBinding::new(secondary!("j"), ToggleQueue, app),
        KeyBinding::new(secondary!("\\"), ToggleColumns, app),
        KeyBinding::new("f6", SwitchPane, app),
        KeyBinding::new("escape", Dismiss, app),
        KeyBinding::new(secondary!("a"), SelectAll, list),
        KeyBinding::new("enter", OpenSelected, list),
        KeyBinding::new("backspace", GoBack, list),
        KeyBinding::new("alt-left", GoBack, list),
        KeyBinding::new(secondary!("shift-n"), NewFolder, list),
        KeyBinding::new("f2", RenameSelected, list),
        KeyBinding::new("delete", DeleteSelected, list),
        KeyBinding::new("up", CursorUp, list),
        KeyBinding::new("down", CursorDown, list),
        KeyBinding::new("pageup", CursorPageUp, list),
        KeyBinding::new("pagedown", CursorPageDown, list),
        KeyBinding::new("home", CursorFirst, list),
        KeyBinding::new("end", CursorLast, list),
        KeyBinding::new("shift-up", ExtendUp, list),
        KeyBinding::new("shift-down", ExtendDown, list),
        KeyBinding::new("shift-pageup", ExtendPageUp, list),
        KeyBinding::new("shift-pagedown", ExtendPageDown, list),
        KeyBinding::new("shift-home", ExtendFirst, list),
        KeyBinding::new("shift-end", ExtendLast, list),
    ];
    if MAC {
        // Thói quen của Finder.
        bindings.extend([
            KeyBinding::new("cmd-backspace", DeleteSelected, list),
            KeyBinding::new("cmd-[", GoBack, list),
            KeyBinding::new("cmd-up", GoBack, list),
        ]);
    }
    bindings
}

/// Nội dung bảng phím tắt (F1): (việc làm, tổ hợp phím theo hệ điều hành đang chạy).
pub fn shortcut_rows(lang: Lang) -> [(Key, &'static str); 17] {
    let pick = |mac: &'static str, other: &'static str| if MAC { mac } else { other };
    [
        (Key::ScMove, "↑ ↓ · PageUp PageDown · Home End"),
        (Key::OpenFolder, "Enter"),
        (Key::ScBack, pick("⌘↑ · ⌫", "Backspace · Alt+←")),
        (Key::SelectAll, pick("⌘A", "Ctrl+A")),
        (Key::ScDismiss, "Esc"),
        (Key::NewFolder, pick("⌘⇧N", "Ctrl+Shift+N")),
        (Key::Rename, "F2"),
        (Key::MoveToTrash, pick("⌘⌫ · ⌦", "Delete")),
        (Key::ScSearch, pick("⌘F", "Ctrl+F")),
        (Key::ScLink, pick("⌘L", "Ctrl+L")),
        (Key::ScQueue, pick("⌘J", "Ctrl+J")),
        (Key::ScColumns, pick("⌘\\", "Ctrl+\\")),
        (Key::ScSwitchPane, "F6"),
        (Key::SettingsTitle, pick("⌘,", "Ctrl+,")),
        (Key::ScContextMenu, pick("⌃Click", t(lang, Key::RightClick))),
        (Key::ScRange, pick("⇧Click · ⌘Click", "Shift+Click · Ctrl+Click")),
        (Key::ScHelp, "F1"),
    ]
}

#[cfg(test)]
mod tests {
    use super::bindings;

    /// `KeyBinding::new` dừng chương trình ngay khi gặp chuỗi phím hay ngữ cảnh sai,
    /// nên chỉ cần dựng được cả bảng là đạt.
    #[test]
    fn every_shortcut_parses() {
        assert!(bindings().len() >= 27);
    }
}
