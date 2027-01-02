# peaDrive — UI shell (GPUI Kit 0.13, dữ liệu giả lập)

> **Trạng thái ghép với lõi (`peadrive-core`)**
> - Đã nối: đăng nhập / nhiều tài khoản, dung lượng, duyệt Drive và máy tính (kèm lối tắt thư mục), Link Drive, tạo thư mục, đổi tên, chia sẻ, thùng rác, tải xuống, tải lên (kể cả kéo-thả) và hàng đợi, kiểm tra cập nhật, trạng thái mạng, lưu theme / ngôn ngữ / bố cục / thư mục tải về, Cài đặt (ring buffer là tổng mỗi tệp), hộp khôi phục phiên, Smart Upload.
> - Còn lại: dịch thông báo lỗi từ lõi, dọn mã cũ.
> - Phần mô tả dữ liệu giả bên dưới là của bản giao diện ban đầu, sẽ cập nhật khi nối xong.

Giao diện desktop cho trình quản lý / tải lên-xuống Google Drive. Hiện chỉ có UI + mock data.

```bash
cargo run                       # chạy thử giao diện
cargo test                      # bài kiểm tra
cargo clippy --all-targets      # soát lỗi
```

Yêu cầu: **Rust 1.100 trở lên** (edition 2024). `gpui-pre` dùng vài API chỉ ổn định từ bản này, cũ hơn sẽ báo lỗi
biên dịch (cập nhật bằng `rustup update stable`). Trên Linux cần thêm gói phát triển của `libxkbcommon` và
`libxkbcommon-x11`. Lần build đầu tải và biên dịch GPUI nên khá lâu.

## Cấu trúc

```
assets/
└── coffee_qr.svg    mã QR chuyển khoản hiện khi bấm ly cà phê (nhúng thẳng vào app)
src/
├── main.rs          khởi tạo Application, assets, theme, mở cửa sổ
├── assets.rs        nguồn icon: bộ mặc định + đúng các icon Lucide app dùng
├── app/
│   ├── mod.rs       PeaDriveApp: state UI, dữ liệu hiển thị (rows, có lưu lại), render gốc
│   ├── commands.rs  nối phím tắt / menu chuột phải với thao tác
│   ├── nav.rs       vào / ra thư mục, breadcrumb, đổi khu vực, đổi ổ đĩa
│   ├── select.rs    chọn dòng (nhấp, Ctrl/Cmd, Shift, đảo), sắp xếp, lọc
│   ├── actions.rs   thao tác file trên mock: tạo, đổi tên, trùng tên, thùng rác, tải, chọn theo .txt
│   ├── accounts.rs  đa tài khoản: chuyển, thêm (kiểm tra email), gỡ
│   ├── link.rs      Link Drive: dán link, mở (đang tải / lỗi), chuyển qua lại với "Drive của tôi"
│   ├── queue.rs     hàng đợi: điều khiển chung, từng tác vụ, vòng mô phỏng tiến trình
│   ├── smart.rs     Smart Upload: bật / dừng theo dõi thư mục
│   ├── settings.rs  Cài đặt hiệu năng, thư mục tải về (Đổi / Mở), kiểm tra quyền ghi
│   ├── update.rs    cập nhật phiên bản: banner, màn hình khóa khi bắt buộc cập nhật
│   └── dnd.rs       kéo-thả: thả tệp từ hệ điều hành, kéo giữa 2 khung, nút Tải lên (hộp thoại hệ thống)
├── rows.rs          Row (view-model dùng chung 2 khung) + sắp xếp tự nhiên + khớp tên
├── state.rs         enum trạng thái: LayoutMode, DriveArea, PaneKind, SortSpec, ListState
├── i18n.rs          EN / VI / ZH  (thêm chuỗi: Key + một dòng trong t())
├── keys.rs          bảng phím tắt + danh sách hiện trong hộp thoại F1
├── format.rs        định dạng dung lượng / tốc độ / %
├── data/
│   ├── models.rs    struct dữ liệu (DriveItem, TransferTask, Account, ...)
│   └── mock.rs      MockData: cây thư mục Drive + máy tính, nội dung link, các thao tác ghi mock
└── ui/
    ├── palette.rs   màu lấy từ theme (đổi Dark/Light là tự theo)
    ├── icons.rs     icon dùng trong app (một chỗ để đổi; thêm icon Lucide: một dòng trong `lucide_icons!`)
    ├── widgets.rs   check_box, progress_bar, file_badge, breadcrumb, action_button, empty_view, ...
    ├── header.rs    thanh trên: avatar + tài khoản, chuyển nguồn, chỉ báo Smart Upload, ngôn ngữ, theme, nút 1 / 2 cột
    ├── source_bar.rs   cụm "Drive của tôi | Link Drive" + ô dán link trên thanh trên
    ├── nav.rs       cột icon bên trái: 5 khu vực Drive; đáy cột là Hàng đợi, Cài đặt
    ├── file_list.rs    danh sách ảo dùng chung 2 khung: thanh công cụ, tiêu đề sắp xếp, dòng, menu chuột phải, trạng thái rỗng
    ├── drive_pane.rs   khung Google Drive (đường dẫn, dải thông báo, thao tác; Smart Upload ở chế độ 1 cột)
    ├── local_pane.rs   khung Máy tính (chế độ 2 cột): thao tác, Smart Upload, danh sách ổ đĩa
    ├── dialogs.rs      hộp thoại: nhập tên, xác nhận, chia sẻ link, chọn theo danh sách, phím tắt
    ├── account_menu.rs menu tài khoản (lớp phủ mở từ chip ở header)
    ├── smart_form.rs   Smart Upload: modal cấu hình (form là view riêng) + chip định dạng
    ├── smart_menu.rs   Smart Upload: menu các thư mục đang theo dõi (trạng thái + Dừng)
    ├── settings_form.rs Modal Cài đặt (4 thông số, bộ tăng / giảm)
    ├── about.rs        hộp thoại Giới thiệu (+ nút giả lập trạng thái cập nhật)
    ├── update_ui.rs    banner "có bản mới" + màn hình phủ khóa khi bắt buộc cập nhật
    ├── drag.rs         gói dữ liệu kéo (kiêm hình xem trước theo con trỏ) + lớp phủ phản hồi khi kéo ngang qua
    ├── download_bar.rs thanh thư mục tải về (chế độ 1 cột)
    ├── queue_panel.rs  panel hàng đợi (đóng/mở)
    ├── coffee.rs       hộp thoại mã QR + thông tin chuyển khoản
    └── status_bar.rs   thanh trạng thái đáy: dung lượng Drive, tốc độ, số tác vụ đang chạy, phím tắt, mời cà phê
```

## Phím tắt

Trong app: `F1` hoặc nút bàn phím ở thanh trạng thái.

| Thao tác | Windows / Linux | macOS |
|---|---|---|
| Di chuyển vùng chọn (giữ `Shift`: mở rộng) | `↑` `↓` `PageUp` `PageDown` `Home` `End` | như bên |
| Mở thư mục | `Enter` | `Enter` |
| Lên thư mục cha | `Backspace`, `Alt+←` | `⌘↑`, `⌫` |
| Chọn tất cả / bỏ chọn | `Ctrl+A` / `Esc` | `⌘A` / `Esc` |
| Thư mục mới | `Ctrl+Shift+N` | `⌘⇧N` |
| Đổi tên | `F2` | `F2` |
| Chuyển vào thùng rác | `Delete` | `⌘⌫`, `⌦` |
| Tìm trong thư mục | `Ctrl+F` | `⌘F` |
| Dán link chia sẻ | `Ctrl+L` | `⌘L` |
| Đóng / mở hàng đợi | `Ctrl+J` | `⌘J` |
| Một cột / hai cột | `Ctrl+\` | `⌘\` |
| Chuyển khung | `F6` | `F6` |
| Cài đặt | `Ctrl+,` | `⌘,` |

## Nhật ký thay đổi

**Kích thước cửa sổ**
- Cửa sổ mở mặc định ở 1200×720 (trước là 1280×800); tối thiểu vẫn là 1100×640.

**Avatar, dung lượng ở thanh trạng thái, tìm kiếm thu gọn, Smart Upload ở 1 cột**
- Đầu trái thanh trên có avatar tròn của tài khoản đang đăng nhập, thẳng trục với cột icon; bấm avatar hoặc email để
  mở menu tài khoản. Dữ liệu giả chưa có ảnh nên avatar là chữ cái đầu trên nền màu (`account_avatar`).
- Dung lượng Drive chuyển từ đáy cột trái xuống đầu thanh trạng thái, gọn một dòng "14,4 / 15,0 GB" + vạch mảnh
  (vàng khi trên 75%, đỏ khi trên 90%).
- Ô tìm kiếm mặc định thu gọn thành icon kính lúp ở mọi khung. Bấm icon (hoặc Ctrl+F) để mở ô và gõ ngay. Ô trống tự
  thu lại khi bấm ra chỗ khác trong cửa sổ, còn chuyển sang ứng dụng khác thì vẫn giữ. Esc xóa từ khóa và thu ô.
- Chế độ 1 cột có nút Smart Upload ngay sau "Tải thư mục".
- Modal Smart Upload có ô chọn **thư mục đích** (gõ để lọc), chọn sẵn thư mục đang mở và đổi được sang thư mục khác
  có quyền sửa. Nơi đến trong menu theo dõi đổi theo ngôn ngữ đang chọn.

**Smart Upload vào cột Máy tính, bỏ hàng nhãn cột**
- Nút Smart Upload chuyển từ thanh trên vào thanh công cụ cột Máy tính, thứ tự: Thư mục mới, Tải lên, Smart Upload,
  Đổi tên.
- Chỉ báo "N thư mục" vẫn ở thanh trên (chỉ hiện khi đang theo dõi), để chế độ 1 cột còn xem, dừng và thêm được.
- Bỏ hàng nhãn "Google Drive" / "Máy tính" ở đầu 2 cột. Cột đang nhận phím tắt có vạch tím mảnh ở mép trên
  (`active_edge` trong `src/ui/widgets.rs`).

**Cột icon bên trái, thanh công cụ một hàng**
- Thanh trên: tài khoản ở đầu trái, ngay sau là "Drive của tôi | Link Drive"; nút đổi 1 cột / 2 cột ở góc phải.
  Email tài khoản hiện đầy đủ ở mọi bề rộng cửa sổ.
- Cột trái thành cột icon (rê chuột xem tên): 5 khu vực Drive; đáy cột là Hàng đợi (kèm số tác vụ chưa kết thúc) và
  Cài đặt.
- Thanh công cụ của mỗi khung gộp còn một hàng: nút thao tác, ô tìm kiếm, rồi "Mục sở hữu" và "Chọn từ .txt" (khung
  Drive). Thanh này dùng nhãn ngắn; menu chuột phải, hộp thoại và tooltip giữ tên đầy đủ.
- Nút thu về icon khi chật: 2 cột thì mọi nút. 1 cột thì "Mục sở hữu" và "Chọn từ .txt" thu về icon khi cửa sổ hẹp
  hơn 1260 px hoặc đang mở ô tìm kiếm; Smart Upload chỉ thu khi đang mở ô tìm kiếm ở cửa sổ hẹp hơn 1180 px (hai
  hằng số ở đầu `src/ui/drive_pane.rs`).
- Ở chế độ 2 cột, dải thông báo (Thùng rác, Bộ nhớ, thư mục máy tính chỉ đọc) nằm ở đáy khung nên hai danh sách
  thẳng hàng. Chế độ 1 cột, dải Thùng rác / Bộ nhớ vẫn ở phía trên.

**Thanh trên cùng gọn lại**
- Bỏ khối logo "p peaDrive" trong header: thanh tiêu đề của cửa sổ đã có icon và tên.
- Cụm "Drive của tôi | Link Drive" và ô dán link nằm trên header, ngay sau tài khoản, nên hai khung bên dưới thẳng
  hàng khi xem 2 cột. Lỗi link hiện nổi ngay dưới ô.

**Thông tin chuyển khoản, tải lên trong "Được chia sẻ với tôi"**
- Hộp mã QR có thêm ngân hàng, số tài khoản (nút sao chép, bỏ khoảng trắng) và người thụ hưởng. Ba giá trị này là
  `BANK_NAME`, `ACCOUNT_NUMBER`, `BENEFICIARY` ở đầu `src/ui/coffee.rs`: đổi ảnh QR thì sửa cho khớp.
- Ảnh QR có thể là SVG, PNG hoặc JPG: thay `assets/coffee_qr.svg` rồi build lại; tệp mới khác tên hay khác đuôi thì
  sửa đường dẫn `QR_FILE` trong cùng tệp đó. Ảnh được co giữ tỉ lệ cho vừa hộp thoại.
- Thư mục trong "Được chia sẻ với tôi" mà bạn có quyền sửa giờ tạo thư mục, tải lên và kéo-thả được. Thư mục chỉ xem
  vẫn khóa kèm lý do. Gốc danh sách không phải một thư mục nên không nhận tệp (thả lên thư mục trong đó thì được).

**Mã QR chuyển khoản, Link Drive, đảo vùng chọn**
- Bấm ly cà phê (ngay bên trái số phiên bản) để mở mã QR chuyển khoản. Ảnh là `assets/coffee_qr.svg`, nhúng vào app
  lúc build. QR trong tệp hiện tại là dạng **đảo màu** (ô sáng trên nền tối), máy quét nào không thử đảo màu sẽ không
  đọc được, nên quét thử bằng app ngân hàng trước khi phát hành.
- Ô đầu hàng ở cột `Tên` đổi thành nút **Đảo vùng chọn** (chưa chọn gì thì bấm là chọn tất cả). Bỏ nút cùng chức
  năng trên thanh công cụ danh sách.
- Dung lượng Google Drive chuyển từ thanh trạng thái lên đáy cột trái, ngay trên cụm tốc độ tải xuống / tải lên.
- **Link Drive** là cụm chuyển "Drive của tôi | Link Drive" (thay nút "Link" cũ). Link đã
  mở được giữ khi chuyển qua lại, đổi tài khoản thì quên. Trong link thao tác như Drive: tạo thư mục, tải lên, kéo-thả,
  đổi tên, thùng rác, tải xuống, chia sẻ link. Chỉ khóa / báo lý do khi không có quyền (link chỉ xem; link tới một tệp
  thì không tải lên hay tạo thư mục được). Bỏ dải thông báo "chỉ xem và tải xuống".

**Phần 8 - hoàn thiện, tối ưu**
- **Phím tắt** (bảng ở trên) và **menu chuột phải** trên dòng / vùng trống của cả hai khung.
- **Trạng thái rỗng, đang tải, lỗi**: lời nhắn riêng cho từng khu vực; lọc không ra kết quả có nút "Xóa bộ lọc";
  Link Drive có nút dán từ bộ nhớ tạm, vòng xoay khi đang mở và báo lỗi ngay dưới ô dán; mất kết nối có nút "Thử lại",
  tác vụ chuyển sang "Chờ kết nối".
- **Danh sách ảo** cho hai khung và hàng đợi: chỉ dựng các dòng đang thấy (dữ liệu giả lập có thư mục
  "Drone Library" 5.001 mục để thử). Danh sách dòng chỉ tính lại khi dữ liệu, bộ lọc hoặc cách sắp xếp đổi.
- **Quét tệp thả vào chạy nền** (tối đa 1.000.000 mục, không đi theo liên kết tượng trưng bên trong) nên giao diện
  không đơ với thư mục lớn.
- **Chọn theo `.txt`** đọc tệp thật (tối đa 2 MiB, UTF-8 hoặc UTF-16). Mỗi tên cách nhau bằng xuống dòng, dấu phẩy
  hoặc chấm phẩy; không tách theo dấu cách.
- Hộp thoại đặt tên bôi đen sẵn tên (đổi tên tệp thì chừa phần đuôi). Chiều cao hàng đợi co theo cửa sổ.
- Chỉ nhúng những icon đang dùng thay cho `AllAssets`; bản release bật `lto` và `strip`.

**Sửa lỗi**
- Không biên dịch được: `ui/about.rs` thiếu `Sizable`.
- Bật "Chỉ mục tôi sở hữu" rồi sang "Được chia sẻ với tôi" / Chế độ Link: danh sách trống mà nút lại bị khóa.
- `Backspace` trong Chế độ Link làm mất đường dẫn Drive đang mở.
- Thư mục chỉ xem trong "Drive của tôi" vẫn nhận tệp thả vào.
- Giữ nguyên tên khi đổi tên vẫn báo "đã đổi tên"; tên `.`, `..` hoặc có ký tự điều khiển được chấp nhận.
- "Mở thư mục" chỉ bôi đen thư mục trong thư mục cha thay vì mở nó.
- Hộp thoại chọn của hệ điều hành không mở được thì im lặng.
- Bắt buộc cập nhật khi đang mở hộp thoại: hộp thoại nằm đè lên lớp khóa.

**Phần 7 - hộp thoại hệ thống**
- **Modal Cài đặt** (nút bánh răng hoặc `Ctrl+,` / `Cmd+,`): số worker mỗi tệp, kích thước chunk (MiB), ring buffer (MiB),
  số tệp tải song song. Chunk và ring buffer đổi theo bội 2; có giới hạn nhỏ nhất / lớn nhất, "Khôi phục mặc định",
  chỉ ghi vào cài đặt khi bấm Lưu. "Số tệp song song" áp dụng ngay cho hàng đợi.
- **Thanh thư mục tải về** (chế độ 1 cột) đã hoạt động: "Đổi thư mục" mở hộp thoại chọn thư mục của hệ điều hành,
  "Mở thư mục" mở trong File Explorer / Finder. Chọn thư mục không ghi được thì báo trước.
- **Modal xác nhận thư mục dự phòng**: tải xuống vào nơi không có quyền ghi (thư mục `Windows`, `Program Files`
  hoặc `Archive 2025` ở khung Máy tính, hoặc thư mục tải về mặc định không ghi được) => hỏi có lưu vào thư mục riêng
  của peaDrive không; đồng ý thì tác vụ đi vào hàng đợi với nơi đến mới.
- **Giới thiệu**: bấm số phiên bản `v0.0.1` ở thanh trạng thái. Có "Kiểm tra cập nhật" và (DEV) ba nút giả lập
  trạng thái cập nhật.
- **Banner cập nhật** khi có bản mới (Cập nhật ngay -> thanh tiến độ -> Khởi động lại để hoàn tất; hoặc Để sau).
  Thanh trạng thái hiện chấm xanh cạnh số phiên bản khi có bản mới.
- **Màn hình khóa** khi có cờ bắt buộc cập nhật: phủ kín cửa sổ, chặn chuột và phím tắt, chỉ còn nút "Cập nhật ngay".

**Phần 6 - Smart Upload**
- Nút "Smart Upload" (thanh công cụ cột Máy tính; ở chế độ 1 cột là ngay sau "Tải thư mục") mở modal cấu hình:
  chọn **thư mục nguồn** (hộp thoại chọn thư mục của hệ điều hành), **thư mục đích** trên Drive, bật / tắt
  **định dạng** bằng chip (Video: MP4, MOV, MXF, AVI; Ảnh: ARW, CR2, CR3, NEF, DNG, JPG, PNG) và ô nhập
  **đuôi tùy ý** (ví dụ `.braw, .r3d`).
- Thư mục đích chọn sẵn thư mục đang mở (trong "Drive của tôi", "Được chia sẻ với tôi" hoặc link có quyền sửa); nơi
  đang mở không nhận tệp thì lấy thư mục đang mở trong "Drive của tôi". Danh sách gồm mọi thư mục có quyền sửa, gõ để lọc.
- Kiểm tra khi bấm "Bắt đầu theo dõi": chưa chọn thư mục, chưa chọn định dạng, hoặc thư mục đã được theo dõi
  => báo lỗi và giữ modal mở.
- Khi có thư mục đang theo dõi, header hiện chỉ báo xanh "N thư mục". Bấm mở menu: đường dẫn (rê chuột xem đủ),
  định dạng → nơi đến, trạng thái ("Đã phát hiện 3 tệp · mới nhất CLIP0003.MP4 (5 giây trước)"), nút **Dừng** từng
  thư mục, **Dừng tất cả** và **Thêm thư mục**. Dừng theo dõi không hủy các tác vụ đã vào hàng đợi.
- MOCK: mỗi vài giây "phát hiện" một tệp mới (đuôi lấy trong số đã chọn, tên kiểu `CLIP0003.MP4`, dung lượng ngẫu nhiên)
  và đưa vào hàng đợi như một tác vụ tải lên.

**Phần 5 - hàng đợi truyền tải**
- Thanh đầu panel: tiêu đề + tóm tắt theo trạng thái ("2 đang chạy · 1 đang chờ · 1 lỗi") và điều khiển chung
  **Tạm dừng tất cả / Tiếp tục tất cả / Dọn danh sách đã xong** (tự mờ khi không có gì để làm).
- Mỗi tác vụ hai dòng: chiều truyền tải, tên tệp, `tài khoản · đã truyền / tổng`, thanh tiến trình + %, tốc độ,
  trạng thái chi tiết (thời gian còn lại khi đang chạy, lý do khi lỗi - rê chuột xem đủ) và nút theo trạng thái:
  Tạm dừng / Tiếp tục / Thử lại / Hủy.
- Số nhảy liên tục (%, tốc độ, dung lượng) dùng font đơn cách của theme trong ô có bề rộng cố định => không xô layout.
- Bộ mô phỏng (MOCK) chạy mỗi 250 ms: tác vụ đang chạy tiến dần với tốc độ dao động, xong thì chuyển Hoàn tất, các tác vụ
  đang chờ tự chạy khi còn chỗ (tối đa `settings.parallel_files`, mặc định 3 - Phần 7 cho sửa). Rảnh thì không vẽ lại.
- Nút hàng đợi ở cột icon bên trái có số đếm tác vụ chưa kết thúc (tối đa "99+").

**Phần 4 - kéo-thả**
- Kéo tệp / thư mục từ File Explorer / Finder thả vào khung Drive (hoặc lên một dòng thư mục để tải vào thư mục đó).
  Khi kéo ngang qua: lớp phủ viền + nền nhạt + dòng "Thả để tải lên “tên thư mục”"; nơi không nhận được
  (thư mục chỉ xem, thùng rác, các danh sách phẳng, link không cho quyền) thì đổi sang màu cảnh báo kèm lý do.
- Chế độ 2 cột: kéo các mục đã chọn qua lại giữa khung Drive và khung Máy tính (Drive -> Máy tính = tải xuống,
  Máy tính -> Drive = tải lên). Hình xem trước đi theo con trỏ ("tên tệp" hoặc "N mục"); thả lên dòng thư mục
  hoặc lên cả khung. Mục trong thùng rác không kéo được.
- Kéo cả nhóm: nhấn vào một dòng đang nằm trong vùng chọn nhiều dòng thì giữ nguyên vùng chọn để kéo;
  chỉ nhấp (không kéo) mới thu về một dòng.
- Nút "Tải lên" và "Tải thư mục lên" mở hộp thoại chọn của hệ điều hành, đi chung luồng với thả tệp.
  (Tách hai nút vì trên Windows hộp thoại không chọn lẫn tệp và thư mục.)

**Phần 3 - đa tài khoản, Chế độ Link, hoàn thiện khu vực Drive**
- Menu tài khoản (bấm chip ở header): chuyển nhanh, thêm tài khoản (đăng nhập giả lập, kiểm tra email / trùng),
  gỡ tài khoản (xác nhận; luôn giữ ít nhất một; gỡ tài khoản đang dùng thì tự chuyển sang tài khoản kề).
  Mỗi tài khoản có cây Drive riêng; đổi tài khoản đưa khung Drive về gốc, thanh dung lượng đổi theo.
- Chế độ Link: dán link rồi Enter để xem thư mục hoặc tệp của link (nay là Link Drive, xem các mục phía trên).
  Chọn một khu vực ở cột trái sẽ quay về Drive.
- Thùng rác: dải thông báo 30 ngày + nút "Dọn sạch thùng rác" (xác nhận). Bộ nhớ: dải dung lượng + "tệp lớn nhất trước".
- Sửa `Dialog::footer`: nhận một phần tử (không phải closure như ví dụ cũ trong tài liệu), xem `dialogs.rs`.

**Phần 2 - duyệt & thao tác file**
- Cây thư mục thật trên mock cho cả Drive và Máy tính: nhấp đúp để vào, nút Back, breadcrumb bấm được
  (đường dẫn dài tự rút gọn), ở gốc ổ đĩa Back về danh sách ổ đĩa.
- Chọn dòng: nhấp, Ctrl/Cmd (thêm/bớt), Shift (chọn dải), ô tick, đảo vùng chọn.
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
| 2 | Duyệt & thao tác file: breadcrumb/Back thật, chọn nhiều (Shift/Ctrl), đảo chọn, nhập `.txt` để tick hàng loạt, sắp xếp, lọc "Chỉ mục tôi sở hữu", tạo thư mục / đổi tên / chia sẻ link / thùng rác | xong (đã build) |
| 3 | Đa tài khoản (popup chuyển / thêm / gỡ), các khu vực Drive đầy đủ, Link Drive (dán URL, thao tác như Drive, chỉ khóa khi không có quyền) | xong (đã build) |
| 4 | Kéo-thả: file từ OS thả vào Drive (hiệu ứng khi kéo ngang), kéo nội bộ giữa 2 pane | xong (đã build) |
| 5 | Hàng đợi đầy đủ: điều khiển chung, nút từng dòng, số cố định chiều rộng, mô phỏng tiến trình | xong (đã build) |
| 6 | Smart Upload: modal cấu hình, chọn định dạng, chỉ báo + popup thư mục đang theo dõi | xong (đã build) |
| 7 | Hộp thoại hệ thống: Cài đặt (`Ctrl+,`), xác nhận thư mục dự phòng, Giới thiệu `v0.0.1`, banner cập nhật, màn hình khóa bắt buộc cập nhật | xong (đã build) |
| 8 | Hoàn thiện: phím tắt, trạng thái rỗng/lỗi/đang tải, virtual list cho danh sách lớn, rà soát i18n, dọn code | xong (đã build, mới thử trên Linux) |

## Còn là "mock" (chờ nối backend thật)

- Cây thư mục Drive / máy tính và tài khoản là dữ liệu giả. Thêm tài khoản coi như Google đã xác thực xong; link được
  nhận dạng bằng mẫu URL rồi sinh nội dung giả sau khoảng 600 ms (bản thật: OAuth qua trình duyệt, gọi Drive API
  theo id trong link và báo lỗi quyền truy cập). Quyền trên link cũng giả: URL có `role=viewer` hoặc `role=reader`
  là chỉ xem, còn lại được sửa; thao tác ghi trong link chỉ đổi dữ liệu giả.
- Tải lên / tải xuống / thả tệp chỉ thêm tác vụ vào hàng đợi (dung lượng tệp thả từ hệ điều hành lấy thật).
  Hàng đợi chạy bằng bộ mô phỏng `MockData::tick_transfers`: bản thật nhận tiến độ từ bộ truyền tải, các hàm
  `task_*` / `queue_*` thành lệnh gửi cho bộ truyền tải đó.
- Mất kết nối: ở bản debug, bấm chấm kết nối ở thanh trạng thái để thử.
- Cập nhật phiên bản: trạng thái do nút DEV (chỉ có ở bản debug) trong hộp thoại Giới thiệu đặt; "tải" bản cập nhật
  là tiến độ giả 6 giây và "Khởi động lại" chỉ đặt lại trạng thái.
- Quyền ghi của thư mục ở khung Máy tính lấy từ dữ liệu mock (`LocalEntry::writable`); thư mục tải về mặc định
  được kiểm tra thật nếu tồn tại (thử tạo một tệp tạm), không thì dùng quy tắc theo tên.
- Bốn thông số Cài đặt đã lưu được nhưng chỉ "số tệp song song" có tác dụng với hàng đợi mô phỏng.
- Smart Upload chưa theo dõi hệ thống tệp thật: `MockData::tick_smart_upload` giả lập việc phát hiện tệp mới
  (bản thật: bộ theo dõi hệ thống tệp, chỉ lấy tệp xuất hiện sau khi bắt đầu theo dõi và đã ghi xong).
