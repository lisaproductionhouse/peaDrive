//! Panel hàng đợi truyền tải (đóng / mở được, nằm phía dưới vùng làm việc).
//!
//! * Thanh đầu: tiêu đề + tóm tắt theo trạng thái + điều khiển chung (tạm dừng / tiếp tục tất cả,
//!   dọn danh sách đã xong).
//! * Mỗi tác vụ hai dòng: tên tệp (trên) và tài khoản · đã truyền / tổng (dưới); kèm chiều truyền tải,
//!   thanh tiến trình %, tốc độ, trạng thái chi tiết (thời gian còn lại, lý do lỗi) và nút thao tác.
//! * Mọi số liệu nhảy liên tục (%, tốc độ, dung lượng) dùng font đơn cách trong ô có bề rộng cố định,
//!   nên giá trị đổi không làm xô layout.

use std::ops::Range;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::*;

use crate::app::PeaDriveApp;
use crate::data::{Direction, TaskStatus, TransferTask};
use crate::format::{format_eta, format_percent, format_size, format_speed};
use crate::i18n::{Key, eta_left, queue_summary, t};
use crate::state::Connection;
use crate::ui::icons;
use crate::ui::palette::Palette;
use crate::ui::widgets::{action_button, empty_state, progress_bar};

impl PeaDriveApp {
    pub(crate) fn render_queue_panel(
        &self,
        pal: Palette,
        height: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let counts = self.data.queue_counts();
        // Font đơn cách của theme (Consolas / Menlo / DejaVu Sans Mono) cho các ô số.
        let mono: SharedString = cx.theme().mono_font_family.clone();

        let header = h_flex()
            .h(px(40.))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(pal.border)
            .child(
                div()
                    .flex_none()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(lang, Key::Transfers)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(queue_summary(
                        lang,
                        counts.running,
                        counts.queued,
                        counts.paused,
                        counts.failed,
                        matches!(self.connection, Connection::Lost(_)),
                    )),
            )
            .child(div().flex_1())
            .child(
                action_button(
                    "q-pause-all",
                    icons::pause(),
                    t(lang, Key::PauseAll),
                    t(lang, Key::PauseAll),
                    false,
                    counts.running + counts.queued == 0,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.queue_pause_all(window, cx);
                })),
            )
            .child(
                action_button(
                    "q-resume-all",
                    icons::play(),
                    t(lang, Key::ResumeAll),
                    t(lang, Key::ResumeAll),
                    false,
                    counts.paused == 0,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.queue_resume_all(window, cx);
                })),
            )
            .child(
                action_button(
                    "q-clear",
                    icons::eraser(),
                    t(lang, Key::ClearFinished),
                    t(lang, Key::ClearFinished),
                    false,
                    counts.done + counts.canceled == 0,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.queue_clear_finished(window, cx);
                })),
            )
            .child(
                Button::new("q-close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_queue(cx);
                    })),
            );

        // Danh sách ảo: hàng đợi dài (tải cả nghìn tệp) vẫn mượt.
        let body = div().relative().flex_1().min_h_0().w_full();
        let body = if self.data.tasks.is_empty() {
            body.child(empty_state(pal, t(lang, Key::NoTransfers)))
        } else {
            body.child(
                uniform_list(
                    "queue-rows",
                    self.data.tasks.len(),
                    cx.processor(move |this, range: Range<usize>, _, cx| {
                        range
                            .filter_map(|ix| this.data.tasks.get(ix))
                            .map(|task| this.task_row(pal, &mono, task, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.queue_scroll)
                .size_full(),
            )
            .vertical_scrollbar(&self.queue_scroll)
        };

        v_flex()
            .w_full()
            .h(height)
            .flex_none()
            .bg(pal.bg)
            .border_t_1()
            .border_color(pal.border)
            .child(header)
            .child(body)
            .into_any_element()
    }

    /// Một tác vụ: chiều truyền tải | tên + tài khoản · đã/tổng | tiến trình % | tốc độ | trạng thái | nút.
    fn task_row(
        &self,
        pal: Palette,
        mono: &SharedString,
        task: &TransferTask,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.lang;
        let id = task.id;
        // Khóa phần tử theo id tác vụ để tooltip / trạng thái không nhảy sang dòng khác.
        let ix = id as usize;
        let fraction = task.fraction();
        let finished = matches!(task.status, TaskStatus::Done | TaskStatus::Canceled);

        let (dir_icon, dir_color) = match task.direction {
            Direction::Upload => (IconName::ArrowUp, pal.green),
            Direction::Download => (IconName::ArrowDown, pal.blue),
        };
        let (status_color, bar_color) = match &task.status {
            TaskStatus::Queued => (pal.muted_fg, pal.muted_fg),
            TaskStatus::Running => (pal.blue, pal.primary),
            TaskStatus::Paused => (pal.warning, pal.warning),
            TaskStatus::Done => (pal.success, pal.success),
            TaskStatus::Failed => (pal.danger, pal.danger),
            TaskStatus::Canceled => (pal.muted_fg, pal.muted_fg),
        };

        // Trạng thái chi tiết: thời gian còn lại khi đang chạy, lý do khi lỗi, chờ mạng khi mất kết nối.
        let offline = self.connection != Connection::Ready;
        let status_text = match &task.status {
            TaskStatus::Queued | TaskStatus::Running if offline => {
                t(lang, Key::WaitingNetwork).to_string()
            }
            TaskStatus::Queued => t(lang, Key::StatusQueued).to_string(),
            // Giai đoạn đặc biệt (chuẩn bị, kiểm tra MD5, copy dự phòng...) lõi báo sẵn.
            TaskStatus::Running if !task.note.is_empty() => task.note.clone(),
            TaskStatus::Running => {
                let running = t(lang, Key::StatusRunning);
                match task.total.saturating_sub(task.done).checked_div(task.speed) {
                    Some(eta) => format!("{running} · {}", eta_left(lang, &format_eta(eta))),
                    // Chưa đo được tốc độ: không đoán thời gian còn lại.
                    None => running.to_string(),
                }
            }
            TaskStatus::Paused => t(lang, Key::StatusPaused).to_string(),
            TaskStatus::Done => t(lang, Key::StatusDone).to_string(),
            TaskStatus::Failed if task.note.is_empty() => t(lang, Key::StatusFailed).to_string(),
            TaskStatus::Failed => format!("{}: {}", t(lang, Key::StatusFailed), task.note),
            TaskStatus::Canceled => t(lang, Key::StatusCanceled).to_string(),
        };
        let speed_text = if task.status == TaskStatus::Running {
            format_speed(task.speed, lang)
        } else {
            "—".to_string()
        };

        // ── Tên + tài khoản · đã/tổng ──
        let name_cell = v_flex()
            .flex_1()
            .min_w_0()
            .gap_0p5()
            .child(div().text_sm().truncate().child(task.name.clone()))
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .overflow_hidden()
                    .text_xs()
                    .text_color(pal.muted_fg)
                    .child(div().min_w_0().truncate().child(task.account.clone()))
                    .child(div().flex_none().child("·"))
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .font_family(mono.clone())
                            .child(format!(
                                "{} / {}",
                                format_size(task.done, lang),
                                format_size(task.total, lang)
                            )),
                    ),
            );

        // ── Thanh tiến trình + % (số đơn cách, canh phải) ──
        let progress = h_flex()
            .w(px(172.))
            .flex_none()
            .gap_2()
            .items_center()
            .child(
                progress_bar(pal, fraction, bar_color)
                    .w(px(116.))
                    .flex_none(),
            )
            .child(
                h_flex()
                    .w(px(44.))
                    .flex_none()
                    .justify_end()
                    .font_family(mono.clone())
                    .text_xs()
                    .child(format_percent(fraction)),
            );

        // ── Tốc độ ──
        let speed = h_flex()
            .w(px(92.))
            .flex_none()
            .justify_end()
            .font_family(mono.clone())
            .text_xs()
            .text_color(pal.muted_fg)
            .child(speed_text);

        // ── Trạng thái chi tiết (tooltip hiện đủ khi bị cắt, ví dụ lý do lỗi dài) ──
        let status_full = status_text.clone();
        let status = div()
            .id(("task-status", ix))
            .w(px(176.))
            .flex_none()
            .truncate()
            .text_xs()
            .text_color(status_color)
            .child(status_text)
            .tooltip(move |window, cx| Tooltip::new(status_full.clone()).build(window, cx));

        // ── Nút thao tác theo trạng thái ──
        let mut actions = h_flex().w(px(64.)).flex_none().gap_1().justify_end();
        match &task.status {
            TaskStatus::Running | TaskStatus::Queued => {
                actions = actions
                    .child(
                        task_button(("task-pause", ix), icons::pause(), t(lang, Key::TaskPause))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.task_pause(id, window, cx);
                            })),
                    )
                    .child(cancel_button(ix, t(lang, Key::Cancel)).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.task_cancel(id, window, cx);
                        },
                    )));
            }
            TaskStatus::Paused => {
                actions = actions
                    .child(
                        task_button(("task-resume", ix), icons::play(), t(lang, Key::TaskResume))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.task_resume(id, window, cx);
                            })),
                    )
                    .child(cancel_button(ix, t(lang, Key::Cancel)).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.task_cancel(id, window, cx);
                        },
                    )));
            }
            TaskStatus::Failed => {
                actions = actions
                    .child(
                        task_button(("task-retry", ix), icons::retry(), t(lang, Key::TaskRetry))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.task_retry(id, window, cx);
                            })),
                    )
                    .child(cancel_button(ix, t(lang, Key::Cancel)).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.task_cancel(id, window, cx);
                        },
                    )));
            }
            TaskStatus::Canceled => {
                actions = actions.child(
                    task_button(("task-retry", ix), icons::retry(), t(lang, Key::TaskRetry))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.task_retry(id, window, cx);
                        })),
                );
            }
            TaskStatus::Done => {}
        }

        let mut row = h_flex()
            .h(px(48.))
            .w_full()
            .flex_none()
            .pl_3()
            .pr_4()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(pal.border.opacity(0.5))
            .child(
                div()
                    .w(px(20.))
                    .flex_none()
                    .child(Icon::new(dir_icon).small().text_color(dir_color)),
            )
            .child(name_cell)
            .child(progress)
            .child(speed)
            .child(status)
            .child(actions);
        if finished {
            row = row.opacity(0.65);
        }
        row.into_any_element()
    }
}

/// Nút icon nhỏ cho một tác vụ.
fn task_button(id: (&'static str, usize), icon: Icon, tip: &'static str) -> Button {
    Button::new(id).ghost().xsmall().icon(icon).tooltip(tip)
}

fn cancel_button(ix: usize, tip: &'static str) -> Button {
    task_button(("task-cancel", ix), Icon::new(IconName::Close), tip)
}
