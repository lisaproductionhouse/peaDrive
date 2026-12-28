//! Đa ngôn ngữ VI / EN / ZH như bản cũ: khoá dịch là chính câu tiếng Việt; câu có số liệu khớp theo mẫu `{}`.
//! Giao diện dựng câu tiếng Việt rồi bọc `tr(lang, …)` ở bước vẽ.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::i18n_table::TABLE;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Vi,
    En,
    Zh,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Self::Vi, Self::En, Self::Zh];

    pub fn native_name(self) -> &'static str {
        match self {
            Self::Vi => "Tiếng Việt",
            Self::En => "English",
            Self::Zh => "中文",
        }
    }
}

struct Index {
    exact: HashMap<&'static str, &'static [&'static str; 3]>,
    /// (các đoạn chữ cố định quanh `{}`, dòng dịch) — mẫu nhiều chữ cố định thử trước.
    patterns: Vec<(Vec<&'static str>, &'static [&'static str; 3])>,
}

static INDEX: LazyLock<Index> = LazyLock::new(|| {
    let exact = TABLE.iter().map(|r| (r[0], r)).collect();
    let mut patterns: Vec<_> = TABLE.iter().filter(|r| r[0].contains("{}")).map(|r| (r[0].split("{}").collect::<Vec<_>>(), r)).collect();
    patterns.sort_by_key(|(parts, _)| std::cmp::Reverse(parts.iter().map(|p| p.chars().count()).sum::<usize>()));
    Index { exact, patterns }
});

/// Dịch một câu tiếng Việt; không có trong bảng thì giữ nguyên.
pub fn tr(lang: Lang, s: &str) -> Cow<'_, str> {
    if lang == Lang::Vi {
        return Cow::Borrowed(s);
    }
    translate(lang as usize, s).map_or(Cow::Borrowed(s), Cow::Owned)
}

fn translate(col: usize, s: &str) -> Option<String> {
    // Giữ nguyên khoảng trắng hai đầu và đuôi " ↑" / " ↓" / " ·".
    let body = s.trim_start();
    let lead = &s[..s.len() - body.len()];
    let mut core = body.trim_end();
    if let Some(c) = [" ↑", " ↓", " ·"].iter().find_map(|a| core.strip_suffix(a)) {
        core = c;
    }
    let tail = &body[core.len()..];
    if core.is_empty() {
        return None;
    }
    if let Some(row) = INDEX.exact.get(core) {
        return Some(format!("{lead}{}{tail}", row[col]));
    }
    INDEX.patterns.iter().find_map(|(parts, row)| {
        let captured = match_template(core, parts)?;
        let mut out = lead.to_string();
        for (i, literal) in row[col].split("{}").enumerate() {
            if let Some(c) = i.checked_sub(1).and_then(|i| captured.get(i)) {
                out.push_str(&translate(col, c).unwrap_or_else(|| c.to_string()));
            }
            out.push_str(literal);
        }
        out.push_str(tail);
        Some(out)
    })
}

/// Khớp "a{}b{}" với cả chuỗi; mỗi `{}` lấy ít nhất một ký tự và ngắn nhất có thể.
fn match_template<'a>(s: &'a str, parts: &[&str]) -> Option<Vec<&'a str>> {
    captures(s.strip_prefix(parts.first()?)?, &parts[1..])
}

fn captures<'a>(s: &'a str, literals: &[&str]) -> Option<Vec<&'a str>> {
    let Some((literal, more)) = literals.split_first() else {
        return s.is_empty().then(Vec::new);
    };
    if more.is_empty() {
        let captured = s.strip_suffix(literal)?;
        return (!captured.is_empty()).then(|| vec![captured]);
    }
    s.char_indices().skip(1).find_map(|(i, _)| {
        let mut rest = captures(s[i..].strip_prefix(literal)?, more)?;
        rest.insert(0, &s[..i]);
        Some(rest)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_patterns_and_decorations() {
        assert_eq!(tr(Lang::En, "Drive của tôi"), "My Drive");
        assert_eq!(tr(Lang::Zh, "  Drive của tôi ↑"), "  我的云端硬盘 ↑");
        assert_eq!(tr(Lang::En, "3 mục đã chọn: 1,2 MB"), "3 selected: 1,2 MB");
        assert_eq!(tr(Lang::Vi, "Drive của tôi"), "Drive của tôi");
        assert_eq!(tr(Lang::En, "câu lạ"), "câu lạ");
    }

    #[test]
    fn every_row_has_the_same_placeholders_and_no_duplicate_key() {
        let mut keys = std::collections::HashSet::new();
        for row in TABLE {
            let n = row[0].matches("{}").count();
            assert!(row.iter().all(|c| c.matches("{}").count() == n && !c.is_empty()), "{row:?}");
            assert!(keys.insert(row[0]), "trùng khoá: {}", row[0]);
        }
    }

    /// Mọi câu do viewmodel sinh ra đều phải dịch được sang EN và ZH.
    #[test]
    fn every_ui_string_is_translated() {
        let missing: Vec<String> = samples()
            .into_iter()
            .filter(|s| !s.is_empty() && s != "A → Z" && s != "Z → A")
            .filter(|s| translate(1, s).is_none() || translate(2, s).is_none())
            .collect();
        assert!(missing.is_empty(), "thiếu bản dịch ({}):\n{}", missing.len(), missing.join("\n"));
    }

    fn samples() -> Vec<String> {
        use crate::dialogs::*;
        use crate::sort::SortKey;
        use peadrive_core::service::Location;

        let mut s: Vec<String> = Vec::new();
        let mut add = |x: &str| s.push(x.to_string());
        for k in SortKey::ALL {
            add(k.label());
            add(k.direction_label(true));
            add(k.direction_label(false));
        }
        for x in ["Sắp xếp theo", "Chiều sắp xếp", "Thư mục", "Trên cùng", "Xếp lẫn với file", "Hiển thị", "Chỉ mục tôi sở hữu"] {
            add(x);
        }
        for l in crate::drive_pane::SIDEBAR.into_iter().chain([Location::Link]) {
            add(crate::drive_pane::location_label(l));
        }
        for x in ["restored", "held", "waiting", "working", "paused", "completed", "skipped", "failed", "cancelled"] {
            add(crate::transfers::status_label(x));
        }
        let dialogs = [
            not_connected_upload(), not_connected_link(), not_connected_smart_upload(), link_mode_upload(), no_drive_folder(),
            no_local_folder(), upload_fallback("A", "B"), delete(2, true), delete(2, false), share_link("a"), rename("a"),
            new_folder(), sign_out("a@b"), cancel_all(), stop_smart_upload(),
        ];
        for d in dialogs {
            add(&d.title);
            add(&d.message);
            add(d.ok);
            add(d.cancel.unwrap_or(""));
        }
        add(RESUME_TITLE);
        RESUME_BUTTONS.iter().for_each(|b| add(b));
        add(&resume_message(2, 0));
        add(&resume_message(2, 5 << 20));
        use crate::about::*;
        for x in [WELCOME_TITLE, WELCOME_LINES[0], WELCOME_LINES[1], WELCOME_BUTTON, WELCOME_HINT, PRIVACY_NOTE, PRIVACY_LINK, CHECK_UPDATE, CHECKING_UPDATE] {
            add(x);
        }
        use crate::donate::*;
        for x in [TITLE, MESSAGE, SCAN_HINT, COPY_TOOLTIP, COPIED, BUTTONS[0]] {
            add(x);
        }
        use crate::settings_form as st;
        for x in [st::TITLE, st::SUBTITLE, st::SECTION_PERFORMANCE, st::SECTION_QUOTA, st::RAM_HINT, st::SAVED] {
            add(x);
        }
        st::NumberField::ALL.iter().for_each(|f| add(f.label()));
        st::Toggle::ALL.iter().for_each(|f| add(f.label()));
        use crate::smart as sm;
        for x in [sm::SUBTITLE, sm::HINT_CUSTOM, sm::HINT_SETTLE, sm::START, sm::RUNNING_TITLE, sm::RUNNING_SUBTITLE, sm::NOTHING_WATCHED, sm::STOPPED, "Ảnh", "Đã gửi Smart Upload cho 2 thư mục", "Đã tải lên 1 · Đã có trên Drive 2 · Chờ ổn định 3"] {
            add(x);
        }
        for x in [
            "Máy tính", "Không có mục nào", "Không tìm thấy mục phù hợp", "Đang tải…", "Chưa tải được thư mục", "Thử lại",
            "Không có mục nào do bạn sở hữu trong thư mục này", "Thả file vào đây để tải lên", "Đang lọc: chỉ mục tôi sở hữu",
            "12 mục", "3 mục đã chọn: 1,2 MB", "3,0 GB trống", "Chủ sở hữu: An", "Không phải của bạn", "Chọn tất cả", "Đảo chiều vùng chọn",
            "Mở thư mục", "Tải lên Google Drive", "Tải 3 mục lên Google Drive", "Hiện trong File Explorer", "Mở trên Google Drive",
            "Sao chép link chia sẻ", "Tải 3 mục về máy", "Tải thư mục về máy", "Tải xuống", "Đổi tên…", "Chuyển vào thùng rác",
            "Xoá vĩnh viễn…", crate::actions::NOT_OWNED_HINT, "Tải 2 mục về C:\\x", "Mở một thư mục trên máy để làm nơi lưu",
            "Tải 2 mục lên thư mục Drive đang mở", "Chọn file hoặc thư mục bên máy để tải lên",
            "Chọn một thư mục bên khung Máy của tôi để dùng Smart Upload", crate::actions::PREPARING_UPLOAD, crate::actions::BAD_LINK,
            "Đã thêm 2 mục vào hàng đợi tải xuống", "Tất cả 2 file đã có sẵn trên Drive", "Đã tạo 2 thư mục trên Drive",
            "Đã thêm 2 file vào hàng đợi tải lên", "Đã thêm 2 file vào hàng đợi tải lên · 1 file đã có trên Drive",
            "Đã xoá vĩnh viễn 2 mục", "Đã chuyển 2 mục vào thùng rác", "Hãy thả vào khung Google Drive để tải lên",
            "Đang chuẩn bị lượt tải lên trước đó, hãy thả lại sau giây lát", "Link này nằm trong Drive của tôi — đã mở đúng vị trí",
            "Đã sao chép link chia sẻ: a.txt", "Đã tạo thư mục Ảnh",
            "Khung này chưa có mục nào để đối chiếu", "File danh sách trống", "Không đọc được file danh sách",
            "Không có mục nào khớp với danh sách", "Đã chọn 3 mục khớp với danh sách", "Đã chọn 3 mục · còn 1 tên chưa tìm thấy",
            crate::transfers::EMPTY_QUEUE, "Tải lên", "Tiếp tục", "Tạm dừng tất cả", "Tác vụ đang tạm dừng",
            "Đang tải lên (5%) · còn 2 file", "Đang truyền file (5%) · còn 2 file", "3/5 xong", "Thử lại từ chỗ đã dừng",
            "Huỷ tác vụ", "Xoá khỏi danh sách", "45 giây", "3 phút 20 giây", "2 giờ 5 phút",
            "Đã mở trang đăng nhập Google trong trình duyệt", "Đã kết nối Google Drive", "Đã chuyển sang a@b",
            "Phiên đăng nhập của a@b đã hết hạn — hãy đăng nhập lại tài khoản này", "Kết nối Google Drive", "Đăng nhập Google Drive",
            "Quản lý kết nối", "An · Quản lý kết nối", "81.0% dung lượng Drive đã dùng", "Dung lượng Drive đã dùng", "5 B đã dùng",
            "Sẵn sàng", "Chưa sẵn sàng: Chưa đăng nhập Google Drive", "Chưa sẵn sàng: Không kết nối được tới Google Drive",
            "Chưa sẵn sàng: Không liên lạc được với ứng dụng", "Chưa kết nối Google Drive", "Không thể tải lên ở chế độ Link",
            "Chưa chọn thư mục Drive", "Đã có peaDrive 0.0.2", "Bạn đang dùng v0.0.1", "Bạn đang dùng bản mới nhất",
            "Không kiểm tra được bản cập nhật", "Đang tải bản mới trong trình duyệt",
        ] {
            add(x);
        }
        s
    }
}
