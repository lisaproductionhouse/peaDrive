//! "Gửi 1 ly cà phê". Chỉ MỘT tài khoản: mã VietQR được sinh từ đúng các hằng số dưới đây nên chữ hiển thị và mã quét không
//! thể lệch nhau (ảnh QR của bản cũ trỏ tới một ngân hàng và số tài khoản khác).

use qrcodegen::{QrCode, QrCodeEcc};

pub const BANK_NAME: &str = "TPBank";
/// Mã BIN NAPAS của TPBank.
pub const BANK_BIN: &str = "970423";
pub const ACCOUNT_NUMBER: &str = "01457020001";
pub const ACCOUNT_OWNER: &str = "HOANG QUOC HUNG";

pub const TITLE: &str = "Gửi 1 ly cà phê";
pub const MESSAGE: &str = "Hãy gửi 1 ly cafe để mình có thêm động lực cải tiến những chức năng tốt hơn";
pub const SCAN_HINT: &str = "Quét mã QR (VietQR · Napas 247)";
pub const COPY_TOOLTIP: &str = "Sao chép số tài khoản";
pub const COPIED: &str = "Đã sao chép số tài khoản";
pub const BUTTONS: [&str; 2] = ["Thôi", "OK"];

fn tlv(tag: &str, value: &str) -> String {
    format!("{tag}{:02}{value}", value.len())
}

/// CRC-16/CCITT-FALSE theo chuẩn EMVCo QR.
fn crc16(data: &str) -> u16 {
    data.bytes().fold(0xFFFF, |crc, b| {
        (0..8).fold(crc ^ (u16::from(b) << 8), |c, _| if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 })
    })
}

/// VietQR chuyển khoản tới tài khoản (không kèm số tiền): EMVCo, dịch vụ `QRIBFTTA`.
pub fn vietqr_payload() -> String {
    let beneficiary = tlv("00", BANK_BIN) + &tlv("01", ACCOUNT_NUMBER);
    let account = tlv("00", "A000000727") + &tlv("01", &beneficiary) + &tlv("02", "QRIBFTTA");
    let mut s = tlv("00", "01") + &tlv("01", "11") + &tlv("38", &account) + &tlv("53", "704") + &tlv("58", "VN") + "6304";
    let crc = crc16(&s);
    s.push_str(&format!("{crc:04X}"));
    s
}

/// Lưới ô của mã QR (chưa gồm lề trắng).
pub struct QrMatrix {
    pub size: usize,
    dark: Vec<bool>,
}

impl QrMatrix {
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.dark[y * self.size + x]
    }
}

/// Lề trắng bắt buộc quanh mã (số ô) — vẽ cả trên nền tối, thiếu lề trắng thì khó quét.
pub const QUIET_ZONE: usize = 4;

pub fn qr_matrix() -> QrMatrix {
    let qr = QrCode::encode_text(&vietqr_payload(), QrCodeEcc::Medium).expect("chuỗi VietQR ngắn, luôn mã hoá được");
    let size = qr.size() as usize;
    let dark = (0..size * size).map(|i| qr.get_module((i % size) as i32, (i / size) as i32)).collect();
    QrMatrix { size, dark }
}

/// SVG đen trên nền trắng, đã gồm lề — dùng khi giao diện muốn vẽ bằng ảnh.
pub fn qr_svg() -> String {
    let m = qr_matrix();
    let full = m.size + 2 * QUIET_ZONE;
    let mut path = String::new();
    for y in 0..m.size {
        for x in (0..m.size).filter(|x| m.is_dark(*x, y)) {
            path.push_str(&format!("M{},{}h1v1h-1z", x + QUIET_ZONE, y + QUIET_ZONE));
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {full} {full}\" width=\"{w}\" height=\"{w}\" shape-rendering=\"crispEdges\"><rect width=\"{full}\" height=\"{full}\" fill=\"#fff\"/><path fill=\"#000\" d=\"{path}\"/></svg>\n",
        w = full * 8
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Đọc chuỗi TLV thành các cặp (tag, giá trị).
    fn fields(s: &str) -> Vec<(&str, &str)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < s.len() {
            let len: usize = s[i + 2..i + 4].parse().unwrap();
            out.push((&s[i..i + 2], &s[i + 4..i + 4 + len]));
            i += 4 + len;
        }
        out
    }

    fn get<'a>(s: &'a str, tag: &str) -> &'a str {
        fields(s).into_iter().find(|(t, _)| *t == tag).map(|(_, v)| v).unwrap()
    }

    #[test]
    fn the_qr_pays_exactly_the_displayed_account() {
        let p = vietqr_payload();
        let beneficiary = get(get(&p, "38"), "01");
        assert_eq!(get(beneficiary, "00"), "970423", "TPBank");
        assert_eq!(get(beneficiary, "01"), ACCOUNT_NUMBER);
        assert_eq!(get(get(&p, "38"), "02"), "QRIBFTTA");
        assert_eq!((get(&p, "53"), get(&p, "58")), ("704", "VN"));
        assert_eq!(format!("{:04X}", crc16(&p[..p.len() - 4])), p[p.len() - 4..]);
    }

    #[test]
    fn crc_matches_a_known_vietqr_code() {
        // Chuỗi đọc được từ ảnh QR cũ (đã kiểm CRC bằng công cụ độc lập).
        let known = "00020101021138520010A000000727012200069704320108455411930208QRIBFTTA53037045802VN62006304E392";
        assert_eq!(format!("{:04X}", crc16(&known[..known.len() - 4])), "E392");
    }

    #[test]
    fn matrix_has_finder_patterns() {
        let m = qr_matrix();
        assert!(m.size >= 29);
        for (x, y) in [(0, 0), (m.size - 7, 0), (0, m.size - 7)] {
            assert!(m.is_dark(x, y) && m.is_dark(x + 6, y + 6) && !m.is_dark(x + 1, y + 1) && m.is_dark(x + 3, y + 3));
        }
        assert!(qr_svg().contains("fill=\"#fff\""));
    }
}
