//! Widget nhỏ dùng chung.

use std::rc::Rc;

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::data::ItemKind;
use crate::ui::palette::Palette;

/// Hàm xử lý bấm chuột truyền qua nhiều tầng; tạo bằng `Rc::new(cx.listener(..))`.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

// ── Ô tick ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Off,
    On,
    /// Chọn một phần (hiện dấu trừ).
    Partial,
}

impl From<bool> for CheckState {
    fn from(on: bool) -> Self {
        if on { CheckState::On } else { CheckState::Off }
    }
}

/// Ô tick vẽ tay: nhẹ, đồng bộ theme.
pub fn check_box(pal: Palette, state: CheckState) -> Div {
    let on = state != CheckState::Off;
    let mut boxed = div()
        .size(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(if on {
            pal.primary
        } else {
            pal.muted_fg.opacity(0.6)
        });
    if on {
        let mark = if state == CheckState::Partial {
            IconName::Minus
        } else {
            IconName::Check
        };
        boxed = boxed
            .bg(pal.primary)
            .text_color(pal.primary_fg)
            .child(Icon::new(mark).xsmall());
    }
    boxed
}

// ── Thanh tiến trình, vạch ngăn, trạng thái rỗng ──────────────────────────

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

/// Màn hình rỗng của danh sách tệp: biểu tượng, tiêu đề, gợi ý và (nếu có) một nút hành động.
pub fn empty_view(
    pal: Palette,
    visual: impl IntoElement,
    title: &'static str,
    hint: Option<&'static str>,
    action: Option<Button>,
) -> Div {
    v_flex()
        .size_full()
        .overflow_hidden()
        .items_center()
        .justify_center()
        .gap_2()
        .px_4()
        .text_center()
        .child(div().text_color(pal.muted_fg).child(visual))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
        .children(hint.map(|hint| div().text_xs().text_color(pal.muted_fg).child(hint)))
        .children(action.map(|button| div().pt_1().child(button)))
}

/// Dải tiêu đề của mỗi pane (chỉ hiện ở chế độ 2 cột để phân biệt Drive / Máy tính).
/// `active`: khung đang nhận phím tắt.
pub fn pane_title(pal: Palette, text: &'static str, dot: Hsla, active: bool) -> Div {
    h_flex()
        .h(px(28.))
        .w_full()
        .flex_none()
        .px_3()
        .gap_2()
        .items_center()
        .bg(pal.muted.opacity(0.35))
        .border_b_1()
        .border_color(if active { pal.primary } else { pal.border })
        .child(div().size(px(8.)).flex_none().rounded_full().bg(dot))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if active { pal.fg } else { pal.muted_fg })
                .child(text),
        )
}

// ── Huy hiệu loại tệp ─────────────────────────────────────────────────────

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

/// Icon thư mục, hoặc đuôi tệp (MP4, ARW...) trên nền màu theo loại.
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

// ── Breadcrumb ────────────────────────────────────────────────────────────

/// Một mắt xích của breadcrumb. `on_click = None` => không bấm được (vị trí hiện tại).
pub struct Crumb {
    pub label: String,
    pub on_click: Option<ClickHandler>,
}

/// Đường dẫn dài tự rút gọn thành `đầu › … › áp chót › cuối`.
fn collapse_crumbs(crumbs: Vec<Crumb>) -> Vec<Crumb> {
    let n = crumbs.len();
    if n <= 4 {
        return crumbs;
    }
    let mut out = Vec::with_capacity(4);
    for (i, crumb) in crumbs.into_iter().enumerate() {
        if i == 0 {
            out.push(crumb);
            out.push(Crumb {
                label: "…".to_string(),
                on_click: None,
            });
        } else if i + 2 >= n {
            out.push(crumb);
        }
    }
    out
}

/// Breadcrumb bấm được. Vùng chứa cắt phần tràn nên đường dẫn dài không làm vỡ layout.
pub fn breadcrumb(pal: Palette, crumbs: Vec<Crumb>) -> Div {
    let shown = collapse_crumbs(crumbs);
    let last = shown.len().saturating_sub(1);

    let mut row = h_flex()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .items_center()
        .gap_1();
    for (i, crumb) in shown.into_iter().enumerate() {
        if i > 0 {
            row = row.child(
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .text_color(pal.muted_fg),
            );
        }
        let Crumb { label, on_click } = crumb;
        let base = div().id(("crumb", i)).whitespace_nowrap().text_sm();
        let element = if i == last {
            base.min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(label)
        } else {
            let plain = base.flex_none().text_color(pal.muted_fg).child(label);
            match on_click {
                Some(handler) => {
                    let hover_fg = pal.fg;
                    let hover_bg = pal.accent.opacity(0.5);
                    plain
                        .px_1()
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(move |style| style.text_color(hover_fg).bg(hover_bg))
                        .on_click(move |event, window, cx| handler(event, window, cx))
                }
                None => plain,
            }
        };
        row = row.child(element);
    }
    row
}

// ── Nút thao tác ──────────────────────────────────────────────────────────

/// Nút của thanh công cụ: có nhãn khi đủ chỗ; `compact` (chế độ 2 cột) chỉ còn icon, nhãn là tooltip.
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

// ── Ảnh đại diện tài khoản ────────────────────────────────────────────────

/// Hình tròn chứa chữ cái đầu của tên, màu nền suy ra từ id tài khoản (mỗi tài khoản một màu cố định).
pub fn account_avatar(pal: Palette, name: &str, id: u32, size: f32) -> Div {
    let initial: String = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    let hue = (id as f32 * 0.19 + 0.08) % 1.0;
    let lightness = if pal.dark { 0.42 } else { 0.48 };
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(hsla(hue, 0.55, lightness, 1.0))
        .text_color(hsla(0., 0., 1., 1.))
        .text_size(px(size * 0.45))
        .font_weight(FontWeight::SEMIBOLD)
        .child(initial)
}
