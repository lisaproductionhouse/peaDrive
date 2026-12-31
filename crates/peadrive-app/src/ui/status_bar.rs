//! Thanh trạng thái đáy: dung lượng Drive, tốc độ tổng, phiên bản và chấm kết nối (ngoài cùng bên phải).
//! Kèm dải "mất kết nối" hiện dưới header.

use gpui_kit::component::{
    Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    spinner::Spinner,
    tooltip::Tooltip,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::format::{app_version, format_size, format_speed, format_usage};
use crate::i18n::{Key, net_error, queue_summary, t, tf};
use crate::state::{Connection, DriveArea, UpdateState};
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{progress_bar, v_divider};

impl PeaDriveApp {
    /// Mất kết nối: nói rõ chuyện gì đang xảy ra và cho thử lại.
    pub(crate) fn render_offline_banner(
        &self,
        pal: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let lang = self.lang;
        let Connection::Lost(reason) = self.connection else {
            return None;
        };
        let banner = h_flex()
            .w_full()
            .flex_none()
            .px_3()
            .py_1p5()
            .gap_2()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(pal.border)
            .bg(pal.danger.opacity(0.14))
            .text_xs()
            .child(icons::offline().small().text_color(pal.danger))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(format!(
                        "{} ({})",
                        t(lang, Key::OfflineBanner),
                        net_error(lang, reason)
                    )),
            )
            .child(
                Button::new("offline-retry")
                    .xsmall()
                    .icon(icons::retry())
                    .label(t(lang, Key::TaskRetry))
                    .loading(self.reconnecting)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.retry_connection(window, cx);
                    })),
            );
        Some(banner.into_any_element())
    }

    pub(crate) fn render_status_bar(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let (down, up) = self.data.speeds();
        let active = self.data.active_task_count();

        let (dot_color, dot_tip) = match &self.connection {
            Connection::Ready => (pal.success, t(lang, Key::Ready).to_string()),
            Connection::Lost(reason) => (
                pal.danger,
                format!(
                    "{}: {}",
                    t(lang, Key::ConnectionLost),
                    net_error(lang, *reason)
                ),
            ),
        };

        let activity_text = if active > 0 && matches!(self.connection, Connection::Lost(_)) {
            queue_summary(lang, active, 0, 0, 0, true)
        } else if active > 0 {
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
                this.toggle_queue(cx);
            }));

        // Chấm kết nối. Bản debug: bấm vào để xem thử cảnh mất kết nối.
        let mut dot = div()
            .id("status-connection")
            .size(px(10.))
            .flex_none()
            .rounded_full()
            .bg(dot_color)
            .tooltip(move |window, cx| Tooltip::new(dot_tip.clone()).build(window, cx));
        if self.connection != Connection::Ready {
            dot = dot.cursor_pointer().on_click(cx.listener(|this, _, window, cx| {
                this.retry_connection(window, cx);
            }));
        }

        // Đang quét tệp được thả vào (tính dung lượng trước khi đưa vào hàng đợi).
        let scanning = (self.scanning > 0).then(|| {
            h_flex()
                .gap_1p5()
                .items_center()
                .child(Spinner::new().xsmall())
                .child(t(lang, Key::ScanningFiles))
        });
        let shortcuts = Button::new("status-shortcuts")
            .ghost()
            .xsmall()
            .icon(icons::keyboard())
            .tooltip(t(lang, Key::TipShortcuts))
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_open_shortcuts(window, cx);
            }));

        let coffee = Button::new("status-coffee")
            .ghost()
            .xsmall()
            .icon(icons::coffee())
            .tooltip(t(lang, Key::TipBuyCoffee))
            .on_click(cx.listener(|this, _, window, cx| {
                this.action_open_coffee(window, cx);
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
            .child(self.render_quota(pal))
            .child(v_divider(pal))
            .child(transfers)
            .children(scanning)
            .child(div().flex_1())
            .child(shortcuts)
            .child(coffee)
            .child(version)
            .child(dot)
            .into_any_element()
    }

    /// Dung lượng Drive của tài khoản đang dùng, gọn một dòng: "14,4 / 15,0 GB" + vạch mảnh.
    fn render_quota(&self, pal: Palette) -> Stateful<Div> {
        let lang = self.lang;
        let account = self.data.active_account();
        let fraction = if account.quota_total == 0 {
            0.0
        } else {
            account.quota_used as f32 / account.quota_total as f32
        };
        let color = if fraction > 0.9 {
            pal.danger
        } else if fraction > 0.75 {
            pal.warning
        } else {
            pal.primary
        };
        let tip: SharedString = format!(
            "{}: {} / {}",
            t(lang, DriveArea::Storage.label_key()),
            format_size(account.quota_used, lang),
            format_size(account.quota_total, lang)
        )
        .into();

        h_flex()
            .id("status-quota")
            .flex_none()
            .gap_2()
            .items_center()
            .whitespace_nowrap()
            .child(format_usage(account.quota_used, account.quota_total, lang))
            .child(progress_bar(pal, fraction, color).w(px(56.)).h(px(3.)).flex_none())
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
    }
}
