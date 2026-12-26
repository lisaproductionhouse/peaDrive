//! Chế độ Link: dán link chia sẻ Google Drive để xem và tải nội dung của link đó.
//! Khi bật, mọi thao tác sửa / tải lên đều bị khóa (thanh thao tác thu gọn, `action_*` từ chối).

use std::time::Duration;

use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::{LinkSession, MockData};
use crate::i18n::Key;
use crate::state::{Connection, PaneKind, SortSpec};

/// Thời gian "tải" giả lập khi mở một link.
const LINK_LATENCY: Duration = Duration::from_millis(600);

impl PeaDriveApp {
    /// Nút "Link" ở header: bật / tắt Chế độ Link.
    pub(crate) fn toggle_link_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_mode {
            self.exit_link_mode(window, cx);
        } else {
            self.account_menu_open = false;
            self.smart_menu_open = false;
            self.link_mode = true;
            self.set_link(None);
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
        self.set_link(None);
        self.link_error = None;
        self.reset_link_input(window, cx);
    }

    /// Mỗi lần đổi nội dung link đều tăng số lượt: danh sách được dựng lại, kết quả đến muộn bị bỏ.
    fn set_link(&mut self, link: Option<LinkSession>) {
        self.link = link;
        self.link_serial += 1;
        self.link_loading = false;
    }

    /// Mở link trong ô dán (nút "Mở" hoặc phím Enter). Lỗi hiện ngay dưới ô.
    /// MOCK: `MockData::open_link` nhận dạng link rồi sinh nội dung giả. Bản thật gọi Drive API
    /// bằng id lấy từ link (và báo lỗi quyền truy cập nếu bị từ chối).
    pub(crate) fn open_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.link_mode || self.link_loading {
            return;
        }
        let url = self.link_input.read(cx).value().trim().to_string();
        let session = MockData::open_link(&url);
        self.link_error = match &session {
            None => Some(Key::ErrInvalidLink),
            Some(_) if self.connection != Connection::Ready => Some(Key::ErrOffline),
            Some(_) => None,
        };
        let (Some(session), None) = (session, self.link_error) else {
            cx.notify();
            return;
        };

        self.set_link(None);
        self.link_loading = true;
        let serial = self.link_serial;
        self.after_navigation(PaneKind::Drive, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LINK_LATENCY).await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Đã thoát Chế độ Link hoặc mở link khác trong lúc chờ: bỏ kết quả này.
                if this.link_serial == serial {
                    this.set_link(Some(session));
                    this.drive_list.sort = SortSpec::default();
                    this.after_navigation(PaneKind::Drive, window, cx);
                }
            });
        })
        .detach();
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
