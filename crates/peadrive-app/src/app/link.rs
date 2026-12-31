//! Link Drive: dán link chia sẻ Google Drive để làm việc với nội dung của link đó. Bật / tắt bằng cụm
//! chuyển nguồn trên header; link đã mở được giữ lại khi chuyển qua lại. Danh sách và mọi thao
//! tác giống "Drive của tôi": chỉ bị khóa khi link không cho quyền.


use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::LinkSession;
use peadrive_core::service::MyDriveSpot;
use crate::i18n::{Key, t};
use crate::state::{DriveArea, Connection, PaneKind, SortSpec};

impl PeaDriveApp {
    /// Chuyển nguồn của khung Drive: "Drive của tôi" (`false`) hoặc Link Drive (`true`).
    pub(crate) fn set_link_mode(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Cụm chuyển nguồn nằm trên header, nhưng bấm vào đó vẫn là làm việc với khung Drive.
        self.set_active_pane(PaneKind::Drive, cx);
        if self.link_mode == on {
            return;
        }
        if on {
            self.account_menu_open = false;
            self.smart_menu_open = false;
            self.link_mode = true;
            self.drive_list.sort = SortSpec::default();
        } else {
            self.leave_link_mode(window, cx);
            self.drive_list.sort = self.area.default_sort();
        }
        self.after_navigation(PaneKind::Drive, window, cx);
    }

    /// Chuyển sang Link Drive và đặt con trỏ vào ô dán link.
    pub(crate) fn focus_link_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_link_mode(true, window, cx);
        self.active_pane = PaneKind::Drive;
        let input = self.link_input.clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// Rời Link Drive nhưng giữ link đã mở để quay lại (chưa vẽ lại - người gọi tự lo).
    pub(crate) fn leave_link_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.link_mode = false;
        self.release_focus(&self.link_input.clone(), window, cx);
    }

    /// Quên hẳn link (đổi tài khoản: quyền trên link phụ thuộc tài khoản đang dùng).
    pub(crate) fn forget_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.link_mode = false;
        self.set_link(None);
        self.link_error = None;
        self.link_owned_only = false;
        self.reset_link_input(window, cx);
    }

    /// Link đang hiển thị (`None` khi đang ở "Drive của tôi" hoặc chưa mở link nào).
    pub(crate) fn active_link(&self) -> Option<&LinkSession> {
        self.link.as_ref().filter(|_| self.link_mode)
    }

    /// Mỗi lần đổi link đều tăng số lượt: danh sách được dựng lại, kết quả đến muộn bị bỏ.
    fn set_link(&mut self, link: Option<LinkSession>) {
        self.link = link;
        self.link_serial += 1;
        self.link_loading = false;
    }

    /// Mở link trong ô dán (nút mũi tên hoặc phím Enter). Lỗi hiện ngay dưới ô.
    /// MOCK: `MockData::mount_link` sinh nội dung giả. Bản thật gọi Drive API bằng id lấy từ link (và
    /// báo lỗi quyền truy cập nếu bị từ chối).
    /// Link trỏ vào Drive của chính mình (như bản cũ): mở đúng vị trí trong "Drive của tôi"
    /// và đánh dấu tệp được trỏ tới.
    fn open_in_my_drive(
        &mut self,
        spot: MyDriveSpot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.link_loading = false;
        // Người dùng đã rời Link Drive trong lúc chờ thì thôi.
        if !self.link_mode {
            return;
        }
        self.release_focus(&self.link_input.clone(), window, cx);
        self.link_mode = false;
        self.area = DriveArea::MyDrive;
        let folders = spot.crumbs.into_iter().map(|c| (c.id, c.name)).collect();
        self.my_path = self.data.insert_folder_path(folders);
        self.drive_list.sort = self.area.default_sort();
        self.after_navigation(PaneKind::Drive, window, cx);
        self.reveal = spot.select;
    }

    pub(crate) fn open_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Đang nạp link trước thì bỏ qua: bấm lặp không làm spinner quay lại từ đầu.
        if !self.link_mode || self.link_loading {
            return;
        }
        self.set_active_pane(PaneKind::Drive, cx);
        let url = self.link_input.read(cx).value().trim().to_string();
        let problem = if url.is_empty() {
            Some(Key::ErrInvalidLink)
        } else if self.connection != Connection::Ready {
            Some(Key::ErrOffline)
        } else {
            None
        };
        self.link_error = problem.map(|key| t(self.lang, key).into());
        // Link hỏng / mất mạng: giữ nguyên link đang xem.
        if problem.is_some() {
            cx.notify();
            return;
        }

        self.set_link(None);
        self.link_loading = true;
        let serial = self.link_serial;
        self.after_navigation(PaneKind::Drive, window, cx);

        self.call_account(
            window,
            cx,
            move |s| async move { s.open_link(&url).await },
            move |this, result, window, cx| {
                // Đã đổi link / tài khoản trong lúc chờ: bỏ kết quả cũ.
                if this.link_serial != serial {
                    return;
                }
                let target = match result {
                    Ok(target) => target,
                    Err(err) => {
                        this.link_loading = false;
                        this.link_error = Some(this.core_error(&err, window, cx).into());
                        return;
                    }
                };
                if let Some(spot) = target.my_drive {
                    this.open_in_my_drive(spot, window, cx);
                    return;
                }
                let is_folder = target.entry.is_dir;
                let root = this.data.mount_link(target.entry);
                this.set_link(Some(LinkSession {
                    root,
                    is_folder,
                    path: Vec::new(),
                }));
                this.link_owned_only = false;
                // Nạp xong mà người dùng đã chuyển sang khu vực khác thì không cướp tiêu điểm của họ.
                if this.link_mode {
                    this.release_focus(&this.link_input.clone(), window, cx);
                    this.drive_list.sort = SortSpec::default();
                    this.after_navigation(PaneKind::Drive, window, cx);
                }
            },
        );
    }

    /// Nút "Dán từ bộ nhớ tạm" ở màn hình chờ: điền link vào ô rồi mở luôn.
    pub(crate) fn paste_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let clipboard = cx.read_from_clipboard().and_then(|item| item.text());
        let Some(line) = clipboard
            .as_deref()
            .and_then(|text| text.lines().map(str::trim).find(|line| !line.is_empty()))
        else {
            return;
        };
        let line = line.to_string();
        self.link_input
            .update(cx, |input, cx| input.set_value(line, window, cx));
        self.open_link(window, cx);
    }
}
