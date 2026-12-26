//! Hàng đợi truyền tải: điều khiển chung, thao tác từng tác vụ và bộ mô phỏng tiến trình.
//!
//! MOCK: `start_transfer_simulation` giả lập bộ truyền tải bằng một vòng lặp định kỳ làm các tác vụ
//! đang chạy tiến dần (xem `MockData::tick_transfers`). Bản thật thay bằng tiến độ nhận từ bộ truyền
//! tải; các hàm `task_*` / `queue_*` chuyển thành lệnh gửi cho bộ truyền tải đó.

use std::time::Duration;

use gpui_kit::*;

use super::PeaDriveApp;
use crate::data::NetError;
use crate::state::Connection;

/// Chu kỳ mô phỏng và khoảng thời gian (giây) mỗi chu kỳ đại diện.
const SIM_TICK: Duration = Duration::from_millis(250);
const SIM_DT: f32 = 0.25;
/// Thời gian "kết nối lại" giả lập.
const RECONNECT_LATENCY: Duration = Duration::from_millis(800);

impl PeaDriveApp {
    /// Chạy nền suốt vòng đời cửa sổ; tự thoát khi cửa sổ (entity) đã đóng.
    pub(crate) fn start_transfer_simulation(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SIM_TICK).await;
                if this.update(cx, |this, cx| this.tick_transfers(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Một bước mô phỏng; chỉ vẽ lại khi có tác vụ thay đổi (không tốn gì khi hàng đợi rảnh).
    fn tick_transfers(&mut self, cx: &mut Context<Self>) {
        let max_parallel = self.settings.parallel_files.max(1) as usize;
        let online = self.connection == Connection::Ready;
        let moved = self
            .data
            .tick_transfers(SIM_DT, max_parallel, online, &mut self.sim_rng);
        // Smart Upload: "phát hiện" tệp mới ở các thư mục đang theo dõi (xem `MockData::tick_smart_upload`).
        let detected = self.data.tick_smart_upload(SIM_DT, &mut self.sim_rng);
        // Menu Smart Upload đang mở: vẽ lại để dòng "x giây trước" chạy.
        let refresh_menu = self.smart_menu_open && self.data.watch_count() > 0;
        // Tiến độ "tải" bản cập nhật (banner / màn hình khóa).
        let updating = self.tick_update(SIM_DT);
        if moved || detected || refresh_menu || updating {
            cx.notify();
        }
    }

    // ── Kết nối ───────────────────────────────────────────────────────────

    /// MOCK: bản debug bấm vào chấm trạng thái để thử cảnh mất mạng / có mạng lại.
    pub(crate) fn toggle_mock_connection(&mut self, cx: &mut Context<Self>) {
        self.connection = match self.connection {
            Connection::Ready => Connection::Lost(NetError::Unreachable),
            Connection::Lost(_) => Connection::Ready,
        };
        cx.notify();
    }

    /// Nút "Thử lại" trên dải mất kết nối. MOCK: luôn kết nối lại được sau một lúc.
    pub(crate) fn retry_connection(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting || self.connection == Connection::Ready {
            return;
        }
        self.reconnecting = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RECONNECT_LATENCY).await;
            let _ = this.update(cx, |this, cx| {
                this.reconnecting = false;
                this.connection = Connection::Ready;
                cx.notify();
            });
        })
        .detach();
    }

    // ── Điều khiển chung ──────────────────────────────────────────────────

    pub(crate) fn toggle_queue(&mut self, cx: &mut Context<Self>) {
        self.queue_open = !self.queue_open;
        cx.notify();
    }

    pub(crate) fn queue_pause_all(&mut self, cx: &mut Context<Self>) {
        self.data.pause_all();
        cx.notify();
    }

    pub(crate) fn queue_resume_all(&mut self, cx: &mut Context<Self>) {
        self.data.resume_all();
        cx.notify();
    }

    pub(crate) fn queue_clear_finished(&mut self, cx: &mut Context<Self>) {
        self.data.clear_finished();
        cx.notify();
    }

    // ── Từng tác vụ ───────────────────────────────────────────────────────

    pub(crate) fn task_pause(&mut self, id: u32, cx: &mut Context<Self>) {
        self.data.pause_task(id);
        cx.notify();
    }

    pub(crate) fn task_resume(&mut self, id: u32, cx: &mut Context<Self>) {
        self.data.resume_task(id);
        cx.notify();
    }

    pub(crate) fn task_retry(&mut self, id: u32, cx: &mut Context<Self>) {
        self.data.retry_task(id);
        cx.notify();
    }

    pub(crate) fn task_cancel(&mut self, id: u32, cx: &mut Context<Self>) {
        self.data.cancel_task(id);
        cx.notify();
    }
}
