//! Nút trên thanh công cụ, menu chuột phải, kiểm tra trước khi tải / xoá, thả file từ ngoài và nhận diện link.

use peadrive_core::engine::UploadStarted;
use peadrive_core::local::LocalItem;
use peadrive_core::service::{DownloadRequest, DriveEntry, Location};

use crate::dialogs::{self, Dialog};
use crate::drive_pane::{DrivePane, Mode};
use crate::entry::Row;
use crate::local_pane::LocalPane;
use crate::selection::Selection;
use crate::sort::SortPrefs;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub enabled: bool,
    pub tooltip: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolbar {
    pub download: Button,
    pub upload: Button,
    pub mkdir: bool,
    pub open_link: bool,
    pub smart_upload: Button,
}

pub fn toolbar(connected: bool, local: &LocalPane, drive: &DrivePane, local_sort: &SortPrefs, drive_sort: &SortPrefs) -> Toolbar {
    let down = drive.selected(drive_sort).into_iter().filter(|i| i.downloadable()).count();
    let up: Vec<&LocalItem> = local.selected(local_sort).into_iter().filter(|i| !i.is_place()).collect();
    let dirs = up.iter().filter(|i| i.is_dir).count();
    let writable = drive.can_upload_here(connected);
    Toolbar {
        download: Button {
            enabled: connected && down > 0 && local.in_real_folder(),
            tooltip: if local.in_real_folder() { format!("Tải {down} mục về {}", local.path) } else { "Mở một thư mục trên máy để làm nơi lưu".into() },
        },
        upload: Button {
            enabled: writable && !up.is_empty(),
            tooltip: if up.is_empty() { "Chọn file hoặc thư mục bên máy để tải lên".into() } else { format!("Tải {} mục lên thư mục Drive đang mở", up.len()) },
        },
        mkdir: writable,
        open_link: connected,
        smart_upload: Button {
            enabled: dirs > 0,
            tooltip: if dirs > 0 { "Quét thư mục đã chọn và chỉ tải lên các định dạng bạn chọn" } else { "Chọn một thư mục bên khung Máy của tôi để dùng Smart Upload" }.into(),
        },
    }
}

/// Nút chọn ở đầu danh sách (xem [`Selection::toggle_all`]).
pub fn select_toggle<T: Row>(sel: &Selection, visible: &[&T]) -> (bool, bool, &'static str) {
    let real = visible.iter().any(|i| !i.is_place());
    let any = visible.iter().any(|i| !i.is_place() && sel.contains(i.key()));
    (real, any, if any { "Đảo chiều vùng chọn" } else { "Chọn tất cả" })
}

// ───────────────────────── menu chuột phải ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    OpenFolder,
    Upload,
    Reveal,
    OpenInBrowser,
    CopyLink,
    Download,
    Rename,
    Trash,
    DeleteForever,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub action: MenuAction,
    pub label: String,
    pub enabled: bool,
    pub danger: bool,
    pub tooltip: &'static str,
    pub separator_before: bool,
}

pub const NOT_OWNED_HINT: &str = "peaDrive chỉ có quyền sửa, xoá hoặc chia sẻ các mục do chính nó tạo.";

fn entry(action: MenuAction, label: impl Into<String>, enabled: bool) -> MenuItem {
    MenuItem { action, label: label.into(), enabled, danger: false, tooltip: "", separator_before: false }
}

/// `selected` = vùng chọn đang hiển thị của khung máy (đã `press` dòng được chuột phải).
pub fn local_menu(selected: &[&LocalItem], connected: bool) -> Vec<MenuItem> {
    let one = (selected.len() == 1).then(|| selected[0]);
    let real = selected.iter().filter(|i| !i.is_place()).count();
    let mut menu = Vec::new();
    if one.is_some_and(|o| o.is_dir) {
        menu.push(entry(MenuAction::OpenFolder, "Mở thư mục", true));
    }
    let label = if real > 1 { format!("Tải {real} mục lên Google Drive") } else { "Tải lên Google Drive".into() };
    menu.push(entry(MenuAction::Upload, label, real > 0 && connected));
    menu.push(entry(MenuAction::Reveal, "Hiện trong File Explorer", one.is_some_and(|o| !o.is_place())));
    menu
}

/// Sửa / xoá được vùng chọn này không (không ở Link Mode, không phải gốc Bộ nhớ dùng chung, đều do app tạo).
pub fn can_edit(selected: &[&DriveEntry], pane: &DrivePane) -> bool {
    pane.mode != Mode::Link
        && (pane.location != Location::SharedDrives || !pane.crumbs.is_empty())
        && selected.iter().all(|i| i.can_modify)
}

pub fn drive_menu(selected: &[&DriveEntry], pane: &DrivePane) -> Vec<MenuItem> {
    let one = (selected.len() == 1).then(|| selected[0]);
    let mine = selected.iter().all(|i| i.can_modify);
    let hint = if mine { "" } else { NOT_OWNED_HINT };
    let editable = can_edit(selected, pane);
    let guarded = |mut m: MenuItem| {
        m.tooltip = hint;
        m
    };
    let mut menu = Vec::new();
    if let Some(o) = one {
        menu.push(if o.is_dir { entry(MenuAction::OpenFolder, "Mở thư mục", true) } else { entry(MenuAction::OpenInBrowser, "Mở trên Google Drive", true) });
        if pane.mode != Mode::Link {
            menu.push(guarded(entry(MenuAction::CopyLink, "Sao chép link chia sẻ", mine)));
        }
    }
    let label = match one {
        _ if selected.len() > 1 => format!("Tải {} mục về máy", selected.len()),
        Some(o) if o.is_dir => "Tải thư mục về máy".into(),
        _ => "Tải xuống".into(),
    };
    menu.push(entry(MenuAction::Download, label, selected.iter().any(|i| i.downloadable())));
    if one.is_some() {
        menu.push(guarded(entry(MenuAction::Rename, "Đổi tên…", editable)));
    }
    let mut trash = guarded(entry(MenuAction::Trash, "Chuyển vào thùng rác", editable));
    trash.danger = true;
    trash.separator_before = true;
    let mut delete = guarded(entry(MenuAction::DeleteForever, "Xoá vĩnh viễn…", editable));
    delete.danger = true;
    menu.extend([trash, delete]);
    menu
}

// ───────────────────────── tải xuống / tải lên / xoá ─────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadPlan {
    pub items: Vec<DownloadRequest>,
    pub dest_dir: String,
}

/// `Ok(None)`: vùng chọn không có gì tải được. `Err`: hiện hộp thoại.
pub fn plan_download(selected: &[&DriveEntry], local: &LocalPane) -> Result<Option<DownloadPlan>, Dialog> {
    let items: Vec<DownloadRequest> = selected.iter().filter(|i| i.downloadable()).map(|i| DownloadRequest::from(*i)).collect();
    if items.is_empty() {
        return Ok(None);
    }
    if !local.in_real_folder() {
        return Err(dialogs::no_local_folder());
    }
    Ok(Some(DownloadPlan { items, dest_dir: local.path.clone() }))
}

pub fn download_added(count: usize) -> String {
    format!("Đã thêm {count} mục vào hàng đợi tải xuống")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadPlan {
    pub folder_id: String,
    pub paths: Vec<String>,
}

/// Dùng cho nút Tải lên, menu và kéo-thả. `Ok(None)`: không có đường dẫn nào.
pub fn plan_upload(pane: &DrivePane, paths: Vec<String>) -> Result<Option<UploadPlan>, Dialog> {
    if pane.mode == Mode::Link {
        return Err(dialogs::link_mode_upload());
    }
    if pane.location != Location::My && pane.crumbs.is_empty() {
        return Err(dialogs::no_drive_folder());
    }
    Ok((!paths.is_empty()).then(|| UploadPlan { folder_id: pane.folder_id(), paths }))
}

pub const PREPARING_UPLOAD: &str = "Đang chuẩn bị danh sách tải lên…";

/// Kết quả `Service::upload` (khi không cần hỏi thư mục thay thế): (câu thông báo, có phải lỗi).
pub fn upload_message(r: &UploadStarted) -> (String, bool) {
    if !r.warnings.is_empty() {
        return (r.warnings.join(" · "), true);
    }
    let text = match (r.queued, r.skipped) {
        (0, s) if s > 0 => format!("Tất cả {s} file đã có sẵn trên Drive"),
        (0, _) => format!("Đã tạo {} thư mục trên Drive", r.folders),
        (q, 0) => format!("Đã thêm {q} file vào hàng đợi tải lên"),
        (q, s) => format!("Đã thêm {q} file vào hàng đợi tải lên · {s} file đã có trên Drive"),
    };
    (text, false)
}

/// Menu hoặc phím Delete (Shift = xoá vĩnh viễn): hộp thoại xác nhận, hoặc thông báo vì sao không được.
pub fn plan_delete(selected: &[&DriveEntry], pane: &DrivePane, permanent: bool) -> Option<Result<Dialog, &'static str>> {
    if pane.mode == Mode::Link || selected.is_empty() {
        return None;
    }
    Some(if can_edit(selected, pane) { Ok(dialogs::delete(selected.len(), permanent)) } else { Err(NOT_OWNED_HINT) })
}

pub fn delete_done(count: usize, permanent: bool) -> String {
    if permanent {
        format!("Đã xoá vĩnh viễn {count} mục")
    } else {
        format!("Đã chuyển {count} mục vào thùng rác")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropCheck {
    Upload,
    Toast(&'static str),
    Dialog(Dialog),
}

/// Thả file từ Explorer / Finder. Không nhận khi đang mở hộp thoại hoặc app bị chặn (giao diện tự bỏ qua).
pub fn external_drop(over_drive_pane: bool, connected: bool, preparing: bool) -> DropCheck {
    if !over_drive_pane {
        DropCheck::Toast("Hãy thả vào khung Google Drive để tải lên")
    } else if !connected {
        DropCheck::Dialog(dialogs::not_connected_upload())
    } else if preparing {
        DropCheck::Toast("Đang chuẩn bị lượt tải lên trước đó, hãy thả lại sau giây lát")
    } else {
        DropCheck::Upload // tiếp theo: `plan_upload`
    }
}

// ───────────────────────── link ─────────────────────────

pub const BAD_LINK: &str = "Link chưa đúng định dạng Google Drive";

/// Link `drive.google.com` / `docs.google.com`, hoặc chỉ riêng ID (25–60 ký tự). Cũng dùng khi dán ngoài ô nhập.
pub fn looks_like_drive_link(s: &str) -> bool {
    let url = ["drive.google.com/", "docs.google.com/"]
        .iter()
        .any(|host| s.match_indices(host).any(|(i, h)| s[i + h.len()..].chars().next().is_some_and(|c| !c.is_whitespace())));
    url || ((25..=60).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use peadrive_core::local::LocalListing;

    fn drive_entry(id: &str, can_modify: bool, google: bool) -> DriveEntry {
        DriveEntry { id: id.into(), name: id.into(), can_download: true, can_modify, is_google_doc: google, export_ext: google.then_some("docx"), ..Default::default() }
    }

    fn local_at(path: &str) -> LocalPane {
        let mut p = LocalPane::default();
        let t = p.begin_load();
        let folder = LocalItem { name: "Phim".into(), path: "/d/Phim".into(), is_dir: true, size: 0, mod_time: String::new(), kind: None, free: 0, total: 0 };
        p.finish_load(t, LocalListing { current_path: path.into(), parent_path: "::drives".into(), items: vec![folder], free: 0 });
        p
    }

    #[test]
    fn toolbar_rules_and_google_docs_download() {
        let sort = SortPrefs::default();
        let mut local = local_at("/d");
        let mut drive = DrivePane::default();
        let (t, _) = drive.begin_load(false);
        drive.finish_load(t, Ok(vec![drive_entry("doc", false, true)]));
        drive.selection.click(&["doc"], "doc", false, false);
        let bar = toolbar(true, &local, &drive, &sort, &sort);
        assert_eq!(bar.download, Button { enabled: true, tooltip: "Tải 1 mục về /d".into() }, "file Google Docs tải trực tiếp được");
        assert!(!bar.upload.enabled && bar.mkdir && !bar.smart_upload.enabled);
        local.selection.click(&["/d/Phim"], "/d/Phim", false, false);
        let bar = toolbar(true, &local, &drive, &sort, &sort);
        assert!(bar.upload.enabled && bar.smart_upload.enabled);
        assert!(!toolbar(false, &local, &drive, &sort, &sort).upload.enabled);

        let selected = drive.selected(&sort);
        let plan = plan_download(&selected, &local).unwrap().unwrap();
        assert_eq!((plan.items[0].id.as_str(), plan.dest_dir.as_str()), ("doc", "/d"));
        assert_eq!(plan_download(&selected, &local_at("::drives")), Err(dialogs::no_local_folder()));
        let form = DriveEntry { export_ext: None, ..drive_entry("form", true, true) };
        assert_eq!(plan_download(&[&form], &local), Ok(None), "Forms không xuất được");
    }

    #[test]
    fn menus_respect_drive_file_permission() {
        let mine = drive_entry("m", true, false);
        let theirs = drive_entry("t", false, false);
        let pane = DrivePane::default();
        let menu = drive_menu(&[&theirs], &pane);
        for m in &menu {
            let guarded = matches!(m.action, MenuAction::CopyLink | MenuAction::Rename | MenuAction::Trash | MenuAction::DeleteForever);
            assert_eq!(m.enabled, !guarded, "{:?}", m.action);
            assert_eq!(m.tooltip.is_empty(), !guarded);
        }
        assert_eq!(drive_menu(&[&mine, &theirs], &pane)[0].label, "Tải 2 mục về máy");
        assert_eq!(plan_delete(&[&theirs], &pane, false), Some(Err(NOT_OWNED_HINT)));
        assert_eq!(plan_delete(&[&mine], &pane, true).unwrap().unwrap().title, "Xoá vĩnh viễn 1 mục?");
    }

    #[test]
    fn upload_plan_messages_and_drop() {
        let mut pane = DrivePane::default();
        pane.select_location(Location::Trash);
        assert_eq!(plan_upload(&pane, vec!["a".into()]), Err(dialogs::no_drive_folder()));
        pane.select_location(Location::My);
        assert_eq!(plan_upload(&pane, vec!["a".into()]).unwrap().unwrap().folder_id, "root");
        assert_eq!(plan_upload(&pane, vec![]), Ok(None));

        let r = UploadStarted { queued: 2, skipped: 1, ..Default::default() };
        assert_eq!(upload_message(&r).0, "Đã thêm 2 file vào hàng đợi tải lên · 1 file đã có trên Drive");
        let r = UploadStarted { warnings: vec!["x".into(), "y".into()], ..Default::default() };
        assert_eq!(upload_message(&r), ("x · y".into(), true));

        assert_eq!(external_drop(true, true, false), DropCheck::Upload);
        assert!(matches!(external_drop(false, true, false), DropCheck::Toast(_)));
        assert!(matches!(external_drop(true, false, false), DropCheck::Dialog(_)));
    }

    #[test]
    fn drive_links_are_recognised() {
        for ok in ["https://drive.google.com/drive/folders/abc", "docs.google.com/document/d/1/edit", "1AbCdEfGhIjKlMnOpQrStUvWx_-"] {
            assert!(looks_like_drive_link(ok), "{ok}");
        }
        for bad in ["https://drive.google.com/", "https://example.com/x", "ngắn", ""] {
            assert!(!looks_like_drive_link(bad), "{bad}");
        }
    }
}
