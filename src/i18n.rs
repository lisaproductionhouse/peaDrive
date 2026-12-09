//! Đa ngôn ngữ EN / VI / ZH.
//!
//! Thêm chuỗi mới: thêm một biến thể vào `Key`, rồi thêm một dòng vào `t()`.
//! `match` bắt buộc đầy đủ nên compiler sẽ báo lỗi nếu quên mất một dòng.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    En,
    #[default]
    Vi,
    Zh,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Vi => "VI",
            Lang::Zh => "ZH",
        }
    }

    /// EN -> VI -> ZH -> EN ...
    pub fn next(self) -> Lang {
        match self {
            Lang::En => Lang::Vi,
            Lang::Vi => Lang::Zh,
            Lang::Zh => Lang::En,
        }
    }

    fn index(self) -> usize {
        match self {
            Lang::En => 0,
            Lang::Vi => 1,
            Lang::Zh => 2,
        }
    }

    pub fn decimal_separator(self) -> char {
        match self {
            Lang::Vi => ',',
            _ => '.',
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    // Khu vực Drive
    NavMyDrive,
    NavShared,
    NavStarred,
    NavTrash,
    NavStorage,
    // Header
    TipAccount,
    TipLayoutDual,
    TipLayoutSingle,
    TipLanguage,
    TipThemeToDark,
    TipThemeToLight,
    TipSettings,
    // Khung làm việc
    PaneDrive,
    PaneComputer,
    Back,
    SearchPlaceholder,
    ColName,
    ColModified,
    ColSize,
    NewFolder,
    Upload,
    Download,
    Rename,
    Share,
    MoveToTrash,
    UploadToDrive,
    Drives,
    DownloadFolder,
    ChangeFolder,
    OpenFolder,
    // Hàng đợi
    Transfers,
    NoTransfers,
    StatusQueued,
    StatusRunning,
    StatusPaused,
    StatusDone,
    StatusFailed,
    // Thanh trạng thái
    Ready,
    ConnectionLost,
    Idle,
    ActiveCount,
    // Khác
    OwnedBy,
    ViewOnly,
    EmptyFolder,
    SelectedCount,
    ItemsCount,
}

/// Thứ tự cột: [EN, VI, ZH].
pub fn t(lang: Lang, key: Key) -> &'static str {
    let row: [&'static str; 3] = match key {
        // ── Khu vực Drive ────────────────────────────────────────────
        Key::NavMyDrive => ["My Drive", "Drive của tôi", "我的云端硬盘"],
        Key::NavShared => ["Shared with me", "Được chia sẻ với tôi", "与我共享"],
        Key::NavStarred => ["Starred", "Có gắn dấu sao", "已加星标"],
        Key::NavTrash => ["Trash", "Thùng rác", "回收站"],
        Key::NavStorage => ["Storage", "Bộ nhớ", "存储空间"],

        // ── Header ───────────────────────────────────────────────────
        Key::TipAccount => ["Switch account", "Đổi tài khoản", "切换账号"],
        Key::TipLayoutDual => [
            "Show two columns (Drive + Computer)",
            "Hiện 2 cột (Drive + Máy tính)",
            "显示双栏（云端 + 本机）",
        ],
        Key::TipLayoutSingle => ["Back to one column", "Quay về 1 cột", "切换回单栏"],
        Key::TipLanguage => ["Change language", "Đổi ngôn ngữ", "切换语言"],
        Key::TipThemeToDark => [
            "Switch to dark mode",
            "Chuyển sang giao diện tối",
            "切换到深色模式",
        ],
        Key::TipThemeToLight => [
            "Switch to light mode",
            "Chuyển sang giao diện sáng",
            "切换到浅色模式",
        ],
        Key::TipSettings => ["Settings (Ctrl+,)", "Cài đặt (Ctrl+,)", "设置 (Ctrl+,)"],

        // ── Khung làm việc ───────────────────────────────────────────
        Key::PaneDrive => ["Google Drive", "Google Drive", "Google 云端硬盘"],
        Key::PaneComputer => ["This computer", "Máy tính", "此电脑"],
        Key::Back => ["Back", "Quay lại", "返回"],
        Key::SearchPlaceholder => [
            "Search in this folder…",
            "Tìm trong thư mục này…",
            "在此文件夹中搜索…",
        ],
        Key::ColName => ["Name", "Tên", "名称"],
        Key::ColModified => ["Modified", "Ngày sửa", "修改日期"],
        Key::ColSize => ["Size", "Dung lượng", "大小"],
        Key::NewFolder => ["New folder", "Thư mục mới", "新建文件夹"],
        Key::Upload => ["Upload", "Tải lên", "上传"],
        Key::Download => ["Download", "Tải xuống", "下载"],
        Key::Rename => ["Rename", "Đổi tên", "重命名"],
        Key::Share => ["Share link", "Chia sẻ link", "分享链接"],
        Key::MoveToTrash => ["Move to trash", "Chuyển vào thùng rác", "移到回收站"],
        Key::UploadToDrive => ["Upload to Drive", "Tải lên Drive", "上传到云端"],
        Key::Drives => ["Drives", "Ổ đĩa", "磁盘"],
        Key::DownloadFolder => [
            "Default download folder",
            "Thư mục tải về mặc định",
            "默认下载文件夹",
        ],
        Key::ChangeFolder => ["Change folder", "Đổi thư mục", "更改文件夹"],
        Key::OpenFolder => ["Open folder", "Mở thư mục", "打开文件夹"],

        // ── Hàng đợi ─────────────────────────────────────────────────
        Key::Transfers => ["Transfers", "Hàng đợi", "传输队列"],
        Key::NoTransfers => ["No transfers yet", "Chưa có tác vụ nào", "暂无传输任务"],
        Key::StatusQueued => ["Queued", "Đang chờ", "排队中"],
        Key::StatusRunning => ["Transferring", "Đang truyền", "传输中"],
        Key::StatusPaused => ["Paused", "Tạm dừng", "已暂停"],
        Key::StatusDone => ["Completed", "Hoàn tất", "已完成"],
        Key::StatusFailed => ["Failed", "Thất bại", "失败"],

        // ── Thanh trạng thái ─────────────────────────────────────────
        Key::Ready => ["Ready", "Sẵn sàng", "就绪"],
        Key::ConnectionLost => ["Connection lost", "Mất kết nối", "连接已断开"],
        Key::Idle => [
            "No active transfers",
            "Không có tác vụ đang chạy",
            "无进行中的传输",
        ],
        Key::ActiveCount => ["{} active", "{} đang chạy", "{} 个进行中"],

        // ── Khác ─────────────────────────────────────────────────────
        Key::OwnedBy => ["Owned by {}", "Thuộc sở hữu của {}", "所有者：{}"],
        Key::ViewOnly => ["View only", "Chỉ có quyền xem", "仅查看"],
        Key::EmptyFolder => ["This folder is empty", "Thư mục trống", "此文件夹为空"],
        Key::SelectedCount => ["{} selected", "Đã chọn {}", "已选择 {} 项"],
        Key::ItemsCount => ["{} items", "{} mục", "{} 项"],
    };
    row[lang.index()]
}

/// Chuỗi có một chỗ trống `{}` (ví dụ "Đã chọn {}").
pub fn tf(lang: Lang, key: Key, arg: &str) -> String {
    t(lang, key).replace("{}", arg)
}

/// "112,0 GB trống / 476,0 GB"
pub fn free_of(lang: Lang, free: &str, total: &str) -> String {
    match lang {
        Lang::En => format!("{free} free of {total}"),
        Lang::Vi => format!("{free} trống / {total}"),
        Lang::Zh => format!("可用 {free} / 共 {total}"),
    }
}
