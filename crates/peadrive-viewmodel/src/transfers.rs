//! Bảng hàng đợi truyền file và dòng trạng thái, dựng từ `QueueView` (giao diện hỏi mỗi 0,5 giây).

use peadrive_core::engine::{QueueItem, QueueView};

use crate::format;

/// Chỉ vẽ tối đa ngần này dòng; phần còn lại gộp thành "… và N mục khác".
pub const MAX_ROWS: usize = 400;
pub const EMPTY_QUEUE: &str = "Không có tiến trình nào trong hàng đợi. Chọn file rồi bấm Tải lên / Tải xuống, hoặc kéo thả giữa hai khung.";

pub fn status_label(status: &str) -> &str {
    match status {
        "restored" => "Chưa xong từ lần trước",
        "held" => "Để sau",
        "waiting" => "Đang chờ",
        "working" => "Đang truyền",
        "paused" => "Tạm dừng",
        "completed" => "Hoàn tất",
        "skipped" => "Đã có sẵn",
        "failed" => "Lỗi",
        "cancelled" => "Đã huỷ",
        other => other,
    }
}

/// Đang chạy lên đầu, rồi đang chờ, lỗi, cuối cùng là đã xong.
fn rank(status: &str) -> u8 {
    match status {
        "working" | "paused" => 0,
        "waiting" | "restored" | "held" => 1,
        "failed" => 2,
        _ => 3,
    }
}

fn is_active(status: &str) -> bool {
    matches!(status, "waiting" | "working" | "paused")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub upload: bool,
    pub name: String,
    pub source: String,
    pub destination: String,
    pub status: String,
    pub status_label: String,
    /// Rỗng nếu không lỗi.
    pub error: String,
    pub size_text: String,
    /// 0–100.
    pub percent: f32,
    pub speed: u64,
    pub eta_text: String,
    /// Có nút "Thử lại" (`failed`) / "Tiếp tục" (`restored`, `held`).
    pub retry: Option<&'static str>,
    /// Chú thích nút ✕ (gọi `Service::cancel(Some(id))`).
    pub remove_tooltip: &'static str,
}

impl Row {
    fn new(i: &QueueItem) -> Self {
        let percent = match (i.total_bytes, i.status) {
            (0, "completed") => 100.0,
            (0, _) => 0.0,
            (total, _) => (i.done_bytes as f64 / total as f64 * 100.0).min(100.0) as f32,
        };
        let done_status = matches!(i.status, "completed" | "skipped");
        // Dung lượng chưa rõ (file Google đang chờ xuất) → "—" thay vì "0 B / 0 B".
        let size_text = if i.total_bytes == 0 && i.done_bytes == 0 && !done_status {
            "—".to_string()
        } else {
            format!("{} / {}", format::bytes(i.done_bytes), format::bytes(i.total_bytes))
        };
        let eta_text = if i.status == "working" && i.speed > 0 {
            format::eta(i.total_bytes.saturating_sub(i.done_bytes) as f64 / i.speed as f64)
        } else {
            "—".into()
        };
        Self {
            id: i.id.clone(),
            upload: i.direction == "upload",
            name: i.name.clone(),
            source: i.source.clone(),
            destination: i.destination.clone(),
            status: i.status.to_string(),
            status_label: status_label(i.status).to_string(),
            error: i.error_msg.clone(),
            size_text,
            percent,
            speed: if i.status == "working" { i.speed } else { 0 },
            eta_text,
            retry: match i.status {
                "failed" => Some("Thử lại từ chỗ đã dừng"),
                "restored" | "held" => Some("Tiếp tục"),
                _ => None,
            },
            remove_tooltip: if is_active(i.status) || matches!(i.status, "restored" | "held") { "Huỷ tác vụ" } else { "Xoá khỏi danh sách" },
        }
    }
}

/// Câu ở thanh trạng thái. Tốc độ (`speed`) vẽ riêng trong khung cố định, nối bằng " · ".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLine {
    pub text: String,
    pub speed: u64,
    /// Màu cảnh báo (mọi thứ đang tạm dừng).
    pub paused: bool,
}

#[derive(Debug, Clone)]
pub struct QueueModel {
    pub rows: Vec<Row>,
    /// Số dòng không vẽ vì vượt [`MAX_ROWS`].
    pub more: usize,
    /// Số tác vụ còn dang dở (huy hiệu trên nút hàng đợi; 0 = ẩn).
    pub active: usize,
    /// `true` → nút là "Tiếp tục" (`resume_all`); ngược lại "Tạm dừng tất cả" (`pause_all`).
    pub paused: bool,
    pub pause_label: &'static str,
    /// Số thư mục Smart Upload đang theo dõi (0 = ẩn nút ⚡).
    pub smart: usize,
    /// `None` = rảnh: không hiện chữ.
    pub status: Option<StatusLine>,
    /// "3/5 xong" (rỗng nếu hàng đợi trống) và tốc độ tổng.
    pub summary: (String, u64),
}

pub fn queue_model(view: &QueueView) -> QueueModel {
    let items = &view.items;
    let active: Vec<&QueueItem> = items.iter().filter(|i| is_active(i.status)).collect();
    let working: Vec<&QueueItem> = items.iter().filter(|i| i.status == "working").collect();
    let speed: u64 = working.iter().map(|i| i.speed).sum();

    let status = if active.is_empty() {
        None
    } else if view.paused {
        Some(StatusLine { text: "Tác vụ đang tạm dừng".into(), speed: 0, paused: true })
    } else {
        let total: u64 = active.iter().map(|i| i.total_bytes).sum();
        let done: u64 = active.iter().map(|i| i.done_bytes).sum();
        let pct = if total > 0 { (done as f64 / total as f64 * 100.0).floor() as u64 } else { 0 };
        let up = !working.is_empty() && working.iter().all(|i| i.direction == "upload");
        let what = if up { "Đang tải lên" } else { "Đang truyền file" };
        Some(StatusLine { text: format!("{what} ({pct}%) · còn {} file", active.len()), speed, paused: false })
    };

    let finished = items.iter().filter(|i| matches!(i.status, "completed" | "skipped")).count();
    let summary = if items.is_empty() { (String::new(), 0) } else { (format!("{finished}/{} xong", items.len()), speed) };

    let mut sorted: Vec<&QueueItem> = items.iter().collect();
    sorted.sort_by_key(|i| rank(i.status)); // ổn định: cùng hạng giữ thứ tự của lõi
    QueueModel {
        rows: sorted.iter().take(MAX_ROWS).map(|i| Row::new(i)).collect(),
        more: sorted.len().saturating_sub(MAX_ROWS),
        active: active.len(),
        paused: view.paused,
        pause_label: if view.paused { "Tiếp tục" } else { "Tạm dừng tất cả" },
        smart: view.smart,
        status,
        summary,
    }
}

/// Khi một đợt truyền kết thúc thì làm mới khung đích (một lần).
#[derive(Debug, Clone, Default)]
pub struct RefreshTracker {
    uploaded: bool,
    downloaded: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Refresh {
    /// Nạp lại khung Drive (giữ vùng chọn) và dung lượng Drive.
    pub drive: bool,
    /// Nạp lại khung máy.
    pub local: bool,
}

impl RefreshTracker {
    pub fn observe(&mut self, view: &QueueView) -> Refresh {
        for i in view.items.iter().filter(|i| i.status == "working") {
            if i.direction == "upload" {
                self.uploaded = true;
            } else {
                self.downloaded = true;
            }
        }
        if view.items.iter().any(|i| is_active(i.status)) {
            return Refresh::default();
        }
        Refresh { drive: std::mem::take(&mut self.uploaded), local: std::mem::take(&mut self.downloaded) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, direction: &'static str, status: &'static str, done: u64, total: u64, speed: u64) -> QueueItem {
        QueueItem {
            id: id.into(),
            direction,
            name: id.into(),
            source: String::new(),
            destination: String::new(),
            status,
            error_msg: if status == "failed" { "Mất mạng".into() } else { String::new() },
            done_bytes: done,
            total_bytes: total,
            speed,
        }
    }

    fn view(items: Vec<QueueItem>, paused: bool) -> QueueView {
        QueueView { paused, items, smart: 0 }
    }

    #[test]
    fn rows_are_ordered_and_labelled() {
        let m = queue_model(&view(
            vec![
                item("done", "download", "completed", 10, 10, 0),
                item("fail", "upload", "failed", 1, 10, 0),
                item("wait", "upload", "waiting", 0, 0, 0),
                item("run", "upload", "working", 1 << 20, 3 << 20, 1 << 20),
                item("old", "download", "restored", 5, 10, 0),
            ],
            false,
        ));
        assert_eq!(m.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["run", "wait", "old", "fail", "done"]);
        assert_eq!((m.rows[0].eta_text.as_str(), m.rows[0].size_text.as_str()), ("2 giây", "1,0 MB / 3,0 MB"));
        assert_eq!(m.rows[1].size_text, "—", "file Google đang chờ: chưa rõ dung lượng");
        assert_eq!((m.rows[2].retry, m.rows[2].remove_tooltip), (Some("Tiếp tục"), "Huỷ tác vụ"));
        assert_eq!((m.rows[3].retry, m.rows[3].remove_tooltip), (Some("Thử lại từ chỗ đã dừng"), "Xoá khỏi danh sách"));
        assert_eq!((m.rows[4].percent, m.rows[4].status_label.as_str()), (100.0, "Hoàn tất"));
        assert_eq!(m.active, 2);
        assert_eq!(m.status.unwrap().text, "Đang tải lên (33%) · còn 2 file");
        assert_eq!(m.summary, ("1/5 xong".to_string(), 1 << 20));
    }

    #[test]
    fn status_line_and_refresh_after_a_batch() {
        let mut r = RefreshTracker::default();
        let running = view(vec![item("a", "download", "working", 0, 10, 1)], false);
        assert_eq!(r.observe(&running), Refresh::default());
        assert_eq!(queue_model(&running).status.unwrap().text, "Đang truyền file (0%) · còn 1 file");
        let paused = view(vec![item("a", "download", "paused", 0, 10, 0)], true);
        assert_eq!(queue_model(&paused).status.unwrap().text, "Tác vụ đang tạm dừng");
        assert_eq!(queue_model(&paused).pause_label, "Tiếp tục");
        let done = view(vec![item("a", "download", "completed", 10, 10, 0)], false);
        assert_eq!(r.observe(&done), Refresh { drive: false, local: true });
        assert_eq!(r.observe(&done), Refresh::default());
        assert!(queue_model(&done).status.is_none());
    }
}
