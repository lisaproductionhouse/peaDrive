//! Tài khoản, dung lượng Drive và chấm trạng thái.

use peadrive_core::auth::AccountInfo;
use peadrive_core::drive::model::About;
use peadrive_core::service::Readiness;

use crate::format;

pub const LOGIN_OPENED: &str = "Đã mở trang đăng nhập Google trong trình duyệt";
pub const LOGIN_DONE: &str = "Đã kết nối Google Drive";

pub fn switched(email: &str) -> String {
    format!("Đã chuyển sang {email}")
}

/// `SwitchOutcome::ReloginRequired`: báo (lỗi) rồi mở đăng nhập.
pub fn session_expired(email: &str) -> String {
    format!("Phiên đăng nhập của {email} đã hết hạn — hãy đăng nhập lại tài khoản này")
}

/// (nhãn, tooltip) của nút tài khoản.
pub fn account_button(account: Option<&AccountInfo>) -> (String, String) {
    let Some(a) = account else {
        return ("Kết nối Google Drive".into(), "Đăng nhập Google Drive".into());
    };
    let label = [&a.email, &a.name].into_iter().find(|s| !s.is_empty()).map_or_else(|| "Google Drive".into(), Clone::clone);
    let tooltip = if a.name.is_empty() { "Quản lý kết nối".into() } else { format!("{} · Quản lý kết nối", a.name) };
    (label, tooltip)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaLevel {
    Normal,
    /// ≥ 80 %
    Warn,
    /// ≥ 95 %
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaView {
    /// `None` = không giới hạn (ẩn thanh).
    pub percent: Option<f32>,
    pub level: QuotaLevel,
    pub text: String,
    pub tooltip: String,
}

/// Thanh dung lượng ở thanh bên; `None` = ẩn (chưa có số liệu).
pub fn side_quota(about: &About) -> Option<QuotaView> {
    if about.storage_usage == 0 {
        return None;
    }
    let used = format::bytes(about.storage_usage);
    let limit = about.storage_limit.filter(|l| *l > 0);
    let percent = limit.map(|l| (about.storage_usage as f64 / l as f64 * 100.0).min(100.0) as f32);
    Some(QuotaView {
        percent,
        level: match percent {
            Some(p) if p >= 95.0 => QuotaLevel::Critical,
            Some(p) if p >= 80.0 => QuotaLevel::Warn,
            _ => QuotaLevel::Normal,
        },
        text: match limit {
            Some(l) => format!("{used} / {}", format::bytes(l)),
            None => format!("{used} đã dùng"),
        },
        tooltip: match percent {
            Some(p) => format!("{p:.1}% dung lượng Drive đã dùng"),
            None => "Dung lượng Drive đã dùng".into(),
        },
    })
}

/// Chữ ở thanh trạng thái: "Drive: 1,2 GB / 15,0 GB".
pub fn status_quota(about: &About) -> String {
    if about.storage_usage == 0 {
        return String::new();
    }
    let used = format::bytes(about.storage_usage);
    match about.storage_limit.filter(|l| *l > 0) {
        Some(l) => format!("Drive: {used} / {}", format::bytes(l)),
        None => format!("Drive: {used} đã dùng"),
    }
}

/// Tooltip chấm trạng thái (xanh khi `Some(Ready)`, đỏ còn lại). `None` = gọi lõi thất bại.
pub fn readiness_tooltip(r: Option<Readiness>) -> &'static str {
    match r {
        Some(Readiness::Ready) => "Sẵn sàng",
        Some(Readiness::NotSignedIn) => "Chưa sẵn sàng: Chưa đăng nhập Google Drive",
        Some(Readiness::Offline) => "Chưa sẵn sàng: Không kết nối được tới Google Drive",
        None => "Chưa sẵn sàng: Không liên lạc được với ứng dụng",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_levels_and_labels() {
        let about = |usage, limit| About { email: String::new(), display_name: String::new(), storage_limit: limit, storage_usage: usage };
        assert_eq!(side_quota(&about(0, Some(10))), None);
        let q = side_quota(&about(81, Some(100))).unwrap();
        assert_eq!((q.level, q.text.as_str(), q.tooltip.as_str()), (QuotaLevel::Warn, "81 B / 100 B", "81.0% dung lượng Drive đã dùng"));
        assert_eq!(side_quota(&about(96, Some(100))).unwrap().level, QuotaLevel::Critical);
        assert_eq!(side_quota(&about(5, None)).unwrap().text, "5 B đã dùng");
        assert_eq!(status_quota(&about(5, None)), "Drive: 5 B đã dùng");
        let me = AccountInfo { id: "a".into(), email: "a@x.vn".into(), name: "An".into() };
        assert_eq!(account_button(Some(&me)), ("a@x.vn".into(), "An · Quản lý kết nối".into()));
    }
}
