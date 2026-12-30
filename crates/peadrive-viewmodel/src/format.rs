//! Định dạng dung lượng, tốc độ, thời gian còn lại, ngày: cùng quy ước bản cũ (dấu phẩy thập phân, ngày dd/mm/yy).

use chrono::{DateTime, Local, TimeZone};

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// "0 B", "980 B", "1,5 GB" (cơ số 1024, một chữ số thập phân).
pub fn bytes(b: u64) -> String {
    if b == 0 {
        return "0 B".into();
    }
    let i = ((63 - b.leading_zeros()) / 10).min(4) as usize;
    if i == 0 {
        return format!("{b} B");
    }
    let v = b as f64 / (1u64 << (10 * i)) as f64;
    // Làm tròn nửa lên như `toFixed` của bản cũ (Rust mặc định làm tròn nửa về số chẵn).
    format!("{:.1} {}", (v * 10.0).round() / 10.0, UNITS[i]).replace('.', ",")
}

/// Số và đơn vị tách riêng ("24,5", "MB/s") để giao diện căn khung cố định, chữ không nhảy khi tốc độ đổi.
pub fn speed_parts(per_sec: u64) -> Option<(String, String)> {
    if per_sec == 0 {
        return None;
    }
    let text = bytes(per_sec);
    let (n, unit) = text.split_once(' ')?;
    Some((n.to_string(), format!("{unit}/s")))
}

/// "3,0 MB/s"; "—" khi đứng yên.
pub fn speed(per_sec: u64) -> String {
    speed_parts(per_sec).map_or_else(|| "—".into(), |(n, u)| format!("{n} {u}"))
}

/// "45 giây", "3 phút 20 giây", "2 giờ 5 phút"; "—" khi không tính được.
pub fn eta(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "—".into();
    }
    if secs.ceil() < 60.0 {
        return format!("{} giây", secs.ceil());
    }
    let s = (secs.round() as u64).max(60);
    if s < 3600 {
        format!("{} phút {} giây", s / 60, s % 60)
    } else {
        let m = (s + 30) / 60;
        format!("{} giờ {} phút", m / 60, m % 60)
    }
}

/// "dd/mm/yy hh:mm" theo giờ máy; rỗng nếu không đọc được.
pub fn date(rfc3339: &str) -> String {
    date_in(rfc3339, &Local)
}

pub fn date_in<Tz: TimeZone>(rfc3339: &str, tz: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    DateTime::parse_from_rfc3339(rfc3339).map(|d| d.with_timezone(tz).format("%d/%m/%y %H:%M").to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_use_binary_units_with_a_comma() {
        for (b, want) in [(0, "0 B"), (980, "980 B"), (1024, "1,0 KB"), (1280, "1,3 KB"), (21_000_000, "20,0 MB"), (16_106_127_360, "15,0 GB"), (5 << 50, "5120,0 TB")] {
            assert_eq!(bytes(b), want, "{b}");
        }
        assert_eq!(speed(0), "—");
        assert_eq!(speed(3 << 20), "3,0 MB/s");
        assert_eq!(speed_parts(25_690_112), Some(("24,5".into(), "MB/s".into())));
    }

    #[test]
    fn eta_and_dates() {
        for (s, want) in [(0.0, "—"), (f64::INFINITY, "—"), (f64::NAN, "—"), (0.2, "1 giây"), (59.4, "1 phút 0 giây"), (200.0, "3 phút 20 giây"), (3599.6, "1 giờ 0 phút"), (7500.0, "2 giờ 5 phút")] {
            assert_eq!(eta(s), want, "{s}");
        }
        let vn = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
        assert_eq!(date_in("2026-12-31T20:05:00.000Z", &vn), "01/01/27 03:05");
        assert_eq!(date_in("", &vn), "");
    }
}
