//! Cập nhật phiên bản: banner khi có bản mới, màn hình khóa khi bắt buộc cập nhật.
//!
//! MOCK: "tải bản cập nhật" chạy bằng tiến độ giả (`tick_update`, ~6 giây) và "Khởi động lại để hoàn tất"
//! chỉ đặt lại trạng thái. Bản thật: tải bộ cài, kiểm tra chữ ký, chạy trình cập nhật rồi thoát ứng dụng.

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::i18n::{Key, t, update_available, update_done};
use crate::state::UpdateState;

/// Thời gian (giây) của quá trình "tải" giả lập.
const UPDATE_SECONDS: f32 = 6.0;

impl PeaDriveApp {
    /// Cờ bắt buộc cập nhật: khóa toàn bộ thao tác.
    pub(crate) fn is_update_locked(&self) -> bool {
        matches!(self.update, UpdateState::Required(_))
    }

    /// Đặt trạng thái cập nhật (dùng cho các nút giả lập trong hộp thoại Giới thiệu; bản thật do máy chủ báo).
    pub(crate) fn set_update_state(
        &mut self,
        state: UpdateState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update = state;
        self.update_dismissed = false;
        self.update_progress = None;
        self.update_ready = false;
        self.account_menu_open = false;
        self.smart_menu_open = false;
        if self.is_update_locked() {
            // Hộp thoại do `Root` vẽ sẽ nằm TRÊN lớp khóa nên phải đóng hết; đưa tiêu điểm về view gốc
            // để phím gõ không rơi vào ô nhập cũ.
            window.close_all_dialogs(cx);
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    /// "Cập nhật ngay": bắt đầu tải.
    pub(crate) fn start_update(&mut self, cx: &mut Context<Self>) {
        if self.update_progress.is_none() {
            self.update_progress = Some(0.0);
            self.update_ready = false;
        }
        cx.notify();
    }

    /// "Để sau": ẩn banner (chỉ áp dụng cho bản không bắt buộc).
    pub(crate) fn dismiss_update_banner(&mut self, cx: &mut Context<Self>) {
        self.update_dismissed = true;
        cx.notify();
    }

    /// "Khởi động lại để hoàn tất" (MOCK: coi như đã cập nhật xong).
    pub(crate) fn finish_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let version = match &self.update {
            UpdateState::Available(v) | UpdateState::Required(v) => v.clone(),
            UpdateState::UpToDate => return,
        };
        self.update = UpdateState::UpToDate;
        self.update_dismissed = false;
        self.update_progress = None;
        self.update_ready = false;
        window.push_notification(
            Notification::success(update_done(self.lang, &version)),
            cx,
        );
        cx.notify();
    }

    /// "Kiểm tra cập nhật" trong hộp thoại Giới thiệu.
    pub(crate) fn check_for_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang;
        let message = match &self.update {
            UpdateState::UpToDate => t(lang, Key::UpToDateMsg).to_string(),
            UpdateState::Available(v) | UpdateState::Required(v) => update_available(lang, v),
        };
        // Có bản mới mà banner đã bị ẩn thì hiện lại.
        self.update_dismissed = false;
        window.push_notification(Notification::info(message), cx);
        cx.notify();
    }

    /// Một nhịp mô phỏng tiến độ tải. Trả về `true` nếu có thay đổi.
    pub(crate) fn tick_update(&mut self, dt: f32) -> bool {
        match self.update_progress {
            Some(progress) if !self.update_ready => {
                let next = (progress + dt / UPDATE_SECONDS).min(1.0);
                self.update_progress = Some(next);
                if next >= 1.0 {
                    self.update_ready = true;
                }
                true
            }
            _ => false,
        }
    }
}
