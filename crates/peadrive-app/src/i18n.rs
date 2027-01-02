//! Đa ngôn ngữ EN / VI / ZH.
//!
//! Thêm chuỗi mới: thêm một biến thể vào `Key`, rồi thêm một dòng vào `t()`.
//! `match` bắt buộc đầy đủ nên compiler sẽ báo lỗi nếu quên mất một dòng.

use crate::data::{DestRoot, NetError, SmartDest};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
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
    SetQuotaSection,
    SetCopyFallback,
    SetCopyFallbackHint,
    SetKeepCopy,
    SetKeepCopyHint,
    SetVerifyMd5,
    SetVerifyMd5Hint,
    SetAutoResume,
    SetAutoResumeHint,
    ResumeTitle,
    ResumeDesc,
    ResumeDescLeft,
    ResumeDiscard,
    ResumeLater,
    ResumeAlways,
    ResumeNow,
    ToastFoldersMade,
    ToastAllOnDrive,
    ToastUploadSkipped,
    FallbackUploadTitle,
    FallbackUploadBtn,
    FallbackUploadDesc,
    PlaceDesktop,
    PlaceDocuments,
    PlaceDownloads,
    PlacePictures,
    PlaceMusic,
    PlaceVideos,
    PlaceHome,
    SignInDesc,
    SignInGoogle,
    SignInWaiting,
    PrivacyNote,
    PrivacyLink,
    ListLoading,
    ListFailed,
    ListRetry,
    ToastAppOnly,
    ErrUpdateCheck,
    ConfirmShareTitle,
    ConfirmShareDesc,
    CreateLink,
    /// `{}` = lý do.
    ErrBackend,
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
    TipSearch,
    // Khung làm việc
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
    NoResults,
    SelectedCount,
    ItemsCount,
    // Công cụ danh sách
    OwnedOnly,
    InvertSelection,
    ImportList,
    Restore,
    DeleteForever,
    // Hộp thoại
    Create,
    Save,
    Cancel,
    Close,
    Apply,
    CopyLink,
    PickTxt,
    DefaultFolderName,
    ShareHint,
    ConfirmTrashTitle,
    ConfirmTrashDesc,
    ConfirmDeleteTitle,
    ConfirmDeleteDesc,
    ImportTitle,
    ImportDesc,
    ImportPlaceholder,
    // Thông báo / lỗi
    #[allow(dead_code)] // dùng khi nối hàng đợi / Smart Upload
    ToastQueued,
    ToastFolderCreated,
    ToastRenamed,
    ToastTrashed,
    ToastRestored,
    ToastDeleted,
    ToastLinkCopied,
    ToastImportEmpty,
    ErrEmptyName,
    ErrNameExists,
    ErrInvalidName,
    // Tài khoản
    Accounts,
    AddAccount,
    RemoveAccount,
    ConfirmRemoveTitle,
    ConfirmRemoveDesc,
    RemoveConfirmBtn,
    ToastAccountAdded,
    ToastAccountRemoved,
    // Link Drive
    LinkMode,
    TipLinkMode,
    LinkPlaceholder,
    LinkOpen,
    LinkEmptyHint,
    ErrInvalidLink,
    // Khu vực Drive
    EmptyTrash,
    TrashNotice,
    ConfirmEmptyTitle,
    ToastTrashEmptied,
    StorageNotice,
    // Kéo-thả
    DropBlockedNoLink,
    DropBlockedFileLink,
    DropBlockedArea,
    DropBlockedSharedRoot,
    DropNeedFolder,
    UploadFolder,
    // Nhãn ngắn trên thanh công cụ (tên đầy đủ vẫn dùng ở menu, hộp thoại và tooltip).
    UploadFolderShort,
    ShareShort,
    TrashShort,
    OwnedShort,
    ImportShort,
    // Hàng đợi
    StatusCanceled,
    PauseAll,
    ResumeAll,
    ClearFinished,
    TaskPause,
    TaskResume,
    TaskRetry,
    // Smart Upload
    SmartUpload,
    TipSmartUpload,
    SmartDesc,
    SmartSource,
    SmartNoSource,
    SmartDestLabel,
    SmartNoMatch,
    SmartChoose,
    SmartFormats,
    SmartVideo,
    SmartPhoto,
    SmartOther,
    SmartCustomPlaceholder,
    SmartStart,
    SmartMenuTitle,
    SmartStop,
    SmartStopAll,
    SmartAddFolder,
    SmartEmpty,
    ErrNoSource,
    ErrNoFormat,
    ErrAlreadyWatching,
    // Cài đặt
    SettingsTitle,
    SetWorkers,
    SetWorkersHint,
    SetChunk,
    SetChunkHint,
    SetRing,
    SetRingHint,
    SetParallel,
    SetParallelHint,
    SetReset,
    SetNote,
    ToastSettingsSaved,
    // Thư mục tải về / dự phòng
    FallbackUse,
    ErrFolderMissing,
    WarnDirNotWritable,
    // Giới thiệu & cập nhật
    AboutTitle,
    AboutDesc,
    AboutBuilt,
    CheckUpdate,
    UpToDateMsg,
    UpdateNow,
    UpdateLater,
    UpdateRequiredTitle,
    // Phím tắt & menu chuột phải
    Open,
    SelectAll,
    ShortcutsTitle,
    TipShortcuts,
    TipBuyCoffee,
    CoffeeHint,
    BankLabel,
    AccountLabel,
    BeneficiaryLabel,
    CopyAccount,
    ToastAccountCopied,
    ScMove,
    ScBack,
    ScDismiss,
    ScSearch,
    ScLink,
    ScQueue,
    ScColumns,
    ScSwitchPane,
    ScContextMenu,
    RightClick,
    ScRange,
    ScHelp,
    // Trạng thái rỗng / đang tải
    EmptyTrashTitle,
    EmptyTrashHint,
    EmptyStarred,
    EmptyShared,
    EmptyStorage,
    EmptyFolderHint,
    NoResultsHint,
    ClearFilters,
    PasteLink,
    LinkOpening,
    ScanningFiles,
    // Lỗi, quyền và kết nối
    ErrOffline,
    ErrDotName,
    ErrPicker,
    ErrReadFile,
    ErrFileTooLarge,
    DropBlockedViewOnly,
    ToastViewOnlyItem,
    ReadOnly,
    ReadOnlyNotice,
    NetTimeout,
    NetUnreachable,
    OfflineBanner,
    WaitingNetwork,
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
        Key::Back => ["Back", "Quay lại", "返回"],
        Key::SearchPlaceholder => ["Search", "Tìm kiếm", "搜索"],
        Key::TipSearch => ["Search (Ctrl+F)", "Tìm kiếm (Ctrl+F)", "搜索 (Ctrl+F)"],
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
        Key::NoResults => [
            "No matching items",
            "Không có mục phù hợp",
            "没有匹配的项目",
        ],
        Key::SelectedCount => ["{} selected", "Đã chọn {}", "已选择 {} 项"],
        Key::ItemsCount => ["{} items", "{} mục", "{} 项"],

        // ── Công cụ danh sách ────────────────────────────────────────
        Key::OwnedOnly => ["Owned by me", "Chỉ mục tôi sở hữu", "仅我拥有的"],
        Key::InvertSelection => ["Invert selection", "Đảo vùng chọn", "反选"],
        Key::ImportList => [
            "Select from .txt list",
            "Chọn theo danh sách .txt",
            "按 .txt 列表选择",
        ],
        Key::Restore => ["Restore", "Khôi phục", "还原"],
        Key::DeleteForever => ["Delete permanently", "Xóa vĩnh viễn", "永久删除"],

        // ── Hộp thoại ────────────────────────────────────────────────
        Key::Create => ["Create", "Tạo", "创建"],
        Key::Save => ["Save", "Lưu", "保存"],
        Key::Cancel => ["Cancel", "Hủy", "取消"],
        Key::Close => ["Close", "Đóng", "关闭"],
        Key::Apply => ["Apply", "Áp dụng", "应用"],
        Key::CopyLink => ["Copy link", "Sao chép link", "复制链接"],
        Key::PickTxt => ["Choose .txt file…", "Chọn tệp .txt…", "选择 .txt 文件…"],
        Key::DefaultFolderName => [
            "Untitled folder",
            "Thư mục chưa đặt tên",
            "未命名文件夹",
        ],
        Key::SignInDesc => [
            "peaDrive opens your browser to sign in with Google. Come back here once you have granted access.",
            "peaDrive mở trình duyệt để bạn đăng nhập tài khoản Google. Cấp quyền xong thì quay lại đây.",
            "peaDrive 将打开浏览器让你登录 Google 账号，授权后请返回此处。",
        ],
        Key::SignInGoogle => [
            "Sign in with Google",
            "Đăng nhập bằng Google",
            "使用 Google 账号登录",
        ],
        Key::SignInWaiting => [
            "Waiting for you to sign in in the browser…",
            "Đang chờ bạn đăng nhập trong trình duyệt…",
            "正在等待你在浏览器中登录…",
        ],
        Key::PrivacyNote => [
            "peaDrive processes your Google Drive files on your computer and does not send Drive data to any peaDrive server. peaDrive's use and transfer to any other app of information received from Google APIs will adhere to Google API Services User Data Policy, including the Limited Use requirements.",
            "peaDrive xử lý file Google Drive ngay trên máy bạn và không gửi dữ liệu Drive tới máy chủ nào của peaDrive. Việc peaDrive sử dụng, và chuyển giao cho bất kỳ ứng dụng nào khác, thông tin nhận từ Google API sẽ tuân thủ Chính sách Dữ liệu Người dùng của Dịch vụ API Google (Google API Services User Data Policy), kể cả các yêu cầu Sử dụng Hạn chế (Limited Use).",
            "peaDrive 在您的电脑本地处理 Google 云端硬盘文件，不会将云端硬盘数据发送到任何 peaDrive 服务器。peaDrive 对从 Google API 收到的信息的使用，以及向其他应用的转移，将遵守 Google API 服务用户数据政策，包括有限使用要求。",
        ],
        Key::PrivacyLink => [
            "Privacy Policy",
            "Chính sách quyền riêng tư",
            "隐私政策",
        ],
        Key::ListLoading => [
            "Loading…",
            "Đang tải…",
            "正在加载…",
        ],
        Key::ListFailed => [
            "Couldn't load this list",
            "Không tải được danh sách",
            "无法加载列表",
        ],
        Key::ListRetry => [
            "Try again",
            "Thử lại",
            "重试",
        ],
        Key::ToastAppOnly => [
            "This build can only change files that peaDrive created.",
            "Bản này chỉ sửa được tệp do chính peaDrive tạo.",
            "此版本只能修改由 peaDrive 创建的文件。",
        ],
        Key::ErrUpdateCheck => [
            "Couldn't check for updates",
            "Không kiểm tra được bản cập nhật",
            "无法检查更新",
        ],
        Key::ConfirmShareTitle => [
            "Create share link?",
            "Tạo link chia sẻ?",
            "创建分享链接？",
        ],
        Key::ConfirmShareDesc => [
            "Anyone with the link can view {}.",
            "Bất kỳ ai có link đều xem được {}.",
            "任何拥有链接的人都可以查看{}。",
        ],
        Key::CreateLink => [
            "Create link",
            "Tạo link",
            "创建链接",
        ],
        Key::PlaceDesktop => ["Desktop", "Màn hình nền", "桌面"],
        Key::PlaceDocuments => ["Documents", "Tài liệu", "文档"],
        Key::PlaceDownloads => ["Downloads", "Tải về", "下载"],
        Key::PlacePictures => ["Pictures", "Ảnh", "图片"],
        Key::PlaceMusic => ["Music", "Nhạc", "音乐"],
        Key::PlaceVideos => ["Videos", "Video", "视频"],
        Key::PlaceHome => ["Home folder", "Thư mục cá nhân", "主目录"],
        Key::ToastFoldersMade => [
            "Created {} folders on Drive",
            "Đã tạo {} thư mục trên Drive",
            "已在云端硬盘中创建 {} 个文件夹",
        ],
        Key::ToastAllOnDrive => [
            "All {} files are already on Drive",
            "Tất cả {} tệp đã có sẵn trên Drive",
            "全部 {} 个文件已在云端硬盘中",
        ],
        Key::ToastUploadSkipped => [
            "{} already on Drive",
            "{} tệp đã có trên Drive",
            "{} 个文件已在云端硬盘中",
        ],
        Key::FallbackUploadTitle => [
            "This folder was not created by peaDrive",
            "Thư mục này không do peaDrive tạo",
            "此文件夹不是由 peaDrive 创建的",
        ],
        Key::FallbackUploadBtn => [
            "Upload to the replacement folder",
            "Tải lên thư mục thay thế",
            "上传到替代文件夹",
        ],
        Key::FallbackUploadDesc => [
            "peaDrive can only write to “My Drive” and to folders it created itself (drive.file permission), so it cannot upload straight into “{}”. Upload to “{}” instead? You can drag the items to the right place on Google Drive afterwards.",
            "peaDrive chỉ ghi được vào “Drive của tôi” và các thư mục do chính nó tạo (quyền drive.file), nên không tải lên thẳng vào “{}” được. Tải lên “{}” thay thế? Sau đó bạn có thể kéo các mục sang đúng chỗ trên Google Drive.",
            "peaDrive 只能写入“我的云端硬盘”以及它自己创建的文件夹（drive.file 权限），因此无法直接上传到“{}”。改为上传到“{}”吗？之后您可以在 Google 云端硬盘中把这些项目拖到正确的位置。",
        ],
        Key::SetQuotaSection => [
            "QUOTA & INTEGRITY",
            "QUOTA & TOÀN VẸN",
            "配额与完整性",
        ],
        Key::SetCopyFallback => [
            "Copy when over download quota",
            "Copy khi hết quota tải",
            "超出下载配额时复制",
        ],
        Key::SetCopyFallbackHint => [
            "When a file hits its download quota: copy it into your own Drive and download the copy (needs free space in your Drive)",
            "Khi file hết quota tải: copy vào Drive cá nhân rồi tải bản copy (cần dung lượng trống trong Drive của bạn)",
            "文件下载配额用尽时：复制到你自己的 Drive 再下载副本（需要 Drive 有可用空间）",
        ],
        Key::SetKeepCopy => [
            "Keep the copy",
            "Giữ bản copy",
            "保留副本",
        ],
        Key::SetKeepCopyHint => [
            "Keep the copy in Drive after downloading (default: delete)",
            "Giữ lại bản copy trong Drive sau khi tải xong (mặc định: xoá)",
            "下载完成后保留 Drive 中的副本（默认删除）",
        ],
        Key::SetVerifyMd5 => [
            "Verify MD5",
            "Kiểm tra MD5",
            "校验 MD5",
        ],
        Key::SetVerifyMd5Hint => [
            "Verify MD5 after download",
            "Kiểm tra MD5 sau khi tải",
            "下载后校验 MD5",
        ],
        Key::SetAutoResume => [
            "Resume unfinished tasks",
            "Tự chạy tiếp tác vụ dở",
            "自动继续未完成任务",
        ],
        Key::SetAutoResumeHint => [
            "Continue them at launch without asking",
            "Mở lại app là chạy tiếp, không hỏi",
            "启动时直接继续，不再询问",
        ],
        Key::ResumeTitle => [
            "Resume previous session?",
            "Tiếp tục phiên làm việc trước?",
            "继续上次的会话？",
        ],
        Key::ResumeDesc => [
            "peaDrive stopped with {} unfinished tasks last time. Transferred data is kept; resuming continues from where it stopped.",
            "Lần trước peaDrive dừng khi còn {} tác vụ chưa xong. Phần đã truyền vẫn được giữ, tiếp tục sẽ chạy từ chỗ đã dừng.",
            "上次 peaDrive 停止时还有 {} 个任务未完成。已传输的部分会保留，继续将从中断处接着传输。",
        ],
        Key::ResumeDescLeft => [
            "peaDrive stopped with {} unfinished tasks last time (about {} left). Transferred data is kept; resuming continues from where it stopped.",
            "Lần trước peaDrive dừng khi còn {} tác vụ chưa xong (còn khoảng {}). Phần đã truyền vẫn được giữ, tiếp tục sẽ chạy từ chỗ đã dừng.",
            "上次 peaDrive 停止时还有 {} 个任务未完成（剩余约 {}）。已传输的部分会保留，继续将从中断处接着传输。",
        ],
        Key::ResumeDiscard => [
            "Discard these tasks",
            "Bỏ các tác vụ này",
            "放弃这些任务",
        ],
        Key::ResumeLater => [
            "Later",
            "Để sau",
            "稍后",
        ],
        Key::ResumeAlways => [
            "Always resume",
            "Luôn tự tiếp tục",
            "始终自动继续",
        ],
        Key::ResumeNow => [
            "Resume",
            "Tiếp tục",
            "继续",
        ],
        Key::ErrBackend => [
            "Could not start the transfer engine: {}",
            "Không khởi động được lõi truyền tải: {}",
            "无法启动传输核心：{}",
        ],
        Key::ShareHint => [
            "Anyone with the link can view.",
            "Bất kỳ ai có link đều có thể xem.",
            "任何拥有链接的人都可以查看。",
        ],
        Key::ConfirmTrashTitle => [
            "Move {} to trash?",
            "Chuyển {} vào thùng rác?",
            "将 {} 移到回收站？",
        ],
        Key::ConfirmTrashDesc => [
            "You can restore them from the Trash later.",
            "Bạn có thể khôi phục lại từ Thùng rác.",
            "之后可以从回收站还原。",
        ],
        Key::ConfirmDeleteTitle => [
            "Permanently delete {}?",
            "Xóa vĩnh viễn {}?",
            "永久删除 {}？",
        ],
        Key::ConfirmDeleteDesc => [
            "This action cannot be undone.",
            "Hành động này không thể hoàn tác.",
            "此操作无法撤销。",
        ],
        Key::ImportTitle => [
            "Select by name list",
            "Chọn theo danh sách tên",
            "按名称列表选择",
        ],
        Key::ImportDesc => [
            "Separate names with new lines, commas or semicolons. Items with a matching name in the current folder will be selected.",
            "Mỗi tên một dòng, hoặc ngăn cách bằng dấu phẩy / chấm phẩy. Các mục trùng tên trong thư mục hiện tại sẽ được tick chọn.",
            "名称之间用换行、逗号或分号分隔，当前文件夹中同名的项目将被勾选。",
        ],
        Key::ImportPlaceholder => [
            "DJI_0193.MOV\nIMG_9081.CR3\n…",
            "DJI_0193.MOV\nIMG_9081.CR3\n…",
            "DJI_0193.MOV\nIMG_9081.CR3\n…",
        ],

        // ── Thông báo / lỗi ──────────────────────────────────────────
        Key::ToastQueued => [
            "Added {} to the transfer queue",
            "Đã thêm {} vào hàng đợi",
            "已将 {} 加入传输队列",
        ],
        Key::ToastFolderCreated => [
            "Folder “{}” created",
            "Đã tạo thư mục “{}”",
            "已创建文件夹“{}”",
        ],
        Key::ToastRenamed => ["Renamed to “{}”", "Đã đổi tên thành “{}”", "已重命名为“{}”"],
        Key::ToastTrashed => [
            "Moved {} to trash",
            "Đã chuyển {} vào thùng rác",
            "已将 {} 移到回收站",
        ],
        Key::ToastRestored => ["Restored {}", "Đã khôi phục {}", "已还原 {}"],
        Key::ToastDeleted => [
            "Permanently deleted {}",
            "Đã xóa vĩnh viễn {}",
            "已永久删除 {}",
        ],
        Key::ToastLinkCopied => [
            "Link copied to clipboard",
            "Đã sao chép link vào bộ nhớ tạm",
            "链接已复制到剪贴板",
        ],
        Key::ToastImportEmpty => ["The list is empty", "Danh sách đang trống", "列表为空"],
        Key::ErrEmptyName => [
            "Name cannot be empty",
            "Tên không được để trống",
            "名称不能为空",
        ],
        Key::ErrNameExists => [
            "An item with this name already exists here",
            "Tên này đã tồn tại trong thư mục",
            "此文件夹中已存在同名项目",
        ],
        Key::ErrInvalidName => [
            "Name cannot contain \\ / : * ? \" < > |",
            "Tên không được chứa \\ / : * ? \" < > |",
            "名称不能包含 \\ / : * ? \" < > |",
        ],
        // ── Tài khoản ────────────────────────────────────────────────
        Key::Accounts => ["Accounts", "Tài khoản", "账号"],
        Key::AddAccount => ["Add account", "Thêm tài khoản", "添加账号"],
        Key::RemoveAccount => ["Remove account", "Gỡ tài khoản", "移除账号"],
        Key::ConfirmRemoveTitle => ["Remove {}?", "Gỡ tài khoản {}?", "移除账号 {}？"],
        Key::ConfirmRemoveDesc => [
            "The saved sign-in, queued transfers and watched folders of this account will be removed. Your files on Drive are not affected.",
            "Thông tin đăng nhập, tác vụ trong hàng đợi và thư mục đang theo dõi của tài khoản này sẽ bị xóa. Tệp trên Drive không bị ảnh hưởng.",
            "将删除此账号的登录信息、队列任务和监视文件夹，云端文件不受影响。",
        ],
        Key::RemoveConfirmBtn => ["Remove", "Gỡ", "移除"],
        Key::ToastAccountAdded => ["Added {}", "Đã thêm tài khoản {}", "已添加账号 {}"],
        Key::ToastAccountRemoved => ["Removed {}", "Đã gỡ tài khoản {}", "已移除账号 {}"],

        // ── Link Drive ───────────────────────────────────────────────
        Key::LinkMode => ["Link Drive", "Link Drive", "分享链接"],
        Key::TipLinkMode => [
            "Work with the content of a shared Drive link",
            "Làm việc với nội dung của link chia sẻ Google Drive",
            "处理 Google Drive 分享链接中的内容",
        ],
        Key::LinkPlaceholder => [
            "Paste a Google Drive share link…",
            "Dán link chia sẻ Google Drive…",
            "粘贴 Google Drive 分享链接…",
        ],
        Key::LinkOpen => ["Open", "Mở", "打开"],
        Key::LinkEmptyHint => [
            "Paste a share link above to open its content.",
            "Dán link chia sẻ vào ô phía trên để mở nội dung.",
            "在上方粘贴分享链接即可打开其内容。",
        ],
        Key::ErrInvalidLink => [
            "This is not a valid Google Drive link",
            "Đây không phải link Google Drive hợp lệ",
            "这不是有效的 Google Drive 链接",
        ],

        // ── Khu vực Drive ────────────────────────────────────────────
        Key::EmptyTrash => ["Empty trash", "Dọn sạch thùng rác", "清空回收站"],
        Key::TrashNotice => [
            "Items in the trash are deleted forever after 30 days.",
            "Mục trong thùng rác sẽ bị xóa vĩnh viễn sau 30 ngày.",
            "回收站中的项目将在 30 天后永久删除。",
        ],
        Key::ConfirmEmptyTitle => ["Empty the trash?", "Dọn sạch thùng rác?", "清空回收站？"],
        Key::ToastTrashEmptied => ["Trash emptied", "Đã dọn sạch thùng rác", "已清空回收站"],
        Key::StorageNotice => [
            "Largest files first",
            "Các tệp lớn nhất hiển thị trước",
            "优先显示最大的文件",
        ],
        // ── Kéo-thả ──────────────────────────────────────────────────
        Key::DropBlockedNoLink => ["Open a link first", "Hãy mở một link trước", "请先打开一个链接"],
        Key::DropBlockedFileLink => [
            "This link points to a single file",
            "Link này chỉ trỏ tới một tệp, không thể tải lên",
            "该链接指向单个文件，无法上传",
        ],
        Key::DropBlockedArea => [
            "Open “My Drive” to upload",
            "Hãy mở “Drive của tôi” để tải lên",
            "请先打开“我的云端硬盘”再上传",
        ],
        Key::DropBlockedSharedRoot => [
            "Only folders you can edit accept new items",
            "Chỉ thêm được vào thư mục bạn có quyền sửa",
            "只能添加到你有编辑权限的文件夹",
        ],
        Key::DropNeedFolder => [
            "Open a folder first",
            "Hãy mở một thư mục trước",
            "请先打开一个文件夹",
        ],
        Key::UploadFolder => ["Upload folder", "Tải thư mục lên", "上传文件夹"],
        Key::UploadFolderShort => ["Upload folder", "Tải thư mục", "上传文件夹"],
        Key::ShareShort => ["Share", "Chia sẻ", "分享"],
        Key::TrashShort => ["Trash", "Bỏ thùng rác", "移到回收站"],
        Key::OwnedShort => ["Owned", "Mục sở hữu", "我拥有的"],
        Key::ImportShort => ["From .txt", "Chọn từ .txt", "从 .txt 选择"],

        // ── Hàng đợi ─────────────────────────────────────────────────
        Key::StatusCanceled => ["Canceled", "Đã hủy", "已取消"],
        Key::PauseAll => ["Pause all", "Tạm dừng tất cả", "全部暂停"],
        Key::ResumeAll => ["Resume all", "Tiếp tục tất cả", "全部继续"],
        Key::ClearFinished => [
            "Clear completed",
            "Dọn danh sách đã xong",
            "清除已完成",
        ],
        Key::TaskPause => ["Pause", "Tạm dừng", "暂停"],
        Key::TaskResume => ["Resume", "Tiếp tục", "继续"],
        Key::TaskRetry => ["Retry", "Thử lại", "重试"],

        // ── Smart Upload ─────────────────────────────────────────────
        Key::SmartUpload => ["Smart Upload", "Smart Upload", "智能上传"],
        Key::TipSmartUpload => [
            "Auto-upload new files from a watched folder",
            "Tự động tải lên tệp mới từ thư mục được theo dõi",
            "自动上传被监视文件夹中的新文件",
        ],
        Key::SmartDesc => [
            "peaDrive watches a folder on this computer and automatically uploads new files in the formats you choose.",
            "peaDrive theo dõi một thư mục trên máy và tự động tải lên các tệp mới đúng định dạng bạn chọn.",
            "peaDrive 会监视本机上的文件夹，并自动上传符合所选格式的新文件。",
        ],
        Key::SmartDestLabel => [
            "Destination folder (on Drive)",
            "Thư mục đích (trên Drive)",
            "目标文件夹（云端硬盘）",
        ],
        Key::SmartNoMatch => ["No matching folder", "Không có thư mục khớp", "没有匹配的文件夹"],
        Key::SmartSource => [
            "Source folder (on this computer)",
            "Thư mục nguồn (trên máy)",
            "源文件夹（本机）",
        ],
        Key::SmartNoSource => ["No folder selected", "Chưa chọn thư mục", "未选择文件夹"],
        Key::SmartChoose => ["Choose…", "Chọn…", "选择…"],
        Key::SmartFormats => ["File formats", "Định dạng tệp", "文件格式"],
        Key::SmartVideo => ["Video", "Video", "视频"],
        Key::SmartPhoto => ["Photo", "Ảnh", "照片"],
        Key::SmartOther => ["Other", "Khác", "其他"],
        Key::SmartCustomPlaceholder => [".braw, .r3d", ".braw, .r3d", ".braw, .r3d"],
        Key::SmartStart => ["Start watching", "Bắt đầu theo dõi", "开始监视"],
        Key::SmartMenuTitle => [
            "Smart Upload · watched folders",
            "Smart Upload · thư mục đang theo dõi",
            "智能上传 · 监视中的文件夹",
        ],
        Key::SmartStop => ["Stop", "Dừng", "停止"],
        Key::SmartStopAll => ["Stop all", "Dừng tất cả", "全部停止"],
        Key::SmartAddFolder => ["Add folder", "Thêm thư mục", "添加文件夹"],
        Key::SmartEmpty => [
            "No folders are being watched",
            "Chưa theo dõi thư mục nào",
            "尚未监视任何文件夹",
        ],
        Key::ErrNoSource => [
            "Choose a source folder first",
            "Hãy chọn thư mục nguồn trước",
            "请先选择源文件夹",
        ],
        Key::ErrNoFormat => [
            "Select at least one file format",
            "Chọn ít nhất một định dạng tệp",
            "请至少选择一种文件格式",
        ],
        Key::ErrAlreadyWatching => [
            "This folder is already being watched",
            "Thư mục này đã được theo dõi",
            "该文件夹已在监视中",
        ],

        // ── Cài đặt ──────────────────────────────────────────────────
        Key::SettingsTitle => ["Settings", "Cài đặt", "设置"],
        Key::SetWorkers => ["Workers per file", "Số worker mỗi tệp", "每个文件的线程数"],
        Key::SetWorkersHint => [
            "Parallel connections used to transfer one file",
            "Số kết nối chạy song song để truyền một tệp",
            "传输单个文件时并行的连接数",
        ],
        Key::SetChunk => ["Chunk size", "Kích thước chunk", "分块大小"],
        Key::SetChunkHint => [
            "Size of each piece sent or received at a time",
            "Dung lượng mỗi khúc gửi / nhận một lần",
            "每次发送或接收的数据块大小",
        ],
        Key::SetRing => ["Ring buffer", "Ring buffer", "环形缓冲区"],
        Key::SetRingHint => [
            "Memory buffer between disk and network, per file",
            "Bộ đệm bộ nhớ giữa ổ đĩa và mạng, cho mỗi tệp",
            "磁盘与网络之间的内存缓冲（每个文件）",
        ],
        Key::SetParallel => ["Parallel files", "Số tệp tải song song", "并行文件数"],
        Key::SetParallelHint => [
            "How many files transfer at the same time",
            "Số tệp được truyền cùng lúc",
            "同时传输的文件数",
        ],
        Key::SetReset => ["Restore defaults", "Khôi phục mặc định", "恢复默认"],
        Key::SetNote => [
            "Parallel files apply immediately; the other values apply to new transfers.",
            "Số tệp song song áp dụng ngay; các thông số còn lại áp dụng cho tác vụ mới.",
            "并行文件数立即生效；其余参数对新任务生效。",
        ],
        Key::ToastSettingsSaved => ["Settings saved", "Đã lưu cài đặt", "设置已保存"],

        // ── Thư mục tải về / dự phòng ────────────────────────────────
        Key::FallbackUse => [
            "Use peaDrive folder",
            "Dùng thư mục của peaDrive",
            "使用 peaDrive 文件夹",
        ],
        Key::ErrFolderMissing => ["Folder doesn't exist", "Thư mục không tồn tại", "文件夹不存在"],
        Key::WarnDirNotWritable => [
            "This folder isn't writable; downloads will ask to use peaDrive's folder instead",
            "Thư mục này không ghi được; khi tải về sẽ hỏi chuyển sang thư mục của peaDrive",
            "此文件夹不可写；下载时将询问是否改用 peaDrive 文件夹",
        ],

        // ── Giới thiệu & cập nhật ────────────────────────────────────
        Key::AboutTitle => ["About peaDrive", "Giới thiệu peaDrive", "关于 peaDrive"],
        Key::AboutDesc => [
            "Manage Google Drive and upload / download files quickly.",
            "Quản lý Google Drive và tải lên / tải xuống tệp nhanh chóng.",
            "管理 Google 云端硬盘，快速上传与下载文件。",
        ],
        Key::AboutBuilt => [
            "Built with Rust and GPUI Kit 0.13",
            "Viết bằng Rust và GPUI Kit 0.13",
            "基于 Rust 与 GPUI Kit 0.13 构建",
        ],
        Key::CheckUpdate => ["Check for updates", "Kiểm tra cập nhật", "检查更新"],
        Key::UpToDateMsg => [
            "You're on the latest version",
            "Bạn đang dùng bản mới nhất",
            "已是最新版本",
        ],
        Key::UpdateNow => ["Update now", "Cập nhật ngay", "立即更新"],
        Key::UpdateLater => ["Later", "Để sau", "稍后"],
        Key::UpdateRequiredTitle => [
            "Update required to continue",
            "Cần cập nhật để tiếp tục",
            "需要更新才能继续",
        ],

        // ── Phím tắt & menu chuột phải ───────────────────────────────
        Key::Open => ["Open", "Mở", "打开"],
        Key::SelectAll => ["Select all", "Chọn tất cả", "全选"],
        Key::ShortcutsTitle => ["Keyboard shortcuts", "Phím tắt", "键盘快捷键"],
        Key::TipShortcuts => [
            "Keyboard shortcuts (F1)",
            "Phím tắt (F1)",
            "键盘快捷键 (F1)",
        ],
        Key::TipBuyCoffee => ["Buy me a coffee", "Mời tác giả một ly cà phê", "请作者喝杯咖啡"],
        Key::CoffeeHint => [
            "Scan the code, or transfer using the details below.",
            "Quét mã hoặc chuyển khoản theo thông tin dưới đây.",
            "扫码，或按下方信息转账。",
        ],
        Key::BankLabel => ["Bank", "Ngân hàng", "银行"],
        Key::AccountLabel => ["Account number", "Số tài khoản", "账号"],
        Key::BeneficiaryLabel => ["Beneficiary", "Người thụ hưởng", "收款人"],
        Key::CopyAccount => ["Copy account number", "Sao chép số tài khoản", "复制账号"],
        Key::ToastAccountCopied => ["Account number copied", "Đã sao chép số tài khoản", "账号已复制"],
        Key::ScMove => [
            "Move the selection (with Shift: extend)",
            "Di chuyển vùng chọn (giữ Shift: mở rộng)",
            "移动选择（按住 Shift：扩展）",
        ],
        Key::ScBack => ["Go to parent folder", "Lên thư mục cha", "返回上级文件夹"],
        Key::ScDismiss => [
            "Clear selection, close menu",
            "Bỏ chọn, đóng menu",
            "取消选择、关闭菜单",
        ],
        Key::ScSearch => ["Search in folder", "Tìm trong thư mục", "在文件夹中搜索"],
        Key::ScLink => ["Paste a share link", "Dán link chia sẻ", "粘贴分享链接"],
        Key::ScQueue => [
            "Show / hide transfers",
            "Đóng / mở hàng đợi",
            "显示 / 隐藏传输队列",
        ],
        Key::ScColumns => ["One / two columns", "Một cột / hai cột", "单栏 / 双栏"],
        Key::ScSwitchPane => ["Switch pane", "Chuyển khung", "切换面板"],
        Key::ScContextMenu => ["Context menu", "Menu chuột phải", "右键菜单"],
        Key::RightClick => ["Right click", "Chuột phải", "右键单击"],
        Key::ScRange => [
            "Select a range / add one",
            "Chọn dải / chọn thêm",
            "范围选择 / 追加选择",
        ],
        Key::ScHelp => ["This list", "Bảng phím tắt", "快捷键列表"],

        // ── Trạng thái rỗng / đang tải ───────────────────────────────
        Key::EmptyTrashTitle => ["Trash is empty", "Thùng rác trống", "回收站为空"],
        Key::EmptyTrashHint => [
            "Items you move to the trash appear here.",
            "Mục bạn bỏ vào thùng rác sẽ hiện ở đây.",
            "移到回收站的项目会显示在这里。",
        ],
        Key::EmptyStarred => ["No starred items", "Chưa có mục gắn dấu sao", "暂无星标项目"],
        Key::EmptyShared => [
            "Nothing has been shared with you",
            "Chưa có gì được chia sẻ với bạn",
            "暂无与你共享的内容",
        ],
        Key::EmptyStorage => [
            "No files are using storage",
            "Chưa có tệp nào chiếm dung lượng",
            "没有占用存储空间的文件",
        ],
        Key::EmptyFolderHint => [
            "Drop files here, or use Upload.",
            "Kéo tệp vào đây, hoặc bấm Tải lên.",
            "将文件拖到此处，或点击“上传”。",
        ],
        Key::NoResultsHint => [
            "Try another search, or clear the filters.",
            "Thử từ khóa khác hoặc xóa bộ lọc.",
            "请尝试其他关键词或清除筛选。",
        ],
        Key::ClearFilters => ["Clear filters", "Xóa bộ lọc", "清除筛选"],
        Key::PasteLink => ["Paste from clipboard", "Dán từ bộ nhớ tạm", "从剪贴板粘贴"],
        Key::LinkOpening => ["Opening link…", "Đang mở link…", "正在打开链接…"],
        Key::ScanningFiles => ["Scanning files…", "Đang quét tệp…", "正在扫描文件…"],

        // ── Lỗi, quyền và kết nối ────────────────────────────────────
        Key::ErrOffline => ["No network connection", "Không có kết nối mạng", "没有网络连接"],
        Key::ErrDotName => [
            "A name can't be “.” or “..”, or end with a dot",
            "Tên không được là “.”, “..” hoặc kết thúc bằng dấu chấm",
            "名称不能为“.”或“..”，也不能以点结尾",
        ],
        Key::ErrPicker => [
            "Couldn't open the system file dialog",
            "Không mở được hộp thoại chọn của hệ thống",
            "无法打开系统选择对话框",
        ],
        Key::ErrReadFile => ["Couldn't read the file", "Không đọc được tệp", "无法读取该文件"],
        Key::ErrFileTooLarge => [
            "The list file is larger than 2 MB",
            "Tệp danh sách lớn hơn 2 MB",
            "列表文件超过 2 MB",
        ],
        Key::ToastViewOnlyItem => [
            "You only have view access to this item",
            "Bạn chỉ có quyền xem mục này",
            "你对该项目只有查看权限",
        ],
        Key::DropBlockedViewOnly => [
            "You can only view this folder",
            "Bạn chỉ có quyền xem thư mục này",
            "你对该文件夹只有查看权限",
        ],
        Key::ReadOnly => ["Read-only", "Chỉ đọc", "只读"],
        Key::ReadOnlyNotice => [
            "Read-only folder: you can't create or rename here.",
            "Thư mục chỉ đọc: không tạo hay đổi tên được ở đây.",
            "只读文件夹：无法在此新建或重命名。",
        ],
        Key::NetTimeout => ["Network timeout", "Mạng quá thời gian chờ", "网络超时"],
        Key::NetUnreachable => ["Network unreachable", "Không truy cập được mạng", "网络不可达"],
        Key::OfflineBanner => [
            "Connection lost. Transfers are waiting for the network.",
            "Mất kết nối. Các tác vụ đang chờ có mạng trở lại.",
            "连接已断开，传输任务正在等待网络恢复。",
        ],
        Key::WaitingNetwork => ["Waiting for network", "Chờ kết nối", "等待网络"],
    };
    row[lang.index()]
}

/// Lý do lỗi mạng bằng ngôn ngữ đang chọn.
pub fn net_error(lang: Lang, error: NetError) -> &'static str {
    match error {
        NetError::Timeout => t(lang, Key::NetTimeout),
        NetError::Unreachable => t(lang, Key::NetUnreachable),
    }
}

/// Thông báo khôi phục; `moved` mục phải đưa về gốc vì thư mục chứa vẫn còn trong thùng rác.
pub fn restored(lang: Lang, count: &str, moved: usize) -> String {
    let mut text = tf(lang, Key::ToastRestored, count);
    if moved > 0 {
        let moved = items(lang, moved);
        text.push_str(&match lang {
            Lang::En => format!(" · {moved} moved to the top level (folder still in trash)"),
            Lang::Vi => format!(" · {moved} được đưa về gốc (thư mục chứa còn trong thùng rác)"),
            Lang::Zh => format!(" · {moved}已移至根目录（原文件夹仍在回收站）"),
        });
    }
    text
}

/// "… và 12 mục nữa"
pub fn and_more(lang: Lang, n: usize) -> String {
    match lang {
        Lang::En => format!("… and {n} more"),
        Lang::Vi => format!("… và {n} mục nữa"),
        Lang::Zh => format!("… 另有 {n} 项"),
    }
}

/// Chuỗi có một chỗ trống `{}` (ví dụ "Đã chọn {}").
/// Điền lần lượt từng `{}` trong chuỗi của `key`.
fn fill(lang: Lang, key: Key, args: &[&str]) -> String {
    let mut parts = t(lang, key).splitn(args.len() + 1, "{}");
    let mut text = parts.next().unwrap_or_default().to_string();
    for arg in args {
        text.push_str(arg);
        text.push_str(parts.next().unwrap_or_default());
    }
    text
}

/// Thư mục bị từ chối và nơi sẽ tải vào.
pub fn upload_fallback_desc(lang: Lang, blocked: &str, destination: &str) -> String {
    fill(lang, Key::FallbackUploadDesc, &[blocked, destination])
}

/// Tác vụ dở của lần mở trước; `bytes_left == 0` thì không nêu dung lượng.
pub fn resume_message(lang: Lang, count: usize, bytes_left: u64) -> String {
    let count = count.to_string();
    if bytes_left == 0 {
        fill(lang, Key::ResumeDesc, &[&count])
    } else {
        let left = crate::format::format_size(bytes_left, lang);
        fill(lang, Key::ResumeDescLeft, &[&count, &left])
    }
}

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

/// "1 item" / "3 items" (EN có số ít), VI/ZH không phân biệt số ít - số nhiều.
pub fn items(lang: Lang, n: usize) -> String {
    if lang == Lang::En && n == 1 {
        "1 item".to_string()
    } else {
        tf(lang, Key::ItemsCount, &n.to_string())
    }
}

/// Kết quả "chọn theo danh sách": "Đã chọn 3/4 tên · không tìm thấy: a.mov".
pub fn import_result(lang: Lang, matched: usize, total: usize, missing: &[String]) -> String {
    let mut text = match lang {
        Lang::En => format!("Selected {matched} of {total} names"),
        Lang::Vi => format!("Đã chọn {matched}/{total} tên trong danh sách"),
        Lang::Zh => format!("已选择列表中的 {matched}/{total} 个名称"),
    };
    if !missing.is_empty() {
        let label = match lang {
            Lang::En => "not found",
            Lang::Vi => "không tìm thấy",
            Lang::Zh => "未找到",
        };
        let shown: Vec<&str> = missing.iter().take(3).map(|s| s.as_str()).collect();
        let more = if missing.len() > 3 { "…" } else { "" };
        text.push_str(&format!(" · {label}: {}{more}", shown.join(", ")));
    }
    text
}

/// "Đã dùng 14,4 GB / 15,0 GB"
pub fn storage_usage(lang: Lang, used: &str, total: &str) -> String {
    match lang {
        Lang::En => format!("{used} of {total} used"),
        Lang::Vi => format!("Đã dùng {used} / {total}"),
        Lang::Zh => format!("已用 {used} / 共 {total}"),
    }
}

/// Lớp phủ khi kéo vào khung Drive: "Thả để tải lên “Hanoi Shoot”".
pub fn drop_upload_to(lang: Lang, dest: &str) -> String {
    match lang {
        Lang::En => format!("Drop to upload to “{dest}”"),
        Lang::Vi => format!("Thả để tải lên “{dest}”"),
        Lang::Zh => format!("松开以上传到“{dest}”"),
    }
}

/// Lớp phủ khi kéo vào khung Máy tính: "Thả để tải về “2026-12 Hanoi”".
pub fn drop_download_to(lang: Lang, dest: &str) -> String {
    match lang {
        Lang::En => format!("Drop to download to “{dest}”"),
        Lang::Vi => format!("Thả để tải về “{dest}”"),
        Lang::Zh => format!("松开以下载到“{dest}”"),
    }
}

/// Thông báo sau khi thả: "Đã thêm 3 mục vào hàng đợi → “Hanoi Shoot”".
pub fn queued_to(lang: Lang, count: &str, dest: &str) -> String {
    match lang {
        Lang::En => format!("Added {count} to the queue → “{dest}”"),
        Lang::Vi => format!("Đã thêm {count} vào hàng đợi → “{dest}”"),
        Lang::Zh => format!("已将 {count} 加入队列 → “{dest}”"),
    }
}

/// "2 đang chạy · 1 đang chờ · 1 lỗi" (chỉ gồm các nhóm khác 0).
/// Khi mất mạng, nhóm đang chạy được gọi là "chờ kết nối" cho khớp với từng dòng.
pub fn queue_summary(
    lang: Lang,
    running: usize,
    queued: usize,
    paused: usize,
    failed: usize,
    offline: bool,
) -> String {
    let running_words = if offline {
        ["waiting for network", "chờ kết nối", "等待网络"]
    } else {
        ["running", "đang chạy", "进行中"]
    };
    let groups: [(usize, [&str; 3]); 4] = [
        (running, running_words),
        (queued, ["waiting", "đang chờ", "排队中"]),
        (paused, ["paused", "tạm dừng", "已暂停"]),
        (failed, ["failed", "lỗi", "失败"]),
    ];
    groups
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, words)| format!("{} {}", count, words[lang.index()]))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// "còn 2:14"
pub fn eta_left(lang: Lang, eta: &str) -> String {
    match lang {
        Lang::En => format!("{eta} left"),
        Lang::Vi => format!("còn {eta}"),
        Lang::Zh => format!("剩余 {eta}"),
    }
}

/// "Drive của tôi › Footage 2026 › Hanoi Shoot" theo ngôn ngữ đang chọn.
pub fn smart_dest_label(lang: Lang, dest: &SmartDest) -> String {
    let root = match dest.root {
        DestRoot::MyDrive => Some(t(lang, Key::NavMyDrive)),
        DestRoot::Shared => Some(t(lang, Key::NavShared)),
        DestRoot::Link => None,
    };
    root.into_iter()
        .chain(dest.names.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" › ")
}

/// Chữ trên chỉ báo ở header: "2 thư mục".
pub fn smart_chip(lang: Lang, count: usize) -> String {
    match lang {
        Lang::En => {
            if count == 1 {
                "1 folder".to_string()
            } else {
                format!("{count} folders")
            }
        }
        Lang::Vi => format!("{count} thư mục"),
        Lang::Zh => format!("{count} 个文件夹"),
    }
}

/// Trạng thái một thư mục đang theo dõi, ví dụ "Đã phát hiện 3 tệp · mới nhất CLIP0003.MP4 (5 giây trước)".
pub fn smart_status(lang: Lang, detected: u32, last: Option<&str>, secs: u32) -> String {
    let when = if secs < 60 {
        match lang {
            Lang::En => format!("{secs}s ago"),
            Lang::Vi => format!("{secs} giây trước"),
            Lang::Zh => format!("{secs} 秒前"),
        }
    } else {
        let m = secs / 60;
        match lang {
            Lang::En => format!("{m} min ago"),
            Lang::Vi => format!("{m} phút trước"),
            Lang::Zh => format!("{m} 分钟前"),
        }
    };
    match (detected, last) {
        (0, _) | (_, None) => match lang {
            Lang::En => "Watching · no new files yet".to_string(),
            Lang::Vi => "Đang theo dõi · chưa có tệp mới".to_string(),
            Lang::Zh => "监视中 · 暂无新文件".to_string(),
        },
        (n, Some(name)) => match lang {
            Lang::En => {
                let noun = if n == 1 { "file" } else { "files" };
                format!("{n} {noun} detected · latest {name} ({when})")
            }
            Lang::Vi => format!("Đã phát hiện {n} tệp · mới nhất {name} ({when})"),
            Lang::Zh => format!("已发现 {n} 个文件 · 最新 {name}（{when}）"),
        },
    }
}

/// Tệp mới còn đang ghi dở / mới sửa: lõi đợi "yên" 2 phút rồi mới tải.
pub fn smart_waiting(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!("{n} waiting (2 min without changes)"),
        Lang::Vi => format!("{n} tệp đang chờ (cần yên 2 phút)"),
        Lang::Zh => format!("{n} 个文件等待中（需 2 分钟无改动）"),
    }
}

pub fn smart_started(lang: Lang, path: &str) -> String {
    match lang {
        Lang::En => format!("Watching “{path}”"),
        Lang::Vi => format!("Đang theo dõi “{path}”"),
        Lang::Zh => format!("正在监视“{path}”"),
    }
}

pub fn smart_stopped(lang: Lang, path: &str) -> String {
    match lang {
        Lang::En => format!("Stopped watching “{path}”"),
        Lang::Vi => format!("Đã dừng theo dõi “{path}”"),
        Lang::Zh => format!("已停止监视“{path}”"),
    }
}

/// Hộp thoại thư mục dự phòng: tiêu đề.
pub fn fallback_title(lang: Lang, dest: &str) -> String {
    match lang {
        Lang::En => format!("Can't write to “{dest}”"),
        Lang::Vi => format!("Không ghi được vào “{dest}”"),
        Lang::Zh => format!("无法写入“{dest}”"),
    }
}

/// Hộp thoại thư mục dự phòng: nội dung.
pub fn fallback_desc(lang: Lang, fallback: &str) -> String {
    match lang {
        Lang::En => format!(
            "You don't have permission to write to this folder. Save the files in peaDrive's own folder (“{fallback}”) instead?"
        ),
        Lang::Vi => format!(
            "Bạn không có quyền ghi vào thư mục này. Lưu các tệp vào thư mục riêng của peaDrive (“{fallback}”) thay thế?"
        ),
        Lang::Zh => format!(
            "您没有写入此文件夹的权限。改为保存到 peaDrive 专用文件夹（“{fallback}”）？"
        ),
    }
}

pub fn download_dir_changed(lang: Lang, path: &str) -> String {
    match lang {
        Lang::En => format!("Download folder: {path}"),
        Lang::Vi => format!("Thư mục tải về: {path}"),
        Lang::Zh => format!("下载文件夹：{path}"),
    }
}

/// "Phiên bản 0.0.1"
pub fn about_version(lang: Lang, version: &str) -> String {
    match lang {
        Lang::En => format!("Version {version}"),
        Lang::Vi => format!("Phiên bản {version}"),
        Lang::Zh => format!("版本 {version}"),
    }
}

/// "Đã có phiên bản 0.1.0"
pub fn update_available(lang: Lang, version: &str) -> String {
    match lang {
        Lang::En => format!("Version {version} is available"),
        Lang::Vi => format!("Đã có phiên bản {version}"),
        Lang::Zh => format!("发现新版本 {version}"),
    }
}


pub fn update_required_desc(lang: Lang, current: &str, new: &str) -> String {
    match lang {
        Lang::En => format!(
            "This version ({current}) is no longer supported. Update to {new} to keep using peaDrive."
        ),
        Lang::Vi => format!(
            "Phiên bản này ({current}) không còn được hỗ trợ. Hãy cập nhật lên {new} để tiếp tục dùng peaDrive."
        ),
        Lang::Zh => format!("此版本（{current}）已不再受支持，请更新到 {new} 以继续使用 peaDrive。"),
    }
}

