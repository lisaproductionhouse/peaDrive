# peaDrive

Ứng dụng desktop **Windows & macOS** tải file/thư mục Google Drive tốc độ cao. **100% Rust**, giao diện GPUI — không server giao diện trên `127.0.0.1`.

- **Xác thực:** Google OAuth 2.0 **PKCE (S256)**. Backend Rust mở *trình duyệt mặc định của OS*, nhận `code`, đổi token, lưu trong Keychain (macOS) / Credential Manager (Windows).
- **Tải:** Direct Chunked Streaming — mỗi file chia chunk, **worker pool** tải song song bằng `Range`, ghi qua **ring buffer** thẳng xuống `.part` bằng `pwrite` đúng offset.
- **Quota:** dùng API chính thức bằng tài khoản của bạn; tự giảm worker khi bị rate limit; khi file báo `downloadQuotaExceeded` thì copy server-side vào Drive cá nhân, tải bản copy rồi xoá (với scope `drive.file`, bước copy chỉ chạy được khi Drive cho phép copy file nguồn; nếu bị từ chối, app báo cách tự tạo bản sao trên Drive rồi dán link bản sao).
- **Resume:** `<tên>.part` + `<tên>.peadrive` (bitmap chunk) · khôi phục hàng đợi sau khi mở lại app.
- **Tải lên thủ công:** chọn file/thư mục bên khung *Máy của tôi* rồi bấm **Tải lên** (hoặc kéo-thả sang khung Google Drive, hoặc kéo thẳng từ File Explorer / Finder vào khung Google Drive): app dựng lại cấu trúc thư mục trên Drive, xếp mỗi file vào **Hàng đợi** (phiên *resumable*) và bỏ qua file đã có đúng phiên bản. Xem mục [Tải lên thủ công](#tải-lên-thủ-công) và [Kéo-thả](#kéo-thả).
- **Smart Upload:** worker nền tự quét thư mục render (DaVinci, Capture One…) và tải file mới lên Drive qua phiên *resumable*; chỉ tải file đã **không bị sửa đổi ít nhất 2 phút**. Xem mục [Smart Upload](#smart-upload-tải-lên-tự-động-file-đang-render).

Kiến trúc chi tiết: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md). Ghép giao diện GPUI: [`docs/GPUI_INTEGRATION.md`](docs/GPUI_INTEGRATION.md).

**Hai bản build từ một mã nguồn:** bản mặc định (*public*, phát hành rộng rãi) xin `drive.readonly` + `drive.file`; bản cá nhân (*personal*, cờ Cargo `full-drive`) xin toàn quyền `drive`. Hai bản chỉ khác nhau ở bộ scope và danh tính (tên app, thư mục dữ liệu, keychain, OAuth client) — xem [`docs/FLAVORS.md`](docs/FLAVORS.md).

## Chuẩn bị Google OAuth (một lần)

1. [Google Cloud Console](https://console.cloud.google.com/) → tạo project → bật **Google Drive API**.
2. *OAuth consent screen* → thêm tài khoản của bạn làm **Test user**; ở mục *Data access* khai báo **đúng hai scope** `drive.readonly` và `drive.file` (xem bên dưới; bản `full-drive`: đúng **một** scope `drive`, ở project riêng).
3. *Credentials* → **Create credentials → OAuth client ID** → loại **Desktop app**.
4. Điền *Client ID* và *Client secret* vào file của flavor ở **gốc dự án**: `.env.public` (bản mặc định) hoặc `.env.personal` (bản `full-drive`) — sao chép từ `.env.public.example` / `.env.personal.example`. `build.rs` đọc file lúc build và **khoá cứng** vào app: người dùng cuối không nhập và không đổi được (Cài đặt không có ô nhập API/OAuth; app không đọc client từ file, biến môi trường hay Cài đặt lúc chạy). Hai file thật chứa secret nên nằm trong `.gitignore`; chỉ commit file `.example`. Chi tiết: [`docs/FLAVORS.md`](docs/FLAVORS.md).

> **Lưu ý**
> - **Scope** (hằng `OAUTH_SCOPES` trong `crates/peadrive-core/src/config.rs`; phải khớp từng chữ với danh sách ở consent screen). Bản mặc định xin hai scope:
>   - `https://www.googleapis.com/auth/drive.readonly` — xem và tải mọi file (duyệt, liệt kê, tải về, export). Google xếp vào nhóm **restricted**.
>   - `https://www.googleapis.com/auth/drive.file` — tạo file/thư mục mới; sửa/xoá/chia sẻ **chỉ những mục do chính peaDrive tạo**. Nhóm non-sensitive.
>   - Hệ quả: peaDrive **không** đổi tên/xoá/chia sẻ được file có sẵn của bạn trên Drive (các mục đó bị làm mờ trong menu chuột phải) và chỉ tải lên được vào *Drive của tôi* hoặc thư mục do peaDrive tạo. Nếu thư mục cùng tên đã có sẵn, peaDrive tạo thư mục `<tên> (peaDrive)` bên cạnh. Chi tiết: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md#quyền-drive-scope).
>   - Vì có `drive.readonly`, phát hành rộng rãi vẫn phải qua *restricted scope verification* của Google. Hướng dẫn nộp hồ sơ: [`docs/GOOGLE_VERIFICATION.md`](docs/GOOGLE_VERIFICATION.md).
>   - Bản `full-drive` (cá nhân) xin **một** scope `https://www.googleapis.com/auth/drive` (restricted): toàn quyền nên không có các hạn chế trên. Dùng project / Client ID riêng và không phát hành rộng rãi (xem [`docs/FLAVORS.md`](docs/FLAVORS.md)).
>   - **Thông báo quyền riêng tư** kèm link <https://peamark.com/privacy> **phải** hiển thị ngay trong giao diện (yêu cầu với app GPUI): màn hình đăng nhập (ngay dưới nút *Kết nối Google Drive*) và hộp thoại *Giới thiệu* (bấm vào số phiên bản ở chân thanh bên); hằng `PRIVACY_URL` trong `ui/app.js`.
> - Project ở trạng thái **Testing** → refresh token chỉ sống **7 ngày**. Chuyển consent screen sang **In production** để không phải đăng nhập lại.
> - `client_secret` của Desktop app không phải bí mật thật sự nhưng Google vẫn yêu cầu khi đổi code.
> - Chỉ có **một** socket loopback tạm trên `127.0.0.1:<cổng ngẫu nhiên>` trong lúc đăng nhập (Google bắt buộc với client Desktop), đóng ngay khi nhận code.

## Chạy / build

Yêu cầu: Rust ≥ 1.85. App giao diện (GPUI) chưa nằm trong repo này; hiện build và kiểm thử được lõi và viewmodel:

```bash
# OAuth client của từng flavor nằm trong file riêng ở gốc dự án (xem bước 4 ở trên)
cp .env.public.example .env.public          # rồi điền PEADRIVE_CLIENT_ID / PEADRIVE_CLIENT_SECRET
cp .env.personal.example .env.personal      # chỉ cần khi build bản cá nhân

cargo test                                  # unit + e2e với Drive giả lập (Range, ngắt kết nối, 429, quota, export…)
cargo test --features full-drive    # cùng bộ test cho bản cá nhân
```

Build **release** dừng với lỗi rõ ràng nếu file của flavor thiếu hoặc chưa điền đủ Client ID / secret; build dev và test chỉ cảnh báo (đăng nhập sẽ báo "chưa được nhúng Client ID"). Biến môi trường `PEADRIVE_CLIENT_*` bị bỏ qua.


## Cài đặt hiệu năng (Ctrl/⌘ + ,)

| Mục | Mặc định | Ghi chú |
|---|---|---|
| Worker mỗi file | 8 | tối đa 32; tự giảm một nửa khi rate limit, tăng lại 1 mỗi 10s yên ổn |
| Chunk | 16 MiB | 1–128 MiB |
| Ring buffer mỗi worker | 8 MiB | RAM tối đa ≈ worker × ring × số file song song |
| File song song | 2 | |

## Cấu trúc

```
crates/peadrive-core       lõi: auth · drive · engine (tải xuống / tải lên / Smart Upload / hàng đợi) · local · update
                           · service (mặt cắt cho giao diện) · backend (runtime Tokio cho GPUI) · paths
crates/peadrive-viewmodel  logic giao diện thuần Rust: sắp xếp, chọn, điều hướng, Link Mode, nhập danh sách, hàng đợi,
                           hộp thoại, đa ngôn ngữ VI/EN/ZH, tuỳ chọn, VietQR
assets/icons               icon ứng dụng
docs/                      kiến trúc, hai bản build, xác minh Google, ghép giao diện GPUI
```

## Giao diện

Giao diện web cũ (Tauri) đã được gỡ bỏ; giao diện mới viết bằng **GPUI** và ghép vào hai crate trên theo [`docs/GPUI_INTEGRATION.md`](docs/GPUI_INTEGRATION.md) (kèm checklist mọi màn hình cần có). Nút **Gửi 1 ly cà phê** sẽ bật lại trong app GPUI; nội dung và mã VietQR (một tài khoản TPBank duy nhất) đã có trong `peadrive-viewmodel`.


## Tải lên thủ công

Chọn file và/hoặc thư mục bên khung **Máy của tôi**, mở thư mục Drive đích bên khung Google Drive rồi bấm **Tải lên** (hoặc kéo-thả sang khung Drive, hoặc chuột phải → *Tải lên Google Drive*). Cũng có thể kéo file/thư mục **từ File Explorer / Finder** thả thẳng vào khung Drive — xem mục [Kéo-thả](#kéo-thả).

- **Cấu trúc đích:** thư mục đã chọn trở thành thư mục con của thư mục Drive đang mở, giữ nguyên thư mục con (kể cả thư mục rỗng); file chọn lẻ vào thẳng thư mục đang mở. Bỏ qua file ẩn (tên bắt đầu bằng `.`), liên kết tượng trưng và file rỗng (Drive không nhận phiên 0 byte); quét tối đa 16 cấp thư mục con.
- **Không tải trùng:** mỗi file được đối chiếu với Drive bằng cùng cơ chế chữ ký `pdSrc` như Smart Upload: đã có đúng phiên bản thì bỏ qua; file do peaDrive tải lên trước đó mà nguồn đã đổi thì ghi đè đúng file cũ; còn lại tạo mới. Khác Smart Upload: chạy **một lần**, mọi định dạng và không bắt file phải "yên" 2 phút (bạn tự chọn file đã xong).
- **Quyền `drive.file` (bản mặc định):** chỉ ghi được vào *Drive của tôi* và thư mục do peaDrive tạo. Nếu thư mục đang mở **không** do peaDrive tạo, app **hỏi** trước rồi mới tải vào `Drive của tôi › peaDrive Uploads › <tên thư mục đang mở>` (thư mục do app tạo; sau đó bạn kéo sang đúng chỗ trên Google Drive nếu muốn). File cùng tên do bạn tự tải lên bằng web không bao giờ bị ghi đè. Bản `full-drive` ghi được vào mọi thư mục nên không hỏi.
- Mỗi file là một tác vụ trong **Hàng đợi** (tạm dừng / huỷ / thử lại như tải xuống). Tác vụ dở dang không được lưu qua lần mở app sau; chạy lại đúng thao tác đó thì file đã lên được bỏ qua.

Lõi: `Service::upload(folder_id, paths, use_fallback)` → `UploadStarted`. Đích không ghi được và chưa đồng ý thì trả `needs_fallback` mà chưa làm gì.

## Kéo-thả

Mọi cách kéo-thả đều đi qua đúng luồng của nút **Tải lên** / **Tải xuống** (cùng kiểm tra, cùng hàng đợi, cùng thông báo).

- **Từ File Explorer / Finder vào app:** thả file và/hoặc thư mục vào khung **Google Drive** = tải lên thư mục Drive đang mở. Thả chỗ khác chỉ nhắc, không làm gì.
- **Giữa hai khung:** kéo hàng đã chọn (hoặc một hàng chưa chọn — khi đó chỉ chọn riêng hàng đó): *Máy → Drive* = tải lên, *Drive → Máy* = tải xuống thư mục đang mở bên máy.
- Chỉ nhận file có **đường dẫn thật trên đĩa** (không nhận nội dung trong `.zip` mở bằng Explorer, tệp đính kèm thư…). Windows: chạy peaDrive bằng *Run as administrator* thì Explorer quyền thường không thả vào được (UIPI).

Cách nối với GPUI: [`docs/GPUI_INTEGRATION.md`](docs/GPUI_INTEGRATION.md). Sau khi ghép, kiểm tra tay trên cả Windows và macOS: kéo một file, một thư mục có thư mục con, 20+ mục; rê ra khỏi cửa sổ; thả sai khung; màn hình tỷ lệ > 100 % / Retina.

## Smart Upload (tải lên tự động file đang render)

Chọn một (hoặc nhiều) thư mục bên khung **Máy của tôi**, mở thư mục Drive đích bên khung Google Drive, bấm **Smart Upload** → chọn định dạng (Video: MP4, MOV, MXF, AVI; Ảnh: ARW, CR2, CR3, NEF, DNG, JPG/JPEG, PNG — tick sẵn — và ô nhập thêm đuôi file tuỳ ý) → **Bắt đầu tải lên**. Nút chỉ bấm được khi đang chọn ít nhất một thư mục. Mỗi thư mục có một worker nền ở backend (`engine/smart.rs`) quét thư mục (cả thư mục con) mỗi 10 giây và tự tải lên file mới do DaVinci Resolve, Capture One… xuất ra.

- **Luật bắt buộc — không tải file đang render dở:** chỉ đưa vào hàng đợi file có `Modified Time` cách giờ hệ thống **ít nhất 2 phút** (`SMART_MIN_AGE`). Điều kiện này được kiểm tra lại lần nữa ngay lúc bắt đầu gửi (tác vụ có thể chờ lâu trong hàng đợi), và nếu file bị ghi tiếp giữa chừng thì việc gửi dừng lại. File bị ghi lại phải "yên" đủ 2 phút một lần nữa. File rỗng hoặc đang bị phần mềm khác khoá độc quyền cũng được chờ.
- **Đích:** `<thư mục Drive đang mở>/<tên thư mục nguồn>/<thư mục con…>/<file>`; thư mục còn thiếu được tạo tự động. Hộp thoại hiện sẵn đường dẫn đích.
- **Không tải trùng:** trước khi xếp hàng, worker đối chiếu với Drive. Chưa có → tạo mới. Đã có đúng phiên bản này (chữ ký `dung lượng:ngày sửa` ghi trong `appProperties.pdSrc`), hoặc file tải tay cùng tên và cùng dung lượng → bỏ qua. Có bản cũ của chính file này → **ghi đè** (giữ link; Drive giữ lịch sử phiên bản), nên render lại cùng tên không sinh bản trùng. Bước đối chiếu này được làm hai lần — lúc quét (để không xếp hàng file đã có) và lại ngay lúc tác vụ bắt đầu gửi — nên dù file bị ghi lại giữa chừng hay tác vụ lỗi được xếp hàng lại cũng không thể sinh bản trùng; file đã có đúng phiên bản hiện là dòng *Đã có sẵn* trong hàng đợi.
- **Tải lên:** phiên *resumable* của Drive, chunk theo cài đặt Chunk nhưng tối đa 32 MiB, tiếp tục được sau mất mạng / tạm dừng / lỗi 5xx. Tác vụ hiện trong **Hàng đợi** (cột Thao tác = Tải lên) và tạm dừng / huỷ / thử lại như tải xuống; tác vụ lỗi tự xếp hàng lại sau 5 phút. "Tạm dừng tất cả" cũng dừng quét.
- **Quản lý:** khi có thư mục đang được theo dõi, thanh Hàng đợi hiện nút ⚡ kèm số thư mục → danh sách (đã tải lên / đã có trên Drive / đang chờ ổn định) và nút **Dừng**. Dừng chỉ ngừng theo dõi; file đã vào hàng đợi vẫn tải tiếp.

Lõi: `Service::smart_start`, `smart_list`, `smart_stop`; `Service::queue` kèm số thư mục đang theo dõi (`smart`).

## Kiểm tra phiên bản (máy chủ của bạn)

Ngay khi app khởi động, backend gọi `GET <API>?app=peadrive&version=<phiên bản app>` (đúng `check_version.php` + `app_config.json` bạn gửi):

- `force_update = true` (thấp hơn `min_required_version`) → **app bị chặn hoàn toàn**: lớp phủ làm mờ toàn bộ app, bên trên là modal không tắt/ẩn được ("Phiên bản ứng dụng của bạn đã cũ. Vui lòng cập nhật lên phiên bản mới nhất để tiếp tục sử dụng." + nút **Cập nhật ngay**). Nút mở **liên kết tải thẳng** `https://www.peamark.com/app-api/download.php?app=peadrive&os=win` bằng trình duyệt mặc định. Việc chặn nằm **ở backend**: mọi lời gọi khác bị từ chối và các tác vụ đang chạy bị tạm dừng, nên không vượt qua được bằng cách bỏ qua giao diện.
- `update_available = true` (thấp hơn `latest_version`) → chỉ hiện thông báo có bản mới như trước, không chặn.
- Không liên lạc được máy chủ / máy chủ trả lỗi → **không chặn** (chỉ chặn khi máy chủ nói rõ phiên bản đã cũ).
- Phiên bản app lấy từ `version` trong `Cargo.toml` (workspace) — **hiện đặt `0.0.1`** (giai đoạn đang phát triển, chưa phát hành); cả hai flavor dùng chung một phiên bản. Khi phát hành bản mới nhớ đổi cả hai file (cargo tự cập nhật dòng `peadrive` / `peadrive-core` trong `Cargo.lock` khi build); test `app_version_is_defined_once_and_matches_tauri_conf` báo ngay nếu hai file lệch nhau. **Lưu ý máy chủ:** với `0.0.1`, máy chủ sẽ coi app thấp hơn `latest_version` (hiện thông báo có bản mới) và nếu thấp hơn `min_required_version` thì lớp chặn bắt buộc cập nhật xuất hiện — trong giai đoạn đang phát triển hãy đặt cả hai giá trị này trong `app_config.json` về `0.0.1`; khi phát hành thật thì đặt lại cho khớp bản phát hành (muốn thử với máy chủ khác thì build với `PEADRIVE_VERSION_API`, xem dòng dưới).
- URL API mặc định `https://www.peamark.com/app-api/check_version.php`; cố định trong mã nguồn (`config.rs`). Muốn trỏ một bản build sang máy chủ khác (thử nghiệm) thì đặt biến môi trường `PEADRIVE_VERSION_API` **lúc build**; lúc chạy app không đọc biến môi trường nên người dùng cuối không đổi được.
- **Liên kết tải bản mới** — nút *Cập nhật ngay* của lớp chặn và nút *Tải về* của thanh "Đã có bản mới" — là hằng số `UPDATE_URL` trong `crates/peadrive-core/src/config.rs`: `https://www.peamark.com/app-api/download.php?app=peadrive&os=win` trên Windows, `os=mac` trên macOS (`https://www.peamark.com/app-api/download.php?app=peadrive&os=mac`). Địa chỉ phải là `https` (route mở link từ chối mọi scheme khác) và chỉ khai báo ở đúng một chỗ: `bridge.js` không giữ bản sao nào mà hỏi backend qua `/api/status`.

## Giới hạn đã biết

- **Ổ đĩa trong "Máy tính"**: dung lượng ổ trên Windows đọc thẳng bằng `GetDiskFreeSpaceExW` (không qua `fs4`: `fs4` gọi `GetVolumePathNameW` trước, hàm này lỗi trên ổ RAM disk ImDisk nên ổ từng biến mất khỏi danh sách). Ổ không đọc được dung lượng (đầu đọc thẻ trống, ổ mạng ngắt…) không hiện. Không thấy một ổ? Chạy `tools/drive-probe.ps1` (PowerShell, cửa sổ thường): nó phát lại từng bước của hàm đọc dung lượng, in kết quả và thời gian của mỗi bước, rồi chỉ ra bước nào làm ổ bị ẩn.
- Tải xuống, tải lên (thủ công và Smart Upload), duyệt Drive (Của tôi, Được chia sẻ, Có gắn dấu sao, Thùng rác, Bộ nhớ), tạo thư mục, đổi tên, xoá, chia sẻ link đều hoạt động; riêng tải lên và các thao tác sửa/xoá/chia sẻ bị giới hạn theo quyền `drive.file` ở bản mặc định (xem mục *Quyền `drive.file`* bên dưới).
- Bản trước dùng một ô keychain chung; sau khi nâng cấp, tài khoản đã đăng nhập ở bản cũ cần đăng nhập lại một lần (mỗi tài khoản một ô riêng).
- Gỡ (đăng xuất) một tài khoản sẽ **tạm dừng** (không xoá) tác vụ của nó; đăng nhập lại đúng tài khoản đó rồi *Thử lại/Tiếp tục* để chạy tiếp.
- **Smart Upload không được khôi phục sau khi tắt app**, và tác vụ tải lên dở dang cũng không lưu: mở lại app thì chọn lại thư mục rồi bấm *Bắt đầu tải lên* (file đã có đúng phiên bản trên Drive được bỏ qua, file còn dở tải lại từ đầu).
- Smart Upload bỏ qua file ẩn (tên bắt đầu bằng `.`), liên kết tượng trưng và file rỗng; quét tối đa 16 cấp thư mục con.
- Thông báo lỗi từ backend Rust hiện chỉ có tiếng Việt (giao diện thì đủ VI/EN/ZH).
- Vị trí *Bộ nhớ dùng chung* (Shared Drive) được lõi hỗ trợ nhưng giao diện chủ ý không hiện (`drive_pane::SIDEBAR`).
- **Quyền `drive.file` (bản mặc định)**: peaDrive chỉ sửa, xoá, đổi tên, chia sẻ được mục do chính nó tạo (các mục khác bị làm mờ trong menu chuột phải) và chỉ tải lên được vào *Drive của tôi* hoặc thư mục do peaDrive tạo. Thư mục trùng tên của bạn được giữ nguyên: peaDrive dùng thư mục `<tên> (peaDrive)` bên cạnh. Bản copy dự phòng khi hết quota tải chỉ chạy nếu Drive cho phép copy file nguồn — chưa kiểm chứng bằng tài khoản thật (xem [`docs/GOOGLE_VERIFICATION.md`](docs/GOOGLE_VERIFICATION.md)). Bản `full-drive` không có các giới hạn này.
- Bản copy dự phòng cần dung lượng trống trong Drive của bạn (tài khoản miễn phí 15 GB). Nếu app bị tắt đột ngột khi đang copy, bản tạm nằm trong thư mục `peaDrive Temp` ở My Drive — có thể xoá tay.
- File Google Docs/Sheets/Slides (và Drawings) tải trực tiếp được, xuất sang docx/xlsx/pptx/pdf qua `files.export`. Drive chỉ cho xuất tối đa **10 MB**; vượt quá thì tác vụ báo lỗi và hướng dẫn tải từ trình duyệt. Tải lại cùng một file Google sẽ tạo bản `tên (1)…` vì không so được nội dung.
- Chưa ký số (code signing/notarization): Windows SmartScreen / macOS Gatekeeper sẽ cảnh báo với bản tự build.
