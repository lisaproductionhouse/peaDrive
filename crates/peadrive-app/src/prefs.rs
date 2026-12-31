//! Tuỳ chọn giao diện (theme, ngôn ngữ, bố cục) lưu ở `ui.json` trong thư mục dữ liệu của app.

use std::path::Path;

use peadrive_core::config::{load_json, save_json};
use peadrive_core::paths;
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

const FILE: &str = "ui.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub dark: bool,
    pub language: Lang,
    pub dual_column: bool,
    /// Thư mục tải về người dùng tự chọn; `None` = thư mục Tải về mặc định.
    pub download_dir: Option<String>,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            dark: true,
            language: Lang::default(),
            dual_column: false,
            download_dir: None,
        }
    }
}

impl UiPrefs {
    pub fn load() -> Self {
        paths::data_dir().map_or_else(Self::default, |dir| Self::load_from(&dir))
    }

    /// Lỗi ghi không chặn người dùng: lần sau mở app chỉ quay về tuỳ chọn cũ.
    pub fn save(&self) {
        if let Some(dir) = paths::data_dir()
            && let Err(err) = self.save_to(&dir)
        {
            eprintln!("peaDrive: không lưu được tuỳ chọn giao diện: {err}");
        }
    }

    fn load_from(dir: &Path) -> Self {
        load_json(&dir.join(FILE)).unwrap_or_default()
    }

    fn save_to(&self, dir: &Path) -> Result<(), String> {
        save_json(&dir.join(FILE), self).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(UiPrefs::load_from(dir.path()), UiPrefs::default());

        let prefs = UiPrefs {
            dark: false,
            language: Lang::Zh,
            dual_column: true,
            download_dir: Some("/tmp/phim".into()),
        };
        prefs.save_to(dir.path()).unwrap();
        assert_eq!(UiPrefs::load_from(dir.path()), prefs);

        std::fs::write(dir.path().join(FILE), "không phải JSON").unwrap();
        assert_eq!(UiPrefs::load_from(dir.path()), UiPrefs::default());
    }
}
