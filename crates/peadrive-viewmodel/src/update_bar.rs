//! Thanh "Đã có bản mới": chỉ nhắc khi hàng đợi rảnh; "Bỏ qua bản này" nhớ theo từng phiên bản.

use std::time::Duration;

use peadrive_core::service::UpdateInfo;

/// Kiểm tra lúc mở app rồi mỗi 24 giờ (`Service::check_update(false)`).
pub const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
pub const DOWNLOADING: &str = "Đang tải bản mới trong trình duyệt";
pub const UP_TO_DATE: &str = "Bạn đang dùng bản mới nhất";
pub const CHECK_FAILED: &str = "Không kiểm tra được bản cập nhật";

#[derive(Debug, Clone, Default)]
pub struct UpdateBar {
    info: Option<UpdateInfo>,
    later: bool,
    busy: bool,
}

impl UpdateBar {
    /// Kiểm tra nền. `skipped` = `UiPrefs::skipped_update`.
    pub fn on_check(&mut self, info: UpdateInfo, skipped: Option<&str>) {
        if info.available && info.version.as_deref() != skipped {
            self.info = Some(info);
        }
    }

    /// Nút "Kiểm tra cập nhật" ở hộp Giới thiệu (không xét bản đã bỏ qua). Trả về câu thông báo.
    pub fn on_manual_check(&mut self, info: UpdateInfo) -> String {
        if !info.available {
            return UP_TO_DATE.into();
        }
        let message = format!("Đã có peaDrive {}", info.version.as_deref().unwrap_or(""));
        self.info = Some(info);
        self.later = false;
        message
    }

    /// `active` = số tác vụ còn dang dở.
    pub fn set_busy(&mut self, active: usize) {
        self.busy = active > 0;
    }

    /// (tiêu đề, dòng phụ) khi nên hiện thanh.
    pub fn visible(&self) -> Option<(String, String)> {
        let info = self.info.as_ref().filter(|_| !self.later && !self.busy)?;
        Some((format!("Đã có peaDrive {}", info.version.as_deref().unwrap_or("")), format!("Bạn đang dùng {}", info.current)))
    }

    /// "Tải về": URL để `Service::open_url`; sau đó ẩn thanh.
    pub fn download(&mut self) -> Option<String> {
        let url = self.info.as_ref()?.url.clone();
        self.later = true;
        Some(url)
    }

    pub fn later(&mut self) {
        self.later = true;
    }

    /// "Bỏ qua bản này": trả về phiên bản cần lưu vào tuỳ chọn.
    pub fn skip(&mut self) -> Option<String> {
        self.info.take()?.version
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(available: bool) -> UpdateInfo {
        UpdateInfo {
            available,
            force: false,
            version: Some("0.0.2".into()),
            current: "v0.0.1".into(),
            min_required: None,
            status: "update_available".into(),
            url: "https://x/d".into(),
            notes: String::new(),
        }
    }

    #[test]
    fn hidden_while_busy_later_or_skipped() {
        let mut bar = UpdateBar::default();
        bar.on_check(info(true), Some("0.0.2"));
        assert!(bar.visible().is_none());
        bar.on_check(info(true), None);
        assert_eq!(bar.visible().unwrap().0, "Đã có peaDrive 0.0.2");
        bar.set_busy(1);
        assert!(bar.visible().is_none());
        bar.set_busy(0);
        bar.later();
        assert!(bar.visible().is_none());
        assert_eq!(bar.on_manual_check(info(true)), "Đã có peaDrive 0.0.2");
        assert!(bar.visible().is_some());
        assert_eq!(bar.skip().as_deref(), Some("0.0.2"));
        assert_eq!(bar.on_manual_check(info(false)), UP_TO_DATE);
    }
}
