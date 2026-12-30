//! Hộp "Giới thiệu" và ghi chú quyền riêng tư (Google yêu cầu có liên kết chính sách ngay trong app).

pub const DEVELOPER: &str = "peaMark";
pub const WEBSITE_URL: &str = "https://peamark.com";
pub const WEBSITE_LABEL: &str = "peamark.com";
pub const PRIVACY_URL: &str = "https://peamark.com/privacy";
pub const PRIVACY_LABEL: &str = "peamark.com/privacy";
pub const CONTACT_EMAIL: &str = "PeaMarkCloud@gmail.com";

/// Màn hình khi chưa đăng nhập.
pub const WELCOME_TITLE: &str = "Kết nối không gian của bạn";
pub const WELCOME_LINES: [&str; 2] = ["Đăng nhập Google Drive để duyệt file", "và tải lên chỉ bằng một lần kéo thả."];
pub const WELCOME_BUTTON: &str = "Kết nối Google Drive";
pub const WELCOME_HINT: &str = "Đăng nhập an toàn qua Google";
pub const PRIVACY_NOTE: &str = "peaDrive xử lý file Google Drive ngay trên máy bạn và không gửi dữ liệu Drive tới máy chủ nào của peaDrive. Việc peaDrive sử dụng, và chuyển giao cho bất kỳ ứng dụng nào khác, thông tin nhận từ Google API sẽ tuân thủ Chính sách Dữ liệu Người dùng của Dịch vụ API Google (Google API Services User Data Policy), kể cả các yêu cầu Sử dụng Hạn chế (Limited Use).";
pub const PRIVACY_LINK: &str = "Chính sách quyền riêng tư";

pub const CHECK_UPDATE: &str = "Kiểm tra cập nhật";
pub const CHECKING_UPDATE: &str = "Đang kiểm tra…";
