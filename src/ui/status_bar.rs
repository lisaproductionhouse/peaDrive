//! Thanh trạng thái đáy: tốc độ tổng, dung lượng Drive, phiên bản và chấm kết nối (luôn ở ngoài cùng bên phải).

use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, tooltip::Tooltip};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::{app_version, format_size, format_speed};
use crate::i18n::{Key, t, tf};
use crate::state::{Connection, UpdateState};
use crate::ui::palette::Palette;
use crate::ui::widgets::progress_bar;

impl PeaDriveApp {
    pub(crate) fn render_status_bar(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let (down, up) = self.data.speeds();
        let active = self.data.active_task_count();

        // Dung lượng Drive của tài khoản đang dùng, ví dụ `14,4 GB / 15,0 GB`.
        let account = self.data.active_account();
        let storage_text = format!(
            "{} / {}",
            format_size(account.quota_used, lang),
            format_size(account.quota_total, lang)
        );
        let fraction = if account.quota_total == 0 {
            0.0
        } else {
            account.quota_used as f32 / account.quota_total as f32
        };
        let quota_color = if fraction > 0.9 {
            pal.danger
        } else if fraction > 0.75 {
            pal.warning
        } else {
            pal.primary
        };

        let (dot_color, dot_tip) = match &self.connection {
            Connection::Ready => (pal.success, t(lang, Key::Ready).to_string()),
            Connection::Lost(reason) => (
                pal.danger,
                format!("{}: {}", t(lang, Key::ConnectionLost), reason),
            ),
        };

        let activity_text = if active > 0 {
            tf(lang, Key::ActiveCount, &active.to_string())
        } else {
            t(lang, Key::Idle).to_string()
        };

        // Mỗi cụm tốc độ nằm trong ô cố định bề rộng (chữ canh trái) nên số nhảy không làm xô layout.
        // Bấm vào vùng này để đóng / mở hàng đợi.
        let transfers = h_flex()
            .id("status-transfers")
            .gap_2()
            .items_center()
            .cursor_pointer()
            .child(
                h_flex()
                    .w(px(96.))
                    .gap_1p5()
                    .items_center()
                    .child(Icon::new(IconName::ArrowDown).xsmall())
                    .child(div().child(format_speed(down, lang))),
            )
            .child(
                h_flex()
                    .w(px(96.))
                    .gap_1p5()
                    .items_center()
                    .child(Icon::new(IconName::ArrowUp).xsmall())
                    .child(div().child(format_speed(up, lang))),
            )
            .child(div().child(activity_text))
            .on_click(cx.listener(|this, _, _, cx| {
                this.queue_open = !this.queue_open;
                cx.notify();
            }));

        // Chấm kết nối. DEV: bấm vào để xem thử trạng thái mất kết nối (bỏ khi nối backend thật).
        let dot = div()
            .id("status-connection")
            .size(px(10.))
            .flex_none()
            .rounded_full()
            .bg(dot_color)
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(dot_tip.clone()).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| {
                this.connection = match this.connection {
                    Connection::Ready => Connection::Lost("Network unreachable".to_string()),
                    Connection::Lost(_) => Connection::Ready,
                };
                cx.notify();
            }));

        // Số phiên bản: bấm mở hộp thoại Giới thiệu; chấm xanh khi có bản mới.
        let mut version = h_flex()
            .id("status-version")
            .gap_1p5()
            .items_center()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_open_about(window, cx);
            }))
            .child(app_version());
        if self.update != UpdateState::UpToDate {
            version = version.child(div().size(px(6.)).flex_none().rounded_full().bg(pal.primary));
        }

        h_flex()
            .h(px(28.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_4()
            .items_center()
            .bg(pal.sidebar)
            .border_t_1()
            .border_color(pal.border)
            .text_xs()
            .text_color(pal.muted_fg)
            .child(transfers)
            .child(div().flex_1())
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().child(storage_text))
                    .child(progress_bar(pal, fraction, quota_color).w(px(96.)).flex_none()),
            )
            .child(version)
            .child(dot)
            .into_any_element()
    }
}
