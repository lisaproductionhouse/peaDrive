//! Nội dung các hộp thoại xác nhận / thông báo (chép nguyên văn bản cũ để giữ bản dịch). Giao diện vẽ bằng hộp thoại của mình.
//! Phím Esc / bấm ra ngoài = nút huỷ; Enter = nút đồng ý.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
    pub title: String,
    pub message: String,
    pub ok: &'static str,
    /// `None` = chỉ có một nút.
    pub cancel: Option<&'static str>,
    pub danger: bool,
    /// Có ô nhập, với giá trị ban đầu. Giá trị trả về được cắt khoảng trắng; rỗng = bỏ.
    pub input: Option<String>,
}

impl Dialog {
    fn confirm(title: impl Into<String>, message: impl Into<String>, ok: &'static str) -> Self {
        Self { title: title.into(), message: message.into(), ok, cancel: Some("Huỷ"), danger: false, input: None }
    }

    fn alert(title: &str, message: &str) -> Self {
        Self { cancel: None, ..Self::confirm(title, message, "Đã hiểu") }
    }

    fn danger(self) -> Self {
        Self { danger: true, ..self }
    }
}

pub fn not_connected_upload() -> Dialog {
    Dialog::alert("Chưa kết nối Google Drive", "Vui lòng kết nối tài khoản Google Drive trước khi tải lên.")
}
pub fn not_connected_link() -> Dialog {
    Dialog::alert("Chưa kết nối Google Drive", "Vui lòng kết nối tài khoản Google Drive trước khi mở link.")
}
pub fn not_connected_smart_upload() -> Dialog {
    Dialog::alert("Chưa kết nối Google Drive", "Hãy kết nối Google Drive trước khi dùng Smart Upload.")
}
pub fn link_mode_upload() -> Dialog {
    Dialog::alert("Không thể tải lên ở chế độ Link", "Chế độ Link chỉ để xem và tải xuống. Hãy chuyển về Drive của tôi để tải lên.")
}
pub fn no_drive_folder() -> Dialog {
    Dialog::alert("Chưa chọn thư mục Drive", "Hãy mở một thư mục trên Google Drive làm nơi tải lên.")
}
pub fn no_local_folder() -> Dialog {
    Dialog::alert("Chưa chọn nơi lưu", "Hãy mở một thư mục bên khung \"Máy của bạn\" (ví dụ ổ D: hoặc Downloads) rồi tải về lại.")
}

/// `UploadStarted::needs_fallback`: hỏi trước, đồng ý thì gọi lại `Service::upload(.., use_fallback = true)`.
pub fn upload_fallback(blocked: &str, destination: &str) -> Dialog {
    Dialog::confirm(
        "Thư mục này không do peaDrive tạo",
        format!("peaDrive chỉ ghi được vào “Drive của tôi” và các thư mục do chính nó tạo (quyền drive.file), nên không tải lên thẳng vào “{blocked}” được. Tải lên “{destination}” thay thế? Sau đó bạn có thể kéo các mục sang đúng chỗ trên Google Drive."),
        "Tải lên thư mục thay thế",
    )
}

pub fn delete(count: usize, permanent: bool) -> Dialog {
    if permanent {
        Dialog::confirm(
            format!("Xoá vĩnh viễn {count} mục?"),
            "Hành động này không thể hoàn tác. Các mục này sẽ bị xoá vĩnh viễn khỏi Google Drive để giải phóng dung lượng.",
            "Xoá vĩnh viễn",
        )
        .danger()
    } else {
        Dialog::confirm(
            format!("Chuyển {count} mục vào thùng rác?"),
            "Có thể khôi phục các mục này trong thùng rác Google Drive.",
            "Chuyển vào thùng rác",
        )
        .danger()
    }
}

pub fn share_link(name: &str) -> Dialog {
    Dialog::confirm("Tạo link chia sẻ?", format!("Bất kỳ ai có link đều xem được \"{name}\"."), "Tạo & sao chép link")
}

/// Đổi tên: nếu tên trả về trùng tên cũ thì không làm gì. Nên bôi đen sẵn phần trước đuôi file.
pub fn rename(name: &str) -> Dialog {
    Dialog { input: Some(name.to_string()), ..Dialog::confirm("Đổi tên", "", "Lưu") }
}

pub fn new_folder() -> Dialog {
    Dialog { input: Some(String::new()), ..Dialog::confirm("Tạo thư mục trên Drive", "", "Tạo") }
}

pub fn sign_out(who: &str) -> Dialog {
    Dialog::confirm(
        format!("Đăng xuất {who}?"),
        "peaDrive sẽ xoá phiên đăng nhập của tài khoản này trên máy này. Các tài khoản khác vẫn giữ nguyên; tác vụ đang chạy của tài khoản này sẽ được tạm dừng.",
        "Đăng xuất",
    )
    .danger()
}

pub fn cancel_all() -> Dialog {
    Dialog { cancel: Some("Không"), ..Dialog::confirm("Huỷ mọi tác vụ đang chờ và đang chạy?", "", "Huỷ tất cả").danger() }
}

pub fn stop_smart_upload() -> Dialog {
    Dialog { cancel: Some("Không"), ..Dialog::confirm("Dừng theo dõi thư mục này?", "Các file đã vào hàng đợi vẫn tiếp tục tải lên.", "Dừng") }
}

/// "Tiếp tục phiên làm việc trước?" — bốn nút: `Bỏ các tác vụ này` (Discard), `Để sau` (Later, cũng là Esc),
/// `Luôn tự tiếp tục` (`set_auto_resume(true)` rồi Resume), `Tiếp tục` (Resume, nút chính).
pub const RESUME_TITLE: &str = "Tiếp tục phiên làm việc trước?";
pub const RESUME_BUTTONS: [&str; 4] = ["Bỏ các tác vụ này", "Để sau", "Luôn tự tiếp tục", "Tiếp tục"];

pub fn resume_message(count: usize, bytes_left: u64) -> String {
    let left = if bytes_left > 0 { format!(" (còn khoảng {})", crate::format::bytes(bytes_left)) } else { String::new() };
    format!("Lần trước peaDrive dừng khi còn {count} tác vụ chưa xong{left}. Phần đã truyền vẫn được giữ, tiếp tục sẽ chạy từ chỗ đã dừng.")
}
