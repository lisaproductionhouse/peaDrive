//! Hộp thoại "Mời tác giả một ly cà phê" (bấm ly cà phê ở thanh trạng thái): mã QR chuyển khoản, kèm
//! ngân hàng, số tài khoản và người thụ hưởng dạng chữ.

use std::sync::Arc;

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    notification::Notification,
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::i18n::{Key, t};
use crate::ui::dialogs::dialog_footer;
use crate::ui::icons;

/// Ảnh mã QR chuyển khoản (SVG, PNG hoặc JPG). Đổi mã: thay tệp này rồi build lại; tệp mới khác tên
/// hay khác đuôi thì sửa đường dẫn ở đây.
const QR_FILE: &[u8] = include_bytes!("../../assets/coffee_qr.svg");

/// Thông tin chuyển khoản hiện bằng chữ dưới mã QR. Đổi ảnh QR thì sửa ba dòng này cho khớp.
const BANK_NAME: &str = "TPBank (Ngân hàng Tiên Phong)";
const ACCOUNT_NUMBER: &str = "0145 7020 001";
const BENEFICIARY: &str = "HOANG QUOC HUNG";

/// Khung lớn nhất dành cho ảnh QR (px logic): ảnh co vừa khung, giữ tỉ lệ, để cả hộp thoại nằm gọn
/// trong cửa sổ nhỏ nhất.
const QR_MAX_WIDTH: f32 = 280.0;
const QR_MAX_HEIGHT: f32 = 290.0;

/// Ảnh QR đã sẵn sàng để vẽ, kèm kích thước hiển thị.
#[derive(Clone)]
struct Qr {
    source: ImageSource,
    width: f32,
    height: f32,
}

/// `None` = không phải PNG / JPG (coi là SVG).
fn raster_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else {
        None
    }
}

/// SVG được vẽ ra đúng số pixel thật sẽ hiển thị: không phải thu / phóng lại nên ô mã và chữ luôn nét.
/// PNG / JPG thì để GPUI giải mã và co vào giữa khung (thẻ nền trắng nên phần thừa không lộ).
fn load_qr(bytes: &[u8], renderer: &SvgRenderer, scale_factor: f32) -> Option<Qr> {
    if let Some(format) = raster_format(bytes) {
        return Some(Qr {
            source: Arc::new(Image::from_bytes(format, bytes.to_vec())).into(),
            width: QR_MAX_WIDTH,
            height: QR_MAX_HEIGHT,
        });
    }

    let svg = renderer.parse_svg(bytes).ok()?;
    let render = |width: f32| {
        let width = DevicePixels((width * scale_factor).round() as i32);
        renderer
            .render_parsed(&svg, SvgSize::Size(size(width, width)))
            .ok()
    };
    let mut image = render(QR_MAX_WIDTH)?;
    let pixels = image.size(0);
    let height = QR_MAX_WIDTH * pixels.height.0 as f32 / pixels.width.0 as f32;
    if height > QR_MAX_HEIGHT {
        // Ảnh cao hơn khung: vẽ lại hẹp hơn cho vừa.
        image = render(QR_MAX_WIDTH * QR_MAX_HEIGHT / height)?;
    }
    let pixels = image.size(0);
    Some(Qr {
        width: pixels.width.0 as f32 / scale_factor,
        height: pixels.height.0 as f32 / scale_factor,
        source: ImageSource::Render(image),
    })
}

/// Số tài khoản khi sao chép: bỏ khoảng trắng nhóm số.
fn account_digits() -> String {
    ACCOUNT_NUMBER
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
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
        let bank_label = t(lang, Key::BankLabel);
        let account_label = t(lang, Key::AccountLabel);
        let beneficiary_label = t(lang, Key::BeneficiaryLabel);
        let copy_tip = t(lang, Key::CopyAccount);
        let copied = t(lang, Key::ToastAccountCopied);
        let close_text = t(lang, Key::Close);
        let qr = load_qr(QR_FILE, &cx.svg_renderer(), window.scale_factor());

        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;
            let border = cx.theme().border;
            // Nền trắng cố định (không theo theme): logo và chữ trong ảnh được thiết kế cho nền sáng.
            let card = qr.clone().map(|qr| {
                div()
                    .p_3()
                    .rounded(px(12.))
                    .bg(hsla(0., 0., 1., 1.))
                    .child(
                        img(qr.source)
                            .object_fit(ObjectFit::Contain)
                            .w(px(qr.width))
                            .h(px(qr.height)),
                    )
            });
            // Một dòng "nhãn  giá trị".
            let row = |label: &'static str, value: &'static str| {
                h_flex()
                    .w_full()
                    .gap_3()
                    .items_center()
                    .child(div().flex_none().w(px(118.)).text_color(muted).child(label))
                    .child(div().min_w_0().font_weight(FontWeight::MEDIUM).child(value))
            };
            let copy = Button::new("coffee-copy-account")
                .ghost()
                .xsmall()
                .icon(icons::copy())
                .tooltip(copy_tip)
                .on_click(move |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(account_digits()));
                    window.push_notification(Notification::success(copied), cx);
                });
            let details = v_flex()
                .w_full()
                .gap_1p5()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .border_1()
                .border_color(border)
                .text_sm()
                .child(row(bank_label, BANK_NAME))
                .child(row(account_label, ACCOUNT_NUMBER).child(copy))
                .child(row(beneficiary_label, BENEFICIARY));

            dialog
                .title(title)
                .w(px(420.))
                .child(
                    v_flex()
                        .gap_3()
                        .items_center()
                        .children(card)
                        .child(div().text_sm().text_color(muted).child(hint))
                        .child(details),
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

    use gpui_kit::{ImageFormat, SvgRenderer};

    use super::{QR_FILE, QR_MAX_HEIGHT, QR_MAX_WIDTH, account_digits, load_qr, raster_format};
    use crate::assets::AppAssets;

    #[test]
    fn embedded_qr_loads_and_fits_the_dialog() {
        let renderer = SvgRenderer::new(Arc::new(AppAssets));
        let qr = load_qr(QR_FILE, &renderer, 2.0).expect("tệp mã QR phải là ảnh hợp lệ");
        assert!(qr.width > 0.0 && qr.width <= QR_MAX_WIDTH);
        assert!(qr.height > 0.0 && qr.height <= QR_MAX_HEIGHT);
    }

    #[test]
    fn a_tall_image_is_narrowed_to_fit() {
        let renderer = SvgRenderer::new(Arc::new(AppAssets));
        let tall = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="200"><rect width="100" height="200"/></svg>"#;
        let qr = load_qr(tall, &renderer, 1.0).unwrap();
        assert!(qr.height <= QR_MAX_HEIGHT);
        assert!((qr.width / qr.height - 0.5).abs() < 0.01);
    }

    #[test]
    fn png_and_jpg_replacements_are_recognised() {
        assert_eq!(raster_format(b"\x89PNG\r\n\x1a\nrest"), Some(ImageFormat::Png));
        assert_eq!(raster_format(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(ImageFormat::Jpeg));
        assert_eq!(raster_format(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), None);
    }

    #[test]
    fn copied_account_number_is_digits_only() {
        let digits = account_digits();
        assert!(!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()));
    }
}
