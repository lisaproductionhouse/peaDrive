//! Hộp thoại "Mời tác giả một ly cà phê" (bấm ly cà phê ở thanh trạng thái): mã QR chuyển khoản.

use std::sync::Arc;

use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, t};
use crate::ui::dialogs::dialog_footer;

/// Ảnh mã QR chuyển khoản. Đổi mã: thay file `assets/coffee_qr.svg` rồi build lại.
const QR_SVG: &[u8] = include_bytes!("../../assets/coffee_qr.svg");

/// Bề rộng hiển thị của ảnh (px logic); chiều cao theo tỉ lệ của file.
const QR_WIDTH: f32 = 340.0;

/// Vẽ SVG ra đúng số pixel thật sẽ hiển thị: không phải thu / phóng lại nên ô mã và chữ luôn nét.
fn rasterize_qr(renderer: &SvgRenderer, scale_factor: f32) -> Option<Arc<RenderImage>> {
    let width = DevicePixels((QR_WIDTH * scale_factor).round() as i32);
    let svg = renderer.parse_svg(QR_SVG).ok()?;
    renderer
        .render_parsed(&svg, SvgSize::Size(size(width, width)))
        .ok()
}

impl PeaDriveApp {
    pub(crate) fn action_open_coffee(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_update_locked() {
            return;
        }
        self.account_menu_open = false;
        self.smart_menu_open = false;
        cx.notify();

        let lang = self.lang;
        let title = t(lang, Key::TipBuyCoffee);
        let hint = t(lang, Key::CoffeeHint);
        let close_text = t(lang, Key::Close);
        let qr = rasterize_qr(&cx.svg_renderer(), window.scale_factor());

        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;
            // Nền trắng cố định (không theo theme): logo và chữ trong ảnh được thiết kế cho nền sáng.
            let card = qr.clone().map(|qr| {
                let pixels = qr.size(0);
                let height = QR_WIDTH * pixels.height.0 as f32 / pixels.width.0 as f32;
                div()
                    .p_3()
                    .rounded(px(12.))
                    .bg(hsla(0., 0., 1., 1.))
                    .child(img(ImageSource::Render(qr)).w(px(QR_WIDTH)).h(px(height)))
            });

            dialog
                .title(title)
                .w(px(420.))
                .child(
                    v_flex()
                        .gap_3()
                        .items_center()
                        .children(card)
                        .child(div().text_sm().text_color(muted).child(hint)),
                )
                .footer(dialog_footer(vec![
                    Button::new("coffee-close")
                        .primary()
                        .label(close_text)
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                ]))
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit::SvgRenderer;

    use super::{QR_WIDTH, rasterize_qr};
    use crate::assets::AppAssets;

    #[test]
    fn embedded_qr_renders_at_the_display_size() {
        let renderer = SvgRenderer::new(Arc::new(AppAssets));
        let image = rasterize_qr(&renderer, 2.0).expect("assets/coffee_qr.svg phải là SVG hợp lệ");
        assert_eq!(image.size(0).width.0, (QR_WIDTH * 2.0) as i32);
        assert!(image.size(0).height.0 > 0);
    }
}
