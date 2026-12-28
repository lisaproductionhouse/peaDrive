//! Bộ màu rút gọn lấy từ theme hiện tại.
//!
//! `Palette` là `Copy` nên truyền thoải mái vào closure; đổi Dark/Light thì
//! `cx.theme()` đổi và `Palette` tự cập nhật ở lần render kế tiếp.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Hsla, hsla};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub muted_fg: Hsla,
    pub border: Hsla,
    pub sidebar: Hsla,
    pub accent: Hsla,
    pub accent_fg: Hsla,
    pub primary: Hsla,
    pub primary_fg: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub blue: Hsla,
    pub green: Hsla,
    pub red: Hsla,
    pub yellow: Hsla,
    pub magenta: Hsla,
    /// Cố định: chấm "thuộc sở hữu người khác".
    pub orange: Hsla,
    /// Cố định: cụm chuyển nguồn "Drive của tôi / Link Drive", vạch đánh dấu khung đang chọn.
    pub violet: Hsla,
    /// Cố định: màu thương hiệu peaDrive (xanh đậu).
    pub brand: Hsla,
}

impl Palette {
    pub fn from_app(cx: &App, dark: bool) -> Self {
        let theme = cx.theme();
        Self {
            dark,
            bg: theme.background,
            fg: theme.foreground,
            muted: theme.muted,
            muted_fg: theme.muted_foreground,
            border: theme.border,
            sidebar: theme.sidebar,
            accent: theme.accent,
            accent_fg: theme.accent_foreground,
            primary: theme.primary,
            primary_fg: theme.primary_foreground,
            success: theme.success,
            warning: theme.warning,
            danger: theme.danger,
            blue: theme.blue,
            green: theme.green,
            red: theme.red,
            yellow: theme.yellow,
            magenta: theme.magenta,
            orange: hsla(0.075, 0.95, 0.55, 1.0),
            violet: hsla(0.70, 0.72, 0.62, 1.0),
            brand: hsla(0.36, 0.62, 0.42, 1.0),
        }
    }
}
