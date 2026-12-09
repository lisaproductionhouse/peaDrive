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
