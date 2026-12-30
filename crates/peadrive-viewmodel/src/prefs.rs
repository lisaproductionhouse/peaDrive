//! Tuỳ chọn riêng của giao diện, lưu ở `ui.json` trong thư mục dữ liệu (bản cũ để trong localStorage của WebView nên không
//! chuyển sang được: lần đầu chạy bản mới dùng mặc định).

use std::path::Path;

use peadrive_core::config::{load_json, save_json};
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::sort::SortPrefs;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UiPrefs {
    pub theme: Theme,
    pub language: Lang,
    pub local_sort: SortPrefs,
    pub drive_sort: SortPrefs,
    /// Chiều cao khung hàng đợi do người dùng kéo.
    pub queue_height: Option<f32>,
    pub skipped_update: Option<String>,
}

impl UiPrefs {
    pub fn load(data_dir: &Path) -> Self {
        load_json(&data_dir.join("ui.json")).unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        save_json(&data_dir.join("ui.json"), self).map_err(|e| e.to_string())
    }
}

/// Khung hàng đợi cao tối thiểu 90, chừa lại ít nhất 260 cho phần trên.
pub fn clamp_queue_height(height: f32, window_height: f32) -> f32 {
    height.min(window_height - 260.0).max(90.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(UiPrefs::load(dir.path()), UiPrefs::default());
        let mut p = UiPrefs { theme: Theme::Light, language: Lang::Zh, skipped_update: Some("0.0.2".into()), ..Default::default() };
        p.drive_sort.click_column(crate::sort::SortKey::Size);
        p.save(dir.path()).unwrap();
        assert_eq!(UiPrefs::load(dir.path()), p);
        std::fs::write(dir.path().join("ui.json"), r#"{"theme":"light"}"#).unwrap();
        assert_eq!(UiPrefs::load(dir.path()).theme, Theme::Light);
        assert_eq!(clamp_queue_height(10.0, 800.0), 90.0);
        assert_eq!(clamp_queue_height(900.0, 800.0), 540.0);
    }
}
