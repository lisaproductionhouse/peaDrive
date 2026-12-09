//! Panel hàng đợi truyền tải (đóng / mở được, nằm phía dưới vùng làm việc).
//!
//! Phần 1 chỉ dựng khung + danh sách chỉ-đọc. Phần 5 bổ sung điều khiển chung
//! (tạm dừng / tiếp tục / dọn) và nút thao tác từng dòng.

use gpui_kit::component::{
    Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::data::{Direction, TaskStatus, TransferTask};
use crate::format::{format_percent, format_speed};
use crate::i18n::{Key, Lang, t};
use crate::ui::palette::Palette;
use crate::ui::widgets::{empty_state, progress_bar};

impl PeaDriveApp {
    pub(crate) fn render_queue_panel(&self, pal: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;

        let header = h_flex()
            .h(px(36.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(pal.border)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(lang, Key::Transfers)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(self.data.tasks.len().to_string()),
            )
            .child(div().flex_1())
            .child(
                Button::new("queue-close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.queue_open = false;
                        cx.notify();
                    })),
            );

        let mut body = v_flex()
            .id("queue-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll();
        if self.data.tasks.is_empty() {
            body = body.child(empty_state(pal, t(lang, Key::NoTransfers)));
        }
        for task in &self.data.tasks {
            body = body.child(task_row(pal, lang, task));
        }

        v_flex()
            .w_full()
            .h(px(230.))
            .flex_none()
            .bg(pal.bg)
            .border_t_1()
            .border_color(pal.border)
            .child(header)
            .child(body)
            .into_any_element()
    }
}

/// Một dòng tác vụ. Các cột số có bề rộng cố định + canh phải để số nhảy không làm xô layout.
fn task_row(pal: Palette, lang: Lang, task: &TransferTask) -> Div {
    let (dir_icon, dir_color) = match task.direction {
        Direction::Upload => (IconName::ArrowUp, pal.green),
        Direction::Download => (IconName::ArrowDown, pal.blue),
    };
    let (status_text, status_color) = match &task.status {
        TaskStatus::Queued => (t(lang, Key::StatusQueued), pal.muted_fg),
        TaskStatus::Running => (t(lang, Key::StatusRunning), pal.blue),
        TaskStatus::Paused => (t(lang, Key::StatusPaused), pal.warning),
        TaskStatus::Done => (t(lang, Key::StatusDone), pal.success),
        TaskStatus::Failed(_) => (t(lang, Key::StatusFailed), pal.danger),
    };
    let bar_color = match &task.status {
        TaskStatus::Done => pal.success,
        TaskStatus::Failed(_) => pal.danger,
        TaskStatus::Paused => pal.warning,
        _ => pal.primary,
    };
    let speed_text = if task.status == TaskStatus::Running {
        format_speed(task.speed, lang)
    } else {
        "—".to_string()
    };

    h_flex()
        .h(px(34.))
        .w_full()
        .flex_none()
        .px_3()
        .gap_3()
        .items_center()
        .border_b_1()
        .border_color(pal.border.opacity(0.5))
        .child(Icon::new(dir_icon).small().text_color(dir_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .child(task.name.clone()),
        )
        .child(
            div()
                .w(px(170.))
                .flex_none()
                .truncate()
                .text_xs()
                .text_color(pal.muted_fg)
                .child(task.account.clone()),
        )
        .child(
            progress_bar(pal, task.fraction(), bar_color)
                .w(px(130.))
                .flex_none(),
        )
        .child(
            h_flex()
                .w(px(40.))
                .flex_none()
                .text_xs()
                .justify_end()
                .child(format_percent(task.fraction())),
        )
        .child(
            h_flex()
                .w(px(84.))
                .flex_none()
                .text_xs()
                .justify_end()
                .text_color(pal.muted_fg)
                .child(speed_text),
        )
        .child(
            div()
                .w(px(92.))
                .flex_none()
                .text_xs()
                .text_color(status_color)
                .child(status_text),
        )
}
