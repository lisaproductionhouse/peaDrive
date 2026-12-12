//! Chế độ Link: dán link chia sẻ Google Drive để xem và tải nội dung của link đó.
//! Khi bật, mọi thao tác sửa / tải lên đều bị khóa (thanh thao tác thu gọn, `action_*` từ chối).

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::MockData;
use crate::i18n::{Key, t};
use crate::state::{PaneKind, SortSpec};

impl PeaDriveApp {
    /// Nút "Link" ở header: bật / tắt Chế độ Link.
    pub(crate) fn toggle_link_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_mode {
            self.exit_link_mode(window, cx);
        } else {
            self.account_menu_open = false;
            self.link_mode = true;
            self.link = None;
            self.drive_list.sort = SortSpec::default();
            self.after_navigation(PaneKind::Drive, window, cx);
        }
    }

    /// Thoát hẳn Chế độ Link và quay về khu vực đang chọn của tài khoản.
    pub(crate) fn exit_link_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_link_mode(window, cx);
        self.drive_list.sort = self.area.default_sort();
        self.after_navigation(PaneKind::Drive, window, cx);
    }

    /// Quên nội dung link và xóa ô dán link (chưa vẽ lại - người gọi tự lo).
    pub(crate) fn leave_link_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.link_mode = false;
        self.link = None;
        self.reset_link_input(window, cx);
    }

    /// Mở link trong ô dán (nút "Mở" hoặc phím Enter).
    /// MOCK: `MockData::open_link` nhận dạng link rồi sinh nội dung giả. Bản thật gọi Drive API
    /// bằng id lấy từ link (và báo lỗi quyền truy cập nếu bị từ chối).
    pub(crate) fn open_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang;
        let url = self.link_input.read(cx).value().to_string();
        match MockData::open_link(&url) {
            Some(session) => {
                self.link = Some(session);
                self.drive_list.sort = SortSpec::default();
                self.after_navigation(PaneKind::Drive, window, cx);
            }
            None => {
                window.push_notification(Notification::error(t(lang, Key::ErrInvalidLink)), cx);
            }
        }
    }
}
