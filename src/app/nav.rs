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
            PaneKind::Drive => self.drive_open_folder(id),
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

    fn drive_open_folder(&mut self, id: u32) -> bool {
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
                let path = self.data.path_to(id);
                // Thư mục thuộc cây nào do mục ở NGOÀI CÙNG quyết định: trong thư mục của tôi có thể
                // có mục người khác tạo, và ngược lại.
                let in_my_drive = path
                    .first()
                    .and_then(|root| self.data.drive_item(*root))
                    .is_none_or(|root| root.owner.is_me());
                if in_my_drive {
                    self.area = DriveArea::MyDrive;
                    self.my_path = path;
                } else {
                    self.area = DriveArea::SharedWithMe;
                    self.shared_path = path;
                }
                self.drive_list.sort = self.area.default_sort();
            }
        }
        true
    }

    /// Nút Quay lại: lên thư mục cha; ở gốc ổ đĩa (khung Máy tính) thì về danh sách ổ đĩa.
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
        self.clear_selection(kind);
        self.pane_list_mut(kind).scroll = UniformListScrollHandle::new();
        self.reset_search(kind, window, cx);
        cx.notify();
    }
}
