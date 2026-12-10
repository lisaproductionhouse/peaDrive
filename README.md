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
├── app/
│   ├── mod.rs       PeaDriveApp: state UI, dữ liệu hiển thị (rows), render gốc
│   ├── nav.rs       vào / ra thư mục, breadcrumb, đổi khu vực, đổi ổ đĩa
│   ├── select.rs    chọn dòng (nhấp, Ctrl/Cmd, Shift, đảo), sắp xếp, lọc
│   └── actions.rs   thao tác file trên mock: tạo, đổi tên, trùng tên, thùng rác, tải, chọn theo .txt
├── rows.rs          Row (view-model dùng chung 2 khung) + sắp xếp tự nhiên + khớp tên
├── state.rs         enum trạng thái: LayoutMode, DriveArea, PaneKind, SortSpec, ListState
├── i18n.rs          EN / VI / ZH  (thêm chuỗi: Key + một dòng trong t())
├── format.rs        định dạng dung lượng / tốc độ / %
├── data/
│   ├── models.rs    struct dữ liệu (DriveItem, TransferTask, Account, ...)
│   └── mock.rs      MockData: cây thư mục Drive + máy tính, các thao tác ghi mock
└── ui/
    ├── palette.rs   màu lấy từ theme (đổi Dark/Light là tự theo)
    ├── icons.rs     icon dùng trong app (một chỗ để đổi; cần AllAssets cho icon Lucide)
    ├── widgets.rs   check_box, progress_bar, file_badge, breadcrumb, action_button, ...
    ├── header.rs    thanh trên: thương hiệu, tài khoản, bố cục, ngôn ngữ, theme, hàng đợi, cài đặt
    ├── nav.rs       cột trái: 5 khu vực Drive
    ├── file_list.rs    danh sách dùng chung 2 khung: tiêu đề sắp xếp, dòng, thanh công cụ
    ├── drive_pane.rs   khung Google Drive (đường dẫn, thao tác)
    ├── local_pane.rs   khung Máy tính (chế độ 2 cột) + danh sách ổ đĩa
    ├── dialogs.rs      hộp thoại: nhập tên, xác nhận, chia sẻ link, chọn theo danh sách
    ├── download_bar.rs thanh thư mục tải về (chế độ 1 cột)
    ├── queue_panel.rs  panel hàng đợi (đóng/mở)
    └── status_bar.rs   thanh trạng thái đáy
```

## Nhật ký thay đổi

**Phần 2 - duyệt & thao tác file**
- Cây thư mục thật trên mock cho cả Drive và Máy tính: nhấp đúp để vào, nút Back, breadcrumb bấm được
  (đường dẫn dài tự rút gọn), ở gốc ổ đĩa Back về danh sách ổ đĩa.
- Chọn dòng: nhấp, Ctrl/Cmd (thêm/bớt), Shift (chọn dải), ô tick, ô tick tổng 3 trạng thái, đảo vùng chọn.
- Sắp xếp bằng cách bấm tiêu đề cột (tên "tự nhiên", thư mục luôn đứng trước), lọc "Chỉ mục tôi sở hữu".
- Hộp thoại (Dialog / AlertDialog / Notification của GPUI Kit): tạo thư mục, đổi tên (Enter = OK, trùng tên
  trên máy tính thì báo lỗi), chia sẻ link (sao chép vào clipboard), chuyển vào thùng rác, khôi phục,
  xóa vĩnh viễn, chọn theo danh sách tên (`.txt`).
- Tải xuống (Drive) và Tải lên Drive (Máy tính) đưa tác vụ vào hàng đợi.
- Thao tác chỉ tác động lên các dòng đang hiển thị VÀ đang chọn: mục bị bộ lọc ẩn không bao giờ bị xóa nhầm.

**v2 (chỉnh theo ảnh chụp build thật)**
- Chế độ 2 cột: nút thao tác chỉ còn icon + tooltip, mỗi pane tự cắt phần tràn (không còn đè sang pane bên cạnh).
- Mỗi pane tách 2 dòng: Back + breadcrumb + số mục / thao tác + ô tìm kiếm (breadcrumb có cả bề ngang).
- Đăng ký `AllAssets` để dùng icon Lucide đúng nghĩa (thùng rác, đổi tên, tải lên/xuống, chia sẻ link, ổ đĩa...).
- Status bar: cụm tốc độ cố định bề rộng, mũi tên nằm sát số.
- Cửa sổ tối thiểu 1100×640 để chế độ 2 cột luôn đủ chỗ.

## Lộ trình

| Phần | Nội dung | Trạng thái |
|---|---|---|
| 1 | Cấu trúc dự án + khung giao diện chính + mock data | xong (đã build) |
| 2 | Duyệt & thao tác file: breadcrumb/Back thật, chọn nhiều (Shift/Ctrl), đảo chọn, nhập `.txt` để tick hàng loạt, sắp xếp, lọc "Chỉ mục tôi sở hữu", tạo thư mục / đổi tên / chia sẻ link / thùng rác | xong |
| 3 | Đa tài khoản (popup chuyển / thêm / gỡ), các khu vực Drive đầy đủ, Link Mode (dán URL, khóa thao tác sửa/tải lên) | |
| 4 | Kéo-thả: file từ OS thả vào Drive (hiệu ứng khi kéo ngang), kéo nội bộ giữa 2 pane | |
| 5 | Hàng đợi đầy đủ: điều khiển chung, nút từng dòng, số cố định chiều rộng, mô phỏng tiến trình | |
| 6 | Smart Upload: modal cấu hình, chọn định dạng, chỉ báo + popup thư mục đang theo dõi | |
| 7 | Hộp thoại hệ thống: Cài đặt (`Ctrl+,`), xác nhận thư mục dự phòng, Giới thiệu `v0.0.1`, banner cập nhật, màn hình khóa bắt buộc cập nhật | |
| 8 | Hoàn thiện: phím tắt, trạng thái rỗng/lỗi/đang tải, virtual list cho danh sách lớn, rà soát i18n, dọn code | |

## Còn là "mock" (sẽ thay ở các phần sau)

- Bấm chip tài khoản: xoay vòng tài khoản (Phần 3 thay bằng popup).
- Bấm chấm kết nối: đổi giữa sẵn sàng / mất kết nối để xem giao diện (chỉ để thử).
- Nút Tải lên của khung Drive chưa có hành động (Phần 4: hộp thoại chọn tệp + kéo-thả dùng chung luồng tải lên).
- "Chọn tệp .txt…" giả lập việc chọn tệp bằng vài tên đang hiển thị + một tên không tồn tại; bản thật mở hộp thoại hệ điều hành.
- Tải xuống / Tải lên chỉ thêm tác vụ vào hàng đợi (Phần 5 làm hàng đợi chạy thật).
