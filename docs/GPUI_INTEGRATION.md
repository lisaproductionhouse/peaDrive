# Ghép giao diện GPUI với lõi peaDrive

Giao diện chỉ **vẽ và chuyển sự kiện**. Nghiệp vụ nằm trong `peadrive-core` (`service`), quy tắc hiển thị / thao tác nằm trong
`peadrive-viewmodel`. Cả hai đã có test và không phụ thuộc GPUI. Mã mẫu dưới đây đối chiếu chữ ký của GPUI 0.3.0 nhưng chưa được
biên dịch cùng một app GPUI.

## 1. Thêm crate giao diện vào workspace

Đặt crate GPUI vào `crates/` (vd. `crates/peadrive-app`), thêm vào `members` ở `Cargo.toml` gốc:

```toml
[dependencies]
peadrive-core = { path = "../peadrive-core" }
peadrive-viewmodel = { path = "../peadrive-viewmodel" }
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

[features]
full-drive = ["peadrive-core/full-drive", "peadrive-viewmodel/full-drive"]
```

## 2. Khởi động và thoát

```rust
tracing_subscriber::fmt()
    .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn,peadrive_core=info".into()))
    .init();
let backend = std::sync::Arc::new(peadrive_core::backend::Backend::start(env!("CARGO_PKG_VERSION"))?);

// trong Application::run:
let on_quit = backend.clone();
cx.on_app_quit(move |_| {
    on_quit.shutdown(); // chạy đồng bộ ở đây: GPUI chỉ chờ future trả về 200 ms, lõi cần tới ~5 giây
    async {}
})
.detach();
```

Cửa sổ như bản cũ: 1180×760, tối thiểu 900×560 (`window_min_size`), căn giữa, tiêu đề `peadrive_core::paths::APP_NAME`.
Trên macOS nhớ gắn ⌘Q vào `cx.quit()`.

## 3. Gọi lõi

```rust
// Hàm async: chạy trên runtime Tokio của lõi, chờ được trong cx.spawn.
let (ticket, request) = self.drive.begin_load(false);
let ListRequest::Folder { location, folder_id, resource_key } = request else { /* Items: finish_load ngay */ return };
let task = self.backend.call(move |s| async move { s.list_drive(location, &folder_id, resource_key.as_deref()).await });
cx.spawn(async move |view, cx| {
    let result = task.await;
    view.update(cx, |view, cx| {
        view.drive.finish_load(ticket, result.map_err(|e| e.to_string()));
        cx.notify();
    })
    .ok();
})
.detach();

// Hàm đồng bộ: gọi thẳng.
self.backend.service().pause_all()?;

// Đăng nhập: trả về ngay; await để biết kết quả (None = đã bấm đăng nhập lại lần nữa).
let login = self.backend.service().login()?;
```

Lỗi là `ServiceError`: `Outdated` → lớp chặn cập nhật; `SignedOut` → nạp lại `status()`; còn lại → toast `e.to_string()`.

Nhịp hỏi định kỳ (dùng `cx.background_executor().timer(..)`):

| Việc | Chu kỳ |
|---|---|
| `s.queue()` → `transfers::queue_model`, `RefreshTracker::observe`, `UpdateBar::set_busy` | 0,5 giây |
| `s.status()` (cả sau khi đổi / gỡ tài khoản) | 15 giây |
| `s.check_update(false)` → `UpdateBar::on_check` | lúc mở app rồi mỗi 24 giờ |
| `s.smart_list()` | 2 giây, chỉ khi hộp thoại Smart Upload đang mở |

## 4. Checklist màn hình bản GPUI cần có

| Vùng | Nội dung | Module |
|---|---|---|
| Thanh bên | 5 vị trí (không hiện Bộ nhớ dùng chung), nút Hàng đợi, thanh dung lượng Drive | `drive_pane::SIDEBAR`, `account::side_quota` |
| Thanh bên (chân) | Nút tài khoản (chuyển / thêm / đăng xuất), phiên bản → Giới thiệu, **Gửi 1 ly cà phê** | `account`, `about`, `donate` |
| Thanh công cụ | Tải lên, Tải xuống, Thư mục mới, Smart Upload, Cài đặt, sáng/tối, ngôn ngữ VI/EN/中文 | `actions::toolbar`, `prefs`, `i18n` |
| Khung máy | Breadcrumb + Back, "Ổ đĩa" (`::drives`), Làm mới, tìm, sắp xếp, nhập danh sách `.txt`, chọn tất cả / đảo | `local_pane`, `sort`, `import_list`, `selection` |
| Khung Drive | Như khung máy, thêm chuyển **Drive của tôi / Link Drive**, ô dán link, lọc "Chỉ mục tôi sở hữu", chấm chủ sở hữu | `drive_pane`, `entry::owner_tip` |
| Trạng thái khung | Trống, đang tải, lỗi + Thử lại, chưa đăng nhập (**bắt buộc** có ghi chú quyền riêng tư + link) | `EmptyState`, `about` |
| Hàng đợi | Bảng (dòng có Thử lại / ✕), Tạm dừng tất cả, Huỷ tất cả, Xoá đã xong, "Tự tiếp tục khi mở app", ⚡ Smart Upload, ẩn / kéo cao thấp | `transfers`, `prefs::clamp_queue_height` |
| Thanh trạng thái | Chữ trạng thái + tốc độ (khung cố định), "Drive: x / y", chấm sẵn sàng luôn ở ngoài cùng phải | `transfers::StatusLine`, `format::speed_parts`, `account` |
| Menu | Chuột phải hai khung, menu sắp xếp | `actions::local_menu` / `drive_menu`, `sort` |
| Hộp thoại | Xác nhận / nhập liệu; khôi phục phiên (4 nút); chọn định dạng Smart Upload; quản lý Smart Upload; Cài đặt; Giới thiệu; Cà phê | `dialogs`, `smart`, `settings_form`, `about`, `donate` |
| Lớp phủ | **Chặn cập nhật bắt buộc** (không đóng được, nút mở `status().update_url`) | `ServiceError::Outdated` |
| Thông báo | Toast thường / lỗi; thanh "Đã có bản mới" (Xem có gì mới, Bỏ qua, Để sau, Tải về) | `update_bar` |

Chữ tiếng Việt trả về từ viewmodel; bọc `i18n::tr(prefs.language, …)` ở bước vẽ. Test `every_ui_string_is_translated` báo câu thiếu bản dịch.

## 5. Phím tắt (Ctrl; trên macOS dùng ⌘)

Làm mới `F5` / `Ctrl+R` · tải lên `Ctrl+U` · tải về `Ctrl+Shift+D` · Máy tính `Ctrl+O` · ô link `Ctrl+L` · đăng nhập `Ctrl+N` ·
tìm `Ctrl+F` · Cài đặt `Ctrl+,`. Trong danh sách: `Ctrl+A` chọn hết, `Esc` bỏ chọn, `Enter` mở, `Backspace` lên / lùi, `↑↓`
(giữ `Shift` để mở rộng), `Delete` vào thùng rác và `Shift+Delete` xoá vĩnh viễn (`actions::plan_delete`). `Ctrl+V` một link Drive khi
không ở ô nhập → mở ô link.

## 6. Kéo-thả

- **Từ Explorer / Finder:** `on_drop::<ExternalPaths>` ở khung Drive → `actions::external_drop` → `actions::plan_upload` → `upload`.
- **Giữa hai khung:** `on_drag` / `on_drop`. Kéo dòng chưa chọn thì `selection.press` trước; không kéo ổ đĩa / lối tắt. Máy → Drive là
  tải lên, Drive → máy là tải xuống.
- **Lớp phủ trên khung Drive:** "Kéo tới khung này để tải lên" / "Thả để tải lên" / lý do chặn (`upload_block_reason`), "{n} mục" và
  `destination_name()`.

## 7. Lưu ý khi thiết kế

- **Không dùng lại `qrtpbank.svg` của bản cũ**: mã đó chuyển tiền tới VPBank 45541193. Dùng `donate::qr_matrix()` hoặc `donate::qr_svg()`.
- File Google Docs / Sheets / Slides / Drawings tải được (`DriveEntry::downloadable`); Forms, Sites… hiện mờ (`entry::is_dimmed`).
- Tuỳ chọn cũ (sáng/tối, ngôn ngữ, sắp xếp, chiều cao hàng đợi, bản đã bỏ qua) nằm trong WebView nên không chuyển được: dùng mặc định.
- Tài khoản, cài đặt và hàng đợi dở được giữ (cùng thư mục dữ liệu, cùng keychain).
