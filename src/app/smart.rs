//! Smart Upload: bật / dừng theo dõi thư mục. Việc "phát hiện tệp mới" ở bản mock nằm trong
//! `MockData::tick_smart_upload`; bản thật thay bằng bộ theo dõi hệ thống tệp.

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::SmartConfig;
use crate::i18n::{Key, smart_started, smart_stopped, t};

impl PeaDriveApp {
    pub(crate) fn toggle_smart_menu(&mut self, cx: &mut Context<Self>) {
        self.smart_menu_open = !self.smart_menu_open;
        if self.smart_menu_open {
            self.account_menu_open = false;
        }
        cx.notify();
    }

    /// Nơi đến trên Drive của các tệp Smart Upload: thư mục đang mở trong "Drive của tôi",
    /// ví dụ "Drive của tôi › Footage 2026 › Hanoi Shoot".
    pub(crate) fn my_drive_dest_label(&self) -> String {
        let mut parts = vec![t(self.lang, Key::NavMyDrive).to_string()];
        for id in &self.my_path {
            if let Some(item) = self.data.drive_item(*id) {
                parts.push(item.name.clone());
            }
        }
        parts.join(" › ")
    }

    /// Bấm "Bắt đầu theo dõi" trong modal. Trả về `false` (giữ modal mở) nếu cấu hình chưa hợp lệ.
    pub(crate) fn start_smart_upload(
        &mut self,
        config: SmartConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let lang = self.lang;
        let Some(source) = config.source.filter(|s| !s.trim().is_empty()) else {
            window.push_notification(Notification::warning(t(lang, Key::ErrNoSource)), cx);
            return false;
        };
        if config.kinds.is_empty() {
            window.push_notification(Notification::warning(t(lang, Key::ErrNoFormat)), cx);
            return false;
        }
        let dest = self.my_drive_dest_label();
        if !self.data.add_watch(source.clone(), config.kinds, dest) {
            window.push_notification(Notification::warning(t(lang, Key::ErrAlreadyWatching)), cx);
            return false;
        }
        window.push_notification(Notification::success(smart_started(lang, &source)), cx);
        cx.notify();
        true
    }

    /// Dừng theo dõi một thư mục (các tác vụ đã đưa vào hàng đợi vẫn giữ nguyên).
    pub(crate) fn stop_watch(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang;
        let path = self
            .data
            .watches
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.path.clone());
        self.data.stop_watch(id);
        if let Some(path) = path {
            window.push_notification(Notification::info(smart_stopped(lang, &path)), cx);
        }
        cx.notify();
    }

    pub(crate) fn stop_all_watches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang;
        let paths: Vec<String> = self.data.watches.iter().map(|w| w.path.clone()).collect();
        self.data.stop_all_watches();
        self.smart_menu_open = false;
        for path in paths {
            window.push_notification(Notification::info(smart_stopped(lang, &path)), cx);
        }
        cx.notify();
    }
}
