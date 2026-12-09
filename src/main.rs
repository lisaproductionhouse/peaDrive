// Ẩn cửa sổ console trên Windows khi build release.
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]
// Đang dựng khung theo từng phần: nhiều struct/enum mock sẽ được dùng ở các phần sau.
// Gỡ dòng này ở phần cuối cùng để dọn code thừa.
#![allow(dead_code)]

mod app;
mod data;
mod format;
mod i18n;
mod state;
mod ui;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

use crate::app::PeaDriveApp;

fn main() {
    gpui_kit::application()
        // Bộ icon mặc định của GPUI Kit (Lucide, 101 icon dùng cho component).
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            // Bắt buộc gọi trước khi dùng bất kỳ component nào.
            gpui_kit::init(cx);
            // `init` đặt Light mặc định -> peaDrive mở bằng Dark, người dùng đổi được ở header.
            Theme::change(ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(960.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("peaDrive".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            // GPUI Kit 0.13: open_window trả về Task -> detach_and_log_err.
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| PeaDriveApp::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
