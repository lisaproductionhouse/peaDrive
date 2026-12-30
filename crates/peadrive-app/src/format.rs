//! Định dạng số hiển thị: dung lượng, tốc độ, phần trăm.

use crate::i18n::Lang;

/// `14,4 GB` (VI dùng dấu phẩy thập phân, EN/ZH dùng dấu chấm).
pub fn format_size(bytes: u64, lang: Lang) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{} B", bytes);
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let text = format!("{:.1} {}", value, UNITS[unit]);
    if lang.decimal_separator() == ',' {
        text.replace('.', ",")
    } else {
        text
    }
}

/// `14,4 / 15,0 GB`; hai số khác đơn vị thì ghi đủ, ví dụ `512,0 MB / 15,0 GB`.
pub fn format_usage(used: u64, total: u64, lang: Lang) -> String {
    let used = format_size(used, lang);
    let total = format_size(total, lang);
    match (used.rsplit_once(' '), total.rsplit_once(' ')) {
        (Some((number, unit)), Some((_, other))) if unit == other => format!("{number} / {total}"),
        _ => format!("{used} / {total}"),
    }
}

/// `18,4 MB/s`
pub fn format_speed(bytes_per_sec: u64, lang: Lang) -> String {
    format!("{}/s", format_size(bytes_per_sec, lang))
}

/// `57%`
pub fn format_percent(fraction: f32) -> String {
    format!("{}%", (fraction.clamp(0.0, 1.0) * 100.0).round() as u32)
}

/// `v0.0.1` - lấy từ Cargo.toml để chỉ có một nguồn sự thật.
pub fn app_version() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

/// Thời gian còn lại: `2:14` hoặc `1:02:10`.
pub fn format_eta(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    let s = seconds % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_shares_the_unit_only_when_both_sides_match() {
        let gb = 1024u64 * 1024 * 1024;
        assert_eq!(format_usage(14 * gb, 15 * gb, Lang::Vi), "14,0 / 15,0 GB");
        assert_eq!(format_usage(512 * 1024 * 1024, 15 * gb, Lang::En), "512.0 MB / 15.0 GB");
        assert_eq!(format_usage(0, 15 * gb, Lang::Vi), "0 B / 15,0 GB");
    }
}
