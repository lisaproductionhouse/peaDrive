// Ẩn cửa sổ console trên Windows khi build release.
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod app;
mod assets;
mod data;
mod format;
mod i18n;
mod keys;
mod prefs;
mod rows;
mod state;
mod ui;

use std::sync::Arc;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    AppContext as _, Bounds, QuitMode, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

use peadrive_core::backend::Backend;

use crate::app::PeaDriveApp;
use crate::prefs::UiPrefs;

#[cfg(target_os = "macos")]
gpui_kit::actions!(peadrive_app, [Quit]);

fn main() {
    // Lõi chạy trên runtime Tokio riêng. Khởi động trước cửa sổ để lỗi (nếu có) còn báo được trên giao diện.
    let backend = Backend::start(env!("CARGO_PKG_VERSION")).map(Arc::new);
    let prefs = UiPrefs::load();

    gpui_kit::application()
        // Đóng cửa sổ là thoát, kể cả trên macOS, để lõi luôn được dừng êm.
        .with_quit_mode(QuitMode::LastWindowClosed)
        // Bộ icon mặc định + đúng những icon Lucide đang dùng (xem `ui/icons.rs`).
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            // Bắt buộc gọi trước khi dùng bất kỳ component nào.
            gpui_kit::init(cx);
            // Phím tắt (bảng đầy đủ: F1).
            keys::bind_keys(cx);
            // macOS không có Cmd+Q nếu app không tự gắn.
            #[cfg(target_os = "macos")]
            {
                cx.bind_keys([gpui_kit::KeyBinding::new("cmd-q", Quit, None)]);
                cx.on_action(|_: &Quit, cx| cx.quit());
            }
            // `init` đặt Light mặc định -> áp theme đã lưu (lần đầu là Dark).
            let mode = if prefs.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            Theme::change(mode, None, cx);

            let startup_error = match &backend {
                Ok(backend) => {
                    let backend = backend.clone();
                    // Chạy đồng bộ ngay trong callback: GPUI chỉ đợi các future thoát trong thời gian rất ngắn.
                    cx.on_app_quit(move |_| {
                        backend.shutdown();
                        async {}
                    })
                    .detach();
                    None
                }
                Err(err) => Some(err.to_string()),
            };

            let bounds = Bounds::centered(None, size(px(1200.), px(720.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1100.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("peaDrive".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            // GPUI Kit 0.13: open_window trả về Task -> detach_and_log_err.
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| PeaDriveApp::new(prefs, startup_error, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
