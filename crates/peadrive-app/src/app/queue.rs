//! Hàng đợi: hỏi lõi mỗi 0,5 giây (như bản cũ) và gửi lệnh tạm dừng / tiếp tục / huỷ / chạy lại.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui_kit::*;
use peadrive_core::engine::{QueueItem, WatchInfo};
use peadrive_core::service::{QueueSnapshot, Readiness, Result, Service};

use super::PeaDriveApp;
use super::session::Session;
use crate::data::{Direction, NetError, TaskStatus, TransferTask};
use crate::state::Connection;

const QUEUE_EVERY: Duration = Duration::from_millis(500);

impl PeaDriveApp {
    pub(crate) fn toggle_queue(&mut self, cx: &mut Context<Self>) {
        self.queue_open = !self.queue_open;
        cx.notify();
    }

    pub(crate) fn start_queue_poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let snapshot = backend
                    .call(|s| async move {
                        let queue = s.queue().await?;
                        Ok((queue, s.smart_list()?))
                    })
                    .await;
                let alive = this.update_in(cx, |this, window, cx| {
                    if let Ok((snapshot, watches)) = snapshot {
                        this.apply_watches(watches, cx);
                        this.apply_queue(snapshot, window, cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor().timer(QUEUE_EVERY).await;
            }
        })
        .detach();
    }

    fn apply_watches(&mut self, watches: Vec<WatchInfo>, cx: &mut Context<Self>) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        if self.session == Session::Ready && self.data.set_watches(watches, now) {
            cx.notify();
        }
    }

    fn apply_queue(&mut self, snapshot: QueueSnapshot, window: &mut Window, cx: &mut Context<Self>) {
        if self.session != Session::Ready {
            return;
        }
        let connection = match snapshot.readiness {
            Readiness::Offline => Connection::Lost(NetError::Unreachable),
            _ => Connection::Ready,
        };
        if connection != self.connection {
            let restored = connection == Connection::Ready;
            self.connection = connection;
            // Có mạng lại: nạp lại thứ đang xem.
            if restored {
                self.refresh_listing(window, cx);
            }
            cx.notify();
        }

        let paused = snapshot.queue.paused;
        let tasks: Vec<TransferTask> = snapshot
            .queue
            .items
            .into_iter()
            .map(|item| task_from(item, paused))
            .collect();
        if tasks == self.data.tasks {
            return;
        }
        let downloaded = newly_done(&self.data.tasks, &tasks, Direction::Download);
        if newly_done(&self.data.tasks, &tasks, Direction::Upload) {
            self.drive_stale = true;
        }
        self.data.tasks = tasks;
        // Vừa có tệp tải xuống xong: nó đã nằm trên máy.
        if downloaded && self.layout.is_dual() {
            self.refresh_local(window, cx);
        }
        self.refresh_after_uploads(window, cx);
        cx.notify();
    }

    /// Nạp lại thư mục Drive (và dung lượng) khi có tệp tải lên xong; còn đang tải thì tối đa 5 giây một lần.
    fn refresh_after_uploads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drive_stale {
            return;
        }
        let uploading = self.data.tasks.iter().any(|t| {
            t.direction == Direction::Upload
                && matches!(t.status, TaskStatus::Running | TaskStatus::Queued)
        });
        let recent = self
            .drive_refreshed
            .is_some_and(|at| at.elapsed() < Duration::from_secs(5));
        if uploading && recent {
            return;
        }
        self.drive_stale = false;
        self.drive_refreshed = Some(Instant::now());
        self.refresh_listing(window, cx);
        self.load_quota(window, cx);
    }

    /// Gửi một lệnh hàng đợi tới lõi; nhịp hỏi kế tiếp sẽ cập nhật giao diện.
    fn queue_command(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        command: impl FnOnce(&Service) -> Result<()> + Send + 'static,
    ) {
        self.call_app(
            window,
            cx,
            move |s| async move { command(&s) },
            |this, result, window, cx| {
                if let Err(err) = result {
                    this.notify_error(&err, window, cx);
                }
            },
        );
    }

    pub(crate) fn queue_pause_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_command(window, cx, |s| s.pause_all());
    }

    pub(crate) fn queue_resume_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // "Tiếp tục tất cả" chạy lại cả những tác vụ được tạm dừng riêng lẻ.
        let paused: Vec<String> = self
            .data
            .tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Paused)
            .map(|t| t.id.to_string())
            .collect();
        self.queue_command(window, cx, move |s| {
            s.resume_all()?;
            paused.iter().try_for_each(|id| s.retry(id))
        });
    }

    pub(crate) fn queue_clear_finished(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_command(window, cx, |s| s.clear_finished().map(drop));
    }

    pub(crate) fn task_pause(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_command(window, cx, move |s| s.pause(&id.to_string()));
    }

    pub(crate) fn task_resume(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_command(window, cx, move |s| s.retry(&id.to_string()));
    }

    pub(crate) fn task_retry(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_command(window, cx, move |s| s.retry(&id.to_string()));
    }

    pub(crate) fn task_cancel(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_command(window, cx, move |s| s.stop(&id.to_string()));
    }
}

/// Có tác vụ theo hướng `direction` vừa chuyển sang hoàn tất so với lần hỏi trước.
fn newly_done(before: &[TransferTask], now: &[TransferTask], direction: Direction) -> bool {
    let done = |task: &&TransferTask| task.direction == direction && task.status == TaskStatus::Done;
    let known: HashSet<u32> = before.iter().filter(done).map(|t| t.id).collect();
    now.iter().filter(done).any(|t| !known.contains(&t.id))
}

/// `queue_paused`: hàng đợi đang tạm dừng toàn cục thì tác vụ chờ cũng là "tạm dừng".
fn task_from(item: QueueItem, queue_paused: bool) -> TransferTask {
    let status = match item.status {
        "waiting" if queue_paused => TaskStatus::Paused,
        "working" => TaskStatus::Running,
        "paused" | "restored" | "held" => TaskStatus::Paused,
        "completed" | "skipped" => TaskStatus::Done,
        "failed" => TaskStatus::Failed,
        "cancelled" => TaskStatus::Canceled,
        _ => TaskStatus::Queued,
    };
    TransferTask {
        id: item.id.parse().unwrap_or_default(),
        name: item.name,
        direction: if item.direction == "upload" {
            Direction::Upload
        } else {
            Direction::Download
        },
        account: item.account,
        total: item.total_bytes,
        done: item.done_bytes,
        speed: item.speed,
        status,
        note: item.error_msg,
    }
}
