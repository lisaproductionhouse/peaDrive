# peaDrive — UI shell (GPUI Kit 0.13, dữ liệu giả lập)

Giao diện desktop cho trình quản lý / tải lên-xuống Google Drive. Hiện chỉ có UI + mock data.

```bash
cargo check      # kiểm tra biên dịch
cargo run        # chạy thử giao diện
```

Yêu cầu: Rust stable mới (edition 2024). Lần build đầu tải và biên dịch GPUI nên khá lâu.

## Cấu trúc

```
src/
├── main.rs          khởi tạo Application, assets, theme, mở cửa sổ
├── app.rs           PeaDriveApp: toàn bộ state UI + ghép các vùng màn hình
├── state.rs         enum trạng thái: LayoutMode, DriveArea, Connection
├── i18n.rs          EN / VI / ZH  (thêm chuỗi: Key + một dòng trong t())
├── format.rs        định dạng dung lượng / tốc độ / %
├── data/
│   ├── models.rs    struct dữ liệu (DriveItem, TransferTask, Account, ...)
│   └── mock.rs      MockData — chỗ duy nhất cần thay khi nối Drive thật
└── ui/
    ├── palette.rs   màu lấy từ theme (đổi Dark/Light là tự theo)
    ├── icons.rs     icon dùng trong app (một chỗ để đổi; cần AllAssets cho icon Lucide)
    ├── widgets.rs   check_box, progress_bar, file_badge, breadcrumb, action_button, ...
    ├── header.rs    thanh trên: thương hiệu, tài khoản, bố cục, ngôn ngữ, theme, hàng đợi, cài đặt
    ├── nav.rs       cột trái: 5 khu vực Drive
    ├── drive_pane.rs   pane Google Drive
    ├── local_pane.rs   pane Máy tính (chế độ 2 cột) + danh sách ổ đĩa
    ├── download_bar.rs thanh thư mục tải về (chế độ 1 cột)
    ├── queue_panel.rs  panel hàng đợi (đóng/mở)
    └── status_bar.rs   thanh trạng thái đáy
```

## Nhật ký thay đổi

**v2 (chỉnh theo ảnh chụp build thật)**
- Chế độ 2 cột: nút thao tác chỉ còn icon + tooltip, mỗi pane tự cắt phần tràn (không còn đè sang pane bên cạnh).
- Mỗi pane tách 2 dòng: Back + breadcrumb + số mục / thao tác + ô tìm kiếm (breadcrumb có cả bề ngang).
- Đăng ký `AllAssets` để dùng icon Lucide đúng nghĩa (thùng rác, đổi tên, tải lên/xuống, chia sẻ link, ổ đĩa...).
- Status bar: cụm tốc độ cố định bề rộng, mũi tên nằm sát số.
- Cửa sổ tối thiểu 1100×640 để chế độ 2 cột luôn đủ chỗ.

## Lộ trình

| Phần | Nội dung | Trạng thái |
|---|---|---|
| 1 | Cấu trúc dự án + khung giao diện chính + mock data | xong |
| 2 | Duyệt & thao tác file: breadcrumb/Back thật, chọn nhiều (Shift/Ctrl), đảo chọn, nhập `.txt` để tick hàng loạt, sắp xếp, lọc "Chỉ mục tôi sở hữu", tạo thư mục / đổi tên / chia sẻ link / thùng rác | |
| 3 | Đa tài khoản (popup chuyển / thêm / gỡ), các khu vực Drive đầy đủ, Link Mode (dán URL, khóa thao tác sửa/tải lên) | |
| 4 | Kéo-thả: file từ OS thả vào Drive (hiệu ứng khi kéo ngang), kéo nội bộ giữa 2 pane | |
| 5 | Hàng đợi đầy đủ: điều khiển chung, nút từng dòng, số cố định chiều rộng, mô phỏng tiến trình | |
| 6 | Smart Upload: modal cấu hình, chọn định dạng, chỉ báo + popup thư mục đang theo dõi | |
| 7 | Hộp thoại hệ thống: Cài đặt (`Ctrl+,`), xác nhận thư mục dự phòng, Giới thiệu `v0.0.1`, banner cập nhật, màn hình khóa bắt buộc cập nhật | |
| 8 | Hoàn thiện: phím tắt, trạng thái rỗng/lỗi/đang tải, virtual list cho danh sách lớn, rà soát i18n, dọn code | |

## Còn là "mock" trong Phần 1 (sẽ thay ở các phần sau)

- Bấm chip tài khoản: xoay vòng tài khoản (Phần 3 thay bằng popup).
- Bấm chấm kết nối: đổi giữa sẵn sàng / mất kết nối để xem giao diện (chỉ để thử).
- Các nút thao tác (tải xuống, đổi tên, ...) mới chỉ có trạng thái bật/tắt theo vùng chọn và quyền xem.
