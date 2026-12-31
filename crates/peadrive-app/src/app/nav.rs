//! Điều hướng: đổi khu vực, đi vào / ra thư mục, nhảy tới một mắt xích của breadcrumb, đổi ổ đĩa.
//! Ở Chế độ Link, "thư mục đang mở" của khung Drive là đường dẫn bên trong nội dung của link.

use gpui_kit::*;

use super::PeaDriveApp;
use crate::state::{DriveArea, PaneKind};

impl PeaDriveApp {
    /// Khung Drive còn thư mục cha để quay lại không?
    pub(crate) fn drive_can_go_back(&self) -> bool {
        !self.current_drive_path().is_empty()
    }

    /// Chọn một khu vực ở cột trái. Đang ở Chế độ Link thì tự thoát chế độ đó.
    pub(crate) fn set_area(&mut self, area: DriveArea, window: &mut Window, cx: &mut Context<Self>) {
        let was_link = self.link_mode;
        if was_link {
            self.leave_link_mode(window, cx);
        }
        if self.area == area && !was_link {
            return;
        }
        self.area = area;
        self.drive_list.sort = area.default_sort();
        self.after_navigation(PaneKind::Drive, window, cx);
    }

    /// Mở một thư mục (nhấp đúp). Ở khu vực phẳng (Có dấu sao, Bộ nhớ) thì nhảy tới vị trí thật của nó.
    pub(crate) fn open_folder(
        &mut self,
        kind: PaneKind,
        id: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opened = match kind {
            PaneKind::Drive => self.drive_open_folder(id, window, cx),
            PaneKind::Local => {
                if self.local_show_drives {
                    return;
                }
                self.local_path.push(id);
                true
            }
        };
        if opened {
            self.after_navigation(kind, window, cx);
        }
    }

    fn drive_open_folder(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Chế độ Link chỉ đi trong nội dung của link, không đụng tới đường dẫn của tài khoản.
        if self.link_mode {
            let Some(link) = self.link.as_mut() else {
                return false;
            };
            link.path.push(id);
            return true;
        }
        match self.area {
            DriveArea::MyDrive => self.my_path.push(id),
            DriveArea::SharedWithMe => self.shared_path.push(id),
            // Thư mục trong thùng rác phải khôi phục rồi mới mở được.
            DriveArea::Trash => return false,
            DriveArea::Starred | DriveArea::Storage => {
                self.jump_to_folder(id, window, cx);
                return false;
            }
        }
        true
    }

    /// Nút Quay lại: lên thư mục cha; ở gốc ổ đĩa (khung Máy tính) thì về danh sách ổ đĩa.
    /// Mở một thư mục từ "Có gắn dấu sao" / "Bộ nhớ": nhảy tới đúng vị trí thật của nó.
    fn jump_to_folder(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.data.drive_item(id) else {
            return;
        };
        let drive_id = item.drive_id.clone();
        let mine = item.owner.is_me();
        let from = self.area;
        self.call_account(
            window,
            cx,
            move |s| async move { s.locate(&drive_id).await },
            move |this, result, window, cx| {
                let crumbs = match result {
                    Ok(crumbs) => crumbs,
                    Err(err) => return this.notify_error(&err, window, cx),
                };
                // Người dùng đã chuyển đi chỗ khác trong lúc chờ thì thôi.
                if this.link_mode || this.area != from {
                    return;
                }
                if let Some(crumbs) = crumbs {
                    let folders = crumbs.into_iter().map(|c| (c.id, c.name)).collect();
                    this.my_path = this.data.insert_folder_path(folders);
                    this.area = DriveArea::MyDrive;
                } else if mine {
                    this.my_path = vec![id];
                    this.area = DriveArea::MyDrive;
                } else {
                    this.shared_path = vec![id];
                    this.area = DriveArea::SharedWithMe;
                }
                this.drive_list.sort = this.area.default_sort();
                this.after_navigation(PaneKind::Drive, window, cx);
            },
        );
    }

    pub(crate) fn go_back(&mut self, kind: PaneKind, window: &mut Window, cx: &mut Context<Self>) {
        match kind {
            PaneKind::Drive => {
                let popped = if self.link_mode {
                    self.link.as_mut().and_then(|link| link.path.pop())
                } else {
                    match self.area {
                        DriveArea::MyDrive => self.my_path.pop(),
                        DriveArea::SharedWithMe => self.shared_path.pop(),
                        _ => None,
                    }
                };
                // Đang ở gốc: giữ nguyên vùng chọn và từ khóa.
                if popped.is_none() {
                    return;
                }
            }
            PaneKind::Local => {
                if self.local_show_drives {
                    return;
                }
                if self.local_path.pop().is_none() {
                    self.local_show_drives = true;
                }
            }
        }
        self.after_navigation(kind, window, cx);
    }

    /// Bấm một mắt xích của breadcrumb: cắt đường dẫn còn `depth` thư mục (0 = gốc).
    pub(crate) fn go_to_depth(
        &mut self,
        kind: PaneKind,
        depth: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match kind {
            PaneKind::Drive => {
                if self.link_mode {
                    let Some(link) = self.link.as_mut() else {
                        return;
                    };
                    link.path.truncate(depth);
                } else {
                    match self.area {
                        DriveArea::MyDrive => self.my_path.truncate(depth),
                        DriveArea::SharedWithMe => self.shared_path.truncate(depth),
                        _ => return,
                    }
                }
            }
            PaneKind::Local => {
                self.local_path.truncate(depth);
                self.local_show_drives = false;
            }
        }
        self.after_navigation(kind, window, cx);
    }

    pub(crate) fn local_open_volume(
        &mut self,
        volume: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.local_volume = volume;
        self.local_path.clear();
        self.local_show_drives = false;
        self.after_navigation(PaneKind::Local, window, cx);
    }

    /// Mở thẳng một thư mục trên máy (lối tắt Desktop, Downloads...).
    pub(crate) fn local_open_path(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((volume, folders)) = self.data.locate_local(path) {
            self.local_volume = volume;
            self.local_path = folders;
            self.local_show_drives = false;
            self.after_navigation(PaneKind::Local, window, cx);
        }
    }

    /// Lối tắt "Ổ đĩa" của khung Máy tính.
    pub(crate) fn local_toggle_drives(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.local_show_drives = !self.local_show_drives;
        self.after_navigation(PaneKind::Local, window, cx);
    }

    /// Sau mỗi lần đổi vị trí: bỏ vùng chọn, cuộn về đầu và xóa ô tìm kiếm của khung đó.
    pub(crate) fn after_navigation(
        &mut self,
        kind: PaneKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == PaneKind::Drive {
            self.reveal = None;
        }
        self.clear_selection(kind);
        self.pane_list_mut(kind).scroll = UniformListScrollHandle::new();
        self.reset_search(kind, window, cx);
        // Hiện ngay dữ liệu đang có, đồng thời nạp lại từ lõi.
        match kind {
            PaneKind::Drive => self.refresh_listing(window, cx),
            PaneKind::Local => self.refresh_local(window, cx),
        }
        cx.notify();
    }
}
