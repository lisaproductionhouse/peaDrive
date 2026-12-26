//! Nguồn tài nguyên: bộ icon mặc định của GPUI Kit + vài icon Lucide app dùng thêm (xem `ui/icons.rs`).
//! Nhẹ hơn nhiều so với `AllAssets` (toàn bộ catalog Lucide).

use std::borrow::Cow;

use gpui_kit::assets::Assets;
use gpui_kit::{AssetSource, Result, SharedString};

use crate::ui::icons::LucideAssets;

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        // Bộ mặc định báo lỗi với đường dẫn lạ nên phải hỏi bộ icon thêm trước.
        match LucideAssets.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(LucideAssets.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::AssetSource as _;

    use super::AppAssets;
    use crate::ui::icons::LUCIDE;

    #[test]
    fn every_extra_icon_and_the_default_bundle_load() {
        for icon in LUCIDE {
            let path = (*icon).path();
            assert!(matches!(AppAssets.load(&path), Ok(Some(_))), "thiếu {path}");
        }
        assert!(matches!(AppAssets.load("icons/folder.svg"), Ok(Some(_))));
    }
}
