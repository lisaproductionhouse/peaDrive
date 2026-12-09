//! Widget nhỏ dùng chung.

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
};
use gpui_kit::*;

use crate::data::ItemKind;
use crate::ui::palette::Palette;

/// Ô tick vẽ tay: nhẹ, đồng bộ theme.
pub fn check_box(pal: Palette, checked: bool) -> Div {
    let mut boxed = div()
        .size(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(if checked {
            pal.primary
        } else {
            pal.muted_fg.opacity(0.6)
        });
    if checked {
        boxed = boxed
            .bg(pal.primary)
            .text_color(pal.primary_fg)
            .child(Icon::new(IconName::Check).xsmall());
    }
    boxed
}

/// Thanh tiến trình mỏng. Rộng 100% theo mặc định; gọi `.w(px(..))` để cố định bề rộng.
pub fn progress_bar(pal: Palette, fraction: f32, color: Hsla) -> Div {
    let fraction = fraction.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .overflow_hidden()
        .bg(pal.muted_fg.opacity(0.25))
        .child(div().h_full().w(relative(fraction)).rounded_full().bg(color))
}

pub fn v_divider(pal: Palette) -> Div {
    div().w(px(1.)).h(px(16.)).flex_none().bg(pal.border)
}

pub fn kind_color(pal: Palette, kind: ItemKind) -> Hsla {
    match kind {
        ItemKind::Folder => pal.yellow,
        ItemKind::Video => pal.magenta,
        ItemKind::RawPhoto => pal.blue,
        ItemKind::Image => pal.green,
        ItemKind::Document => pal.red,
        ItemKind::Archive => pal.warning,
        ItemKind::Audio => pal.success,
        ItemKind::Other => pal.muted_fg,
    }
}

/// Huy hiệu loại tệp: icon thư mục, hoặc đuôi tệp (MP4, ARW...) trên nền màu theo loại.
pub fn file_badge(pal: Palette, kind: ItemKind, ext: &str) -> Div {
    let color = kind_color(pal, kind);
    let base = div()
        .w(px(32.))
        .h(px(22.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(color.opacity(0.16))
        .text_color(color);
    if kind.is_folder() {
        base.child(Icon::new(IconName::Folder).small())
    } else {
        let label: String = if ext.is_empty() {
            "FILE".to_string()
        } else {
            ext.chars().take(4).collect::<String>().to_uppercase()
        };
        base.text_size(px(9.))
            .font_weight(FontWeight::BOLD)
            .child(label)
    }
}

/// Đường dẫn dạng breadcrumb. Đường dẫn dài tự rút gọn thành `đầu › … › áp chót › cuối`
/// và vùng chứa cắt phần tràn, nên không bao giờ làm vỡ layout.
pub fn breadcrumb(pal: Palette, crumbs: Vec<String>) -> Div {
    let shown: Vec<String> = if crumbs.len() > 4 {
        let n = crumbs.len();
        vec![
            crumbs[0].clone(),
            "…".to_string(),
            crumbs[n - 2].clone(),
            crumbs[n - 1].clone(),
        ]
    } else {
        crumbs
    };
    let last = shown.len().saturating_sub(1);

    let mut row = h_flex()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .items_center()
        .gap_1();
    for (i, label) in shown.into_iter().enumerate() {
        if i > 0 {
            row = row.child(
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .text_color(pal.muted_fg),
            );
        }
        let crumb = if i == last {
            div()
                .min_w_0()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(label)
        } else {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_sm()
                .text_color(pal.muted_fg)
                .child(label)
        };
        row = row.child(crumb);
    }
    row
}

pub fn empty_state(pal: Palette, text: &'static str) -> Div {
    h_flex()
        .w_full()
        .flex_none()
        .justify_center()
        .py_8()
        .text_sm()
        .text_color(pal.muted_fg)
        .child(text)
}

/// Dải tiêu đề của mỗi pane (chỉ hiện ở chế độ 2 cột để phân biệt Drive / Máy tính).
pub fn pane_title(pal: Palette, text: &'static str, dot: Hsla) -> Div {
    h_flex()
        .h(px(28.))
        .w_full()
        .flex_none()
        .px_3()
        .gap_2()
        .items_center()
        .bg(pal.muted.opacity(0.35))
        .border_b_1()
        .border_color(pal.border)
        .child(div().size(px(8.)).flex_none().rounded_full().bg(dot))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(pal.muted_fg)
                .child(text),
        )
}

/// Nút thao tác của thanh công cụ: có nhãn khi đủ chỗ; `compact` (chế độ 2 cột) chỉ còn
/// icon, nhãn chuyển thành tooltip.
pub fn action_button(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    compact: bool,
    disabled: bool,
) -> Button {
    let button = Button::new(id).ghost().small().icon(icon).disabled(disabled);
    if compact {
        button.tooltip(label)
    } else {
        button.label(label)
    }
}
