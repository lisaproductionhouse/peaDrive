//! Kéo-thả (giao diện): gói dữ liệu mang theo khi kéo nội bộ (kiêm hình xem trước đi theo con trỏ)
//! và lớp phủ phản hồi hiện lên khi kéo ngang qua một khung.

use std::sync::Arc;

use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, drop_download_to, drop_upload_to, t};
use crate::state::PaneKind;
use crate::ui::icons;
use crate::ui::palette::Palette;

/// Thứ được mang đi khi kéo các dòng đã chọn từ khung này sang khung kia.
/// Chính nó cũng là view xem trước đi theo con trỏ (xem `impl Render`).
#[derive(Clone)]
pub struct DragPayload {
    /// Khung nguồn.
    pub source: PaneKind,
    /// Id các dòng đang kéo (đã chọn, đang hiển thị).
    pub ids: Arc<[u32]>,
    /// Nhãn trên hình xem trước: tên tệp nếu kéo một mục, "N mục" nếu kéo nhiều.
    pub label: SharedString,
    /// Giao diện tối? (hình xem trước là view riêng nên cần biết để chọn màu).
    pub dark: bool,
}

impl Render for DragPayload {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette::from_app(cx, self.dark);
        h_flex()
            .gap_2()
            .items_center()
            .px_3()
            .py_1p5()
            .rounded_lg()
            .bg(pal.primary)
            .text_color(pal.primary_fg)
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .shadow_md()
            .child(Icon::new(IconName::File).small())
            .child(self.label.clone())
    }
}

impl PeaDriveApp {
    /// Lớp phủ phản hồi khi kéo ngang qua một khung: viền + nền nhạt + thông điệp "Thả để …".
    /// Luôn có mặt nhưng trong suốt (opacity 0); `drag_over` mới bật nó lên, và nó không chặn chuột.
    /// * khung Drive: hiện khi kéo tệp từ hệ điều hành HOẶC kéo mục từ khung Máy tính
    /// * khung Máy tính: chỉ hiện khi kéo mục từ khung Drive
    ///
    /// Nơi không nhận được thì lớp phủ chuyển màu cảnh báo kèm lý do. Riêng gốc "Được chia sẻ với tôi"
    /// chỉ đặt lời nhắc ở đáy khung: danh sách không nhận tệp nhưng thư mục có quyền sửa trong đó thì có,
    /// phủ kín sẽ che mất chính các thư mục đó.
    pub(crate) fn drop_overlay(&self, pal: Palette, kind: PaneKind) -> Stateful<Div> {
        let lang = self.lang;
        let hint_only = kind == PaneKind::Drive
            && matches!(
                self.drive_add_block(self.drive_folder()),
                Some(Key::DropBlockedSharedRoot)
            );
        let (allowed, text): (bool, String) = match kind {
            PaneKind::Drive => match self.drive_drop_block_reason() {
                Some(reason) => (false, reason.to_string()),
                None => (true, drop_upload_to(lang, &self.drive_dest_name(None))),
            },
            PaneKind::Local => {
                if self.local_show_drives {
                    (false, t(lang, Key::DropNeedFolder).to_string())
                } else {
                    (true, drop_download_to(lang, &self.local_dest_name(None)))
                }
            }
        };

        // Lời nhắc ở gốc danh sách chia sẻ không phải cảnh báo.
        let warn = !allowed && !hint_only;
        let tint = if warn { pal.warning } else { pal.primary };
        let icon = if warn {
            icons::lock()
        } else if kind == PaneKind::Drive {
            icons::upload()
        } else {
            icons::download()
        };

        let pill = h_flex()
            .gap_2()
            .items_center()
            .px_4()
            .py_2()
            .rounded_full()
            .bg(pal.bg)
            .border_1()
            .border_color(tint)
            .shadow_lg()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(if warn { pal.warning } else { pal.fg })
            .child(icon.small())
            .child(text);

        let overlay = div()
            .id("drop-overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center();
        let overlay = if hint_only {
            overlay.items_end().pb_4()
        } else {
            overlay
                .items_center()
                .bg(tint.opacity(0.12))
                .border_2()
                .border_color(tint)
        };
        let mut overlay = overlay
            .opacity(0.)
            .child(pill)
            .drag_over::<DragPayload>(move |style, payload, _, _| {
                if payload.source != kind {
                    style.opacity(1.)
                } else {
                    style
                }
            });
        if kind == PaneKind::Drive {
            overlay = overlay.drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(1.));
        }
        overlay
    }
}
