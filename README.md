# peaDrive

Ứng dụng desktop **Windows & macOS** tải file/thư mục Google Drive tốc độ cao. **100% Rust + Tauri 2** — không Go, không server giao diện trên `127.0.0.1`. Giao diện nằm ở `ui/` (`index.html` + `style.css` + `app.js`); icon ứng dụng là `logo_peamark_icon.png` (bộ icon trong `src-tauri/icons/`, tạo lại bằng `cargo tauri icon <png>`).

- **Xác thực:** Google OAuth 2.0 **PKCE (S256)**. Backend Rust mở *trình duyệt mặc định của OS*, nhận `code`, đổi token, lưu trong Keychain (macOS) / Credential Manager (Windows).
- **Tải:** Direct Chunked Streaming — mỗi file chia chunk, **worker pool** tải song song bằng `Range`, ghi qua **ring buffer** thẳng xuống `.part` bằng `pwrite` đúng offset.
- **Quota:** dùng API chính thức bằng tài khoản của bạn; tự giảm worker khi bị rate limit; khi file báo `downloadQuotaExceeded` thì copy server-side vào Drive cá nhân, tải bản copy rồi xoá (với scope `drive.file`, bước copy chỉ chạy được khi Drive cho phép copy file nguồn; nếu bị từ chối, app báo cách tự tạo bản sao trên Drive rồi dán link bản sao).
- **Resume:** `<tên>.part` + `<tên>.peadrive` (bitmap chunk) · khôi phục hàng đợi sau khi mở lại app.
- **Tải lên thủ công:** chọn file/thư mục bên khung *Máy của tôi* rồi bấm **Tải lên** (hoặc kéo-thả sang khung Google Drive, hoặc kéo thẳng từ File Explorer / Finder vào khung Google Drive): app dựng lại cấu trúc thư mục trên Drive, xếp mỗi file vào **Hàng đợi** (phiên *resumable*) và bỏ qua file đã có đúng phiên bản. Xem mục [Tải lên thủ công](#tải-lên-thủ-công) và [Kéo-thả](#kéo-thả).
- **Smart Upload:** worker nền tự quét thư mục render (DaVinci, Capture One…) và tải file mới lên Drive qua phiên *resumable*; chỉ tải file đã **không bị sửa đổi ít nhất 2 phút**. Xem mục [Smart Upload](#smart-upload-tải-lên-tự-động-file-đang-render).

Kiến trúc chi tiết (kèm bảng endpoint giao diện ↔ backend): [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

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
>   - **Thông báo quyền riêng tư** kèm link <https://peamark.com/privacy> hiển thị ngay trong giao diện: màn hình đăng nhập (ngay dưới nút *Kết nối Google Drive*) và hộp thoại *Giới thiệu* (bấm vào số phiên bản ở chân thanh bên); hằng `PRIVACY_URL` trong `ui/app.js`.
> - Project ở trạng thái **Testing** → refresh token chỉ sống **7 ngày**. Chuyển consent screen sang **In production** để không phải đăng nhập lại.
> - `client_secret` của Desktop app không phải bí mật thật sự nhưng Google vẫn yêu cầu khi đổi code.
> - Chỉ có **một** socket loopback tạm trên `127.0.0.1:<cổng ngẫu nhiên>` trong lúc đăng nhập (Google bắt buộc với client Desktop), đóng ngay khi nhận code. Giao diện chạy trong WebView của Tauri, nạp qua `tauri://`.

## Chạy / build

Yêu cầu: Rust ≥ 1.85, [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (Windows: WebView2 + MSVC; macOS: Xcode CLT).

```bash
cargo install tauri-cli --version "^2" --locked

# OAuth client của từng flavor nằm trong file riêng ở gốc dự án (xem bước 4 ở trên)
cp .env.public.example .env.public          # rồi điền PEADRIVE_CLIENT_ID / PEADRIVE_CLIENT_SECRET
cp .env.personal.example .env.personal      # chỉ cần khi build bản cá nhân

cargo tauri dev            # chạy thử (bản public)
cargo tauri build          # .msi/.exe (Windows), .app/.dmg (macOS)

# Bản cá nhân (toàn quyền Drive): scope `drive`, tên app / identifier / keychain riêng — xem docs/FLAVORS.md
cargo tauri build --features full-drive --config src-tauri/tauri.personal.conf.json
```

Build **phát hành** (`cargo tauri build`) dừng với lỗi rõ ràng nếu file của flavor thiếu hoặc chưa điền đủ Client ID / secret; build dev và test chỉ cảnh báo (đăng nhập sẽ báo "chưa được nhúng Client ID"). Biến môi trường `PEADRIVE_CLIENT_*` trong shell bị bỏ qua, nên không thể nhúng nhầm client của flavor khác.

Kiểm thử (không cần Tauri/WebView):

```bash
cargo test -p peadrive-core                          # unit + e2e với Drive giả lập (Range, ngắt kết nối, 429, quota, API của giao diện)
cargo test -p peadrive-core --features full-drive     # cùng bộ test cho bản cá nhân (assert scope tự đổi theo bản build)
cd tools/ui-smoke && npm install && npm test         # index.html + bridge.js trong jsdom với JSON thật do Rust sinh ra
```

## Cài đặt hiệu năng (Ctrl/⌘ + ,)

| Mục | Mặc định | Ghi chú |
|---|---|---|
| Worker mỗi file | 8 | tối đa 32; tự giảm một nửa khi rate limit, tăng lại 1 mỗi 10s yên ổn |
| Chunk | 16 MiB | 1–128 MiB |
| Ring buffer mỗi worker | 8 MiB | RAM tối đa ≈ worker × ring × số file song song |
| File song song | 2 | |

## Cấu trúc

```
crates/peadrive-core   lõi: auth (đa tài khoản) · drive (client + pool theo tài khoản) · local · update (kiểm tra phiên bản) · api (định tuyến /api/*) · engine (ring, writer, worker, job, manager)
src-tauri              vỏ Tauri: lệnh `api`, cửa sổ + bridge.js, tauri.conf.json
ui/                    index.html + style.css + app.js (giao diện) + qrtpbank.svg
tools/ui-smoke         thử giao diện trong jsdom
```

## Giao diện (`ui/`)

`index.html` nạp `style.css` và `app.js` (cùng thư mục); `qrtpbank.svg` nằm cạnh và được nhúng vào app. Lần cập nhật đa tài khoản / Link Mode **có sửa `index.html`** (đa tài khoản và Link Mode cần logic trong trang): xem chính xác các chỗ đổi ở [`docs/index.html.changes.patch`](docs/index.html.changes.patch) để gộp vào bản của bạn.

| Tính năng | Cách hoạt động |
|---|---|
| **Đa tài khoản, chuyển tức thì** | Mỗi tài khoản Google có token riêng trong Keychain / Credential Manager; danh sách ở `accounts.json`. Menu tài khoản lấy danh sách từ backend; **chuyển tài khoản = một lệnh nội bộ** (không mở trình duyệt, không đăng nhập lại). "Thêm tài khoản khác" mở đăng nhập Google (luôn có hộp chọn tài khoản). Tác vụ gắn với tài khoản đã tạo ra nó nên vẫn chạy đúng khi bạn đổi tài khoản; tài khoản mất phiên (token bị thu hồi/hết hạn) thì giao diện tự mở đăng nhập lại cho riêng tài khoản đó. |
| **Link Mode** | Chọn *Link Drive* ở khung Google Drive → dán link → bấm truy cập: **cả khung Drive chuyển sang nội dung của link** (file hoặc thư mục, kể cả link cũ có `resourcekey`), tách hẳn khỏi Drive của tôi, chỉ xem/tải (không tải lên, tạo thư mục, đổi tên, xoá, chia sẻ). Không còn popup nhập link / chọn thư mục đích: chọn mục rồi bấm Tải xuống hoặc kéo sang khung máy. Chọn lại *Drive của tôi* hoặc bất kỳ mục thanh bên nào để thoát, trạng thái cũ được khôi phục. **Link nằm trong Drive của tôi của tài khoản đang đăng nhập** (thư mục hoặc tệp ở bất kỳ cấp nào) thì KHÔNG vào Link Mode: app chuyển sang tab *Drive của tôi* và mở thẳng vị trí đó — link thư mục mở chính thư mục; link tệp mở thư mục chứa tệp rồi chọn và cuộn tới tệp. Link của người khác, mục *Được chia sẻ với tôi*, Shared Drive, mục trong thùng rác, hoặc không đọc được chuỗi thư mục cha thì xử lý như bên trên (Link Mode). Link sai/không truy cập được thì báo lỗi và ở nguyên chế độ cũ. Dán link (Ctrl+V) hoặc Ctrl+L chỉ điền sẵn ô link; thả link vào khung thì truy cập luôn. |
| **Kiểm tra phiên bản lúc khởi động** | Xem mục dưới. |
| Đa ngôn ngữ VI / EN / ZH | do trang tự dịch (`peadrive.lang`); hộp thoại **Cài đặt** và lớp chặn phiên bản của cầu nối cũng đổi theo ngôn ngữ |
| Thanh dung lượng Drive, Thông tin ứng dụng | `/api/drive/about`, `/api/update/check` |
| **Nhập danh sách (.txt)** | Nút ở đầu mỗi khung: mỗi dòng là một tên file/thư mục (có thể kèm đường dẫn; dòng trống và dòng bắt đầu bằng `#` bị bỏ qua), khớp không phân biệt hoa/thường; dòng không có đuôi (vd `DSC00123`) khớp mọi file cùng tên gốc (`.ARW`, `.JPG`…). Các mục khớp được tick (thay cho vùng chọn hiện tại), chỉ đối chiếu với mục đang hiển thị. |
| **Đảo chiều vùng chọn** | Nút icon bên trái tiêu đề cột *Tên*: chưa chọn mục nào → **chọn tất cả**; đã có mục được chọn → **đảo chiều**. |
| **Thanh công cụ** | *Thư mục mới* và *Tải xuống* nằm cạnh menu tài khoản; *Smart Upload* nằm bên trái *Tải lên*. |
| **Thanh đường dẫn** | Nút Back luôn cố định bên trái, nằm NGOÀI vùng cuộn: đường dẫn dài hoặc sâu chỉ cuộn phần breadcrumb (luôn thấy thư mục hiện tại ở cuối), không đẩy hay che nút Back. Tên thư mục quá dài bị cắt bằng "…" (rê chuột để xem tên đầy đủ). Áp dụng cho cả khung Drive và khung máy. |
| **Chủ sở hữu** | Mục KHÔNG thuộc tài khoản đang đăng nhập có một chấm cam nhỏ ở góc icon; rê chuột vào icon thấy chủ sở hữu ("Tên (email)"). Mục của chính mình không có dấu nên danh sách luôn sạch. Menu sắp xếp có thêm mục tick **Chỉ mục tôi sở hữu** (mặc định tắt): bật thì chỉ còn mục của mình, nút menu có chấm báo và thanh trạng thái hiện *Đang lọc: chỉ mục tôi sở hữu*; bộ lọc giữ khi đổi thư mục / vị trí và về tắt khi mở lại app. Mục chưa rõ chủ sở hữu (vd. trong Shared Drive — Drive không báo `ownedByMe`) thì không có dấu và bị ẩn khi bật lọc. |
| **Nút Cài đặt** | Biểu tượng bánh răng ở cuối thanh công cụ (sau nút sáng/tối) mở bảng cài đặt bất cứ lúc nào; Ctrl/⌘ + `,` vẫn dùng được. Bảng chỉ còn thiết lập cá nhân (hiệu năng tải, quota & toàn vẹn): OAuth client đã khoá cứng lúc build nên không có ô nhập API/OAuth. |
| **Chấm trạng thái** (thanh dưới) | Thay chữ "Sẵn sàng": **xanh** = sẵn sàng, **đỏ** = chưa sẵn sàng, tooltip nêu lý do — chưa đăng nhập Google Drive, không liên lạc được với Google (mất mạng), hoặc không liên lạc được với backend. Dữ liệu thật: backend trả `ready` + `ready_reason` trong `/api/transfer/queue` (hỏi mỗi 0,5 s) và `/api/status` (mỗi 15 s); `DriveClient::reachable` dựa vào kết quả các request thật trong 10 giây gần nhất, hoặc một `HEAD` nhẹ khi đang rảnh. |
| **Kéo-thả** | Kéo file/thư mục từ File Explorer / Finder vào khung Google Drive để tải lên; kéo hàng giữa hai khung để tải lên / tải xuống. Xem mục [Kéo-thả](#kéo-thả). |
| **Smart Upload** | Xem mục dưới. |

## Tải lên thủ công

Chọn file và/hoặc thư mục bên khung **Máy của tôi**, mở thư mục Drive đích bên khung Google Drive rồi bấm **Tải lên** (hoặc kéo-thả sang khung Drive, hoặc chuột phải → *Tải lên Google Drive*). Cũng có thể kéo file/thư mục **từ File Explorer / Finder** thả thẳng vào khung Drive — xem mục [Kéo-thả](#kéo-thả).

- **Cấu trúc đích:** thư mục đã chọn trở thành thư mục con của thư mục Drive đang mở, giữ nguyên thư mục con (kể cả thư mục rỗng); file chọn lẻ vào thẳng thư mục đang mở. Bỏ qua file ẩn (tên bắt đầu bằng `.`), liên kết tượng trưng và file rỗng (Drive không nhận phiên 0 byte); quét tối đa 16 cấp thư mục con.
- **Không tải trùng:** mỗi file được đối chiếu với Drive bằng cùng cơ chế chữ ký `pdSrc` như Smart Upload: đã có đúng phiên bản thì bỏ qua; file do peaDrive tải lên trước đó mà nguồn đã đổi thì ghi đè đúng file cũ; còn lại tạo mới. Khác Smart Upload: chạy **một lần**, mọi định dạng và không bắt file phải "yên" 2 phút (bạn tự chọn file đã xong).
- **Quyền `drive.file` (bản mặc định):** chỉ ghi được vào *Drive của tôi* và thư mục do peaDrive tạo. Nếu thư mục đang mở **không** do peaDrive tạo, app **hỏi** trước rồi mới tải vào `Drive của tôi › peaDrive Uploads › <tên thư mục đang mở>` (thư mục do app tạo; sau đó bạn kéo sang đúng chỗ trên Google Drive nếu muốn). File cùng tên do bạn tự tải lên bằng web không bao giờ bị ghi đè. Bản `full-drive` ghi được vào mọi thư mục nên không hỏi.
- Mỗi file là một tác vụ trong **Hàng đợi** (tạm dừng / huỷ / thử lại như tải xuống). Tác vụ dở dang không được lưu qua lần mở app sau; chạy lại đúng thao tác đó thì file đã lên được bỏ qua.

API: `POST /api/transfer/upload` (body `{ folder_id, paths, use_fallback? }`) → `{ queued, skipped, folders, destination, warnings }`. Nếu đích không ghi được và chưa có `use_fallback`, trả `{ needs_fallback: true, blocked_name, destination }` mà **chưa làm gì**.

## Kéo-thả

Mọi cách kéo-thả đều đi qua đúng luồng của nút **Tải lên** / **Tải xuống** (cùng kiểm tra, cùng hàng đợi, cùng thông báo).

- **Từ File Explorer / Finder vào app:** kéo file và/hoặc thư mục từ ngoài thả vào khung **Google Drive** = tải lên thư mục Drive đang mở. Trong lúc kéo, khung Drive hiện viền nét đứt kèm *số mục* và *thư mục đích*; khi con trỏ vào khung thì viền đậm lên, thẻ chuyển sang màu nhấn (**Thả để tải lên**) — cùng kiểu viền với kéo nội bộ. Nếu Drive chưa nhận được (chưa đăng nhập, đang ở Link Mode, chưa mở thư mục Drive) khung chuyển **đỏ** và nêu lý do. Thả vào khung *Máy của tôi* hoặc vùng khác thì không tải gì và nhắc thả vào khung Drive (tránh tải nhầm dữ liệu lên đám mây). Đang mở hộp thoại thì app không nhận file; đang chuẩn bị một lượt tải lên trước đó thì nhắc chờ chứ không nuốt im.
- **Giữa hai khung:** kéo hàng đã chọn (hoặc một hàng chưa chọn — khi đó chỉ chọn riêng hàng đó) sang khung đối diện: *Máy → Drive* = tải lên, *Drive → Máy* = tải xuống vào thư mục đang mở bên máy. Có "bóng" (tên + số mục) bám con trỏ; **Esc** huỷ; rê dưới 5 px vẫn là bấm chọn bình thường; ổ đĩa / lối tắt ở màn *Máy tính* không kéo được.

**Giới hạn đã biết**

- Chỉ nhận file/thư mục có **đường dẫn thật trên đĩa**. Nội dung "ảo" (file nằm trong `.zip` mở bằng Explorer, tệp đính kèm email kéo thẳng từ ứng dụng thư…) không có đường dẫn nên hệ điều hành không gửi sự kiện nào — hãy lưu ra đĩa trước.
- Thả một **link Google Drive** kéo từ trình duyệt vào khung Drive **không còn tác dụng** (đổi lấy việc nhận được đường dẫn file; lý do kỹ thuật ở [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md#kéo-thả)). Hãy dán link (Ctrl/⌘ + V) hoặc nhập vào ô Link Drive.
- Kéo giữa hai khung dùng chuột hoặc bút; màn hình cảm ứng (vuốt là cuộn danh sách) dùng nút **Tải lên** / **Tải xuống**.
- Windows: nếu chạy peaDrive bằng *Run as administrator* còn File Explorer chạy quyền thường thì Windows (UIPI) không cho thả giữa hai tiến trình — hãy chạy app bằng quyền thường.

**Kiểm tra thủ công (trên cả Windows và macOS)** — giả lập trong `npm test` không thay được bước này vì hệ điều hành mới là bên gửi sự kiện thật:

1. Kéo 1 file từ Explorer/Finder vào cửa sổ: khung Drive hiện viền nét đứt + thẻ gợi ý; rê vào khung Drive thì đổi sang **Thả để tải lên**; thả → file xuất hiện trong **Hàng đợi**.
2. Kéo 1 thư mục có thư mục con; kéo 20+ mục cùng lúc; kéo vào rồi rê ra khỏi cửa sổ hoặc nhấn Esc → viền biến mất.
3. Thả vào khung *Máy của tôi* / thanh công cụ → không tải gì, có nhắc thả vào khung Drive.
4. Kéo nội bộ hai chiều, thử Esc và nhả trong cùng khung; chọn nhiều hàng rồi kéo một trong số đó.
5. Màn hình có tỷ lệ > 100 % (Windows) hoặc Retina (macOS), và kéo cửa sổ giữa hai màn hình khác tỷ lệ: viền phải hiện đúng khung đang nằm dưới con trỏ.
6. Windows: file có đường dẫn dài hơn 260 ký tự (cần `wry` ≥ 0.57.2, xem dưới).

Nếu viền hiện sai khung (thường do toạ độ native đổi đơn vị sau khi nâng Tauri/wry): mở DevTools (`cargo tauri dev` → chuột phải → *Inspect*), chạy `localStorage.setItem('pd-drag-debug', '1')` rồi kéo file vào — một **chấm đỏ** nằm đúng điểm mà app hiểu là con trỏ và console in toạ độ (`localStorage.removeItem('pd-drag-debug')` để tắt).

**Phiên bản `wry`.** `Cargo.lock` ghim `wry 0.57.4` (trước là `0.57.0`) và **không nên hạ xuống dưới `0.57.2`**: bản `0.57.0` có lỗi ở chính đường nhận file kéo vào — macOS có thể thoát đột ngột (panic) khi nguồn kéo không cung cấp `NSFilenamesPboardType` đọc được (sửa ở `0.57.1`); Windows từ chối đường dẫn ≥ 260 ký tự và có thể phát `drop` rỗng sau một lần kéo bị từ chối (sửa ở `0.57.2`); `0.57.4` thôi rò rỉ drop target khi đóng webview. Các bản `0.57.1`–`0.57.4` chỉ sửa lỗi (kèm vài bổ sung riêng cho Android), không đổi API desktop; `tauri-runtime-wry 2.12` vẫn dùng được (`^0.57`) và `rust-version` vẫn là 1.85. `Cargo.lock` thêm 16 mục (`dom_query 0.30` và cây phụ thuộc của nó) nhưng đó là phụ thuộc **chỉ dành cho Android** của `wry` — không được biên dịch vào bản Windows/macOS.

## Smart Upload (tải lên tự động file đang render)

Chọn một (hoặc nhiều) thư mục bên khung **Máy của tôi**, mở thư mục Drive đích bên khung Google Drive, bấm **Smart Upload** → chọn định dạng (Video: MP4, MOV, MXF, AVI; Ảnh: ARW, CR2, CR3, NEF, DNG, JPG/JPEG, PNG — tick sẵn — và ô nhập thêm đuôi file tuỳ ý) → **Bắt đầu tải lên**. Nút chỉ bấm được khi đang chọn ít nhất một thư mục. Mỗi thư mục có một worker nền ở backend (`engine/smart.rs`) quét thư mục (cả thư mục con) mỗi 10 giây và tự tải lên file mới do DaVinci Resolve, Capture One… xuất ra.

- **Luật bắt buộc — không tải file đang render dở:** chỉ đưa vào hàng đợi file có `Modified Time` cách giờ hệ thống **ít nhất 2 phút** (`SMART_MIN_AGE`). Điều kiện này được kiểm tra lại lần nữa ngay lúc bắt đầu gửi (tác vụ có thể chờ lâu trong hàng đợi), và nếu file bị ghi tiếp giữa chừng thì việc gửi dừng lại. File bị ghi lại phải "yên" đủ 2 phút một lần nữa. File rỗng hoặc đang bị phần mềm khác khoá độc quyền cũng được chờ.
- **Đích:** `<thư mục Drive đang mở>/<tên thư mục nguồn>/<thư mục con…>/<file>`; thư mục còn thiếu được tạo tự động. Hộp thoại hiện sẵn đường dẫn đích.
- **Không tải trùng:** trước khi xếp hàng, worker đối chiếu với Drive. Chưa có → tạo mới. Đã có đúng phiên bản này (chữ ký `dung lượng:ngày sửa` ghi trong `appProperties.pdSrc`), hoặc file tải tay cùng tên và cùng dung lượng → bỏ qua. Có bản cũ của chính file này → **ghi đè** (giữ link; Drive giữ lịch sử phiên bản), nên render lại cùng tên không sinh bản trùng. Bước đối chiếu này được làm hai lần — lúc quét (để không xếp hàng file đã có) và lại ngay lúc tác vụ bắt đầu gửi — nên dù file bị ghi lại giữa chừng hay tác vụ lỗi được xếp hàng lại cũng không thể sinh bản trùng; file đã có đúng phiên bản hiện là dòng *Đã có sẵn* trong hàng đợi.
- **Tải lên:** phiên *resumable* của Drive, chunk theo cài đặt Chunk nhưng tối đa 32 MiB, tiếp tục được sau mất mạng / tạm dừng / lỗi 5xx. Tác vụ hiện trong **Hàng đợi** (cột Thao tác = Tải lên) và tạm dừng / huỷ / thử lại như tải xuống; tác vụ lỗi tự xếp hàng lại sau 5 phút. "Tạm dừng tất cả" cũng dừng quét.
- **Quản lý:** khi có thư mục đang được theo dõi, thanh Hàng đợi hiện nút ⚡ kèm số thư mục → danh sách (đã tải lên / đã có trên Drive / đang chờ ổn định) và nút **Dừng**. Dừng chỉ ngừng theo dõi; file đã vào hàng đợi vẫn tải tiếp.

API: `POST /api/transfer/smart-upload` (body `{ folder_id, paths, extensions }`), `GET /api/transfer/smart-upload`, `POST /api/transfer/smart-upload/stop?id=`; `GET /api/transfer/queue` có thêm trường `smart`.

## Kiểm tra phiên bản (máy chủ của bạn)

Ngay khi app khởi động, backend gọi `GET <API>?app=peadrive&version=<phiên bản app>` (đúng `check_version.php` + `app_config.json` bạn gửi):

- `force_update = true` (thấp hơn `min_required_version`) → **app bị chặn hoàn toàn**: lớp phủ làm mờ toàn bộ app, bên trên là modal không tắt/ẩn được ("Phiên bản ứng dụng của bạn đã cũ. Vui lòng cập nhật lên phiên bản mới nhất để tiếp tục sử dụng." + nút **Cập nhật ngay**). Nút mở **liên kết tải thẳng** `https://www.peamark.com/app-api/download.php?app=peadrive&os=win` bằng trình duyệt mặc định. Việc chặn nằm **ở backend**: mọi lời gọi khác bị từ chối và các tác vụ đang chạy bị tạm dừng, nên không vượt qua được bằng cách bỏ qua giao diện.
- `update_available = true` (thấp hơn `latest_version`) → chỉ hiện thông báo có bản mới như trước, không chặn.
- Không liên lạc được máy chủ / máy chủ trả lỗi → **không chặn** (chỉ chặn khi máy chủ nói rõ phiên bản đã cũ).
- Phiên bản app lấy từ `version` trong `Cargo.toml` (workspace) và `src-tauri/tauri.conf.json` — **hiện đặt `0.0.1`** (giai đoạn đang phát triển, chưa phát hành); cả hai flavor dùng chung một phiên bản. Khi phát hành bản mới nhớ đổi cả hai file (cargo tự cập nhật dòng `peadrive` / `peadrive-core` trong `Cargo.lock` khi build); test `app_version_is_defined_once_and_matches_tauri_conf` báo ngay nếu hai file lệch nhau. **Lưu ý máy chủ:** với `0.0.1`, máy chủ sẽ coi app thấp hơn `latest_version` (hiện thông báo có bản mới) và nếu thấp hơn `min_required_version` thì lớp chặn bắt buộc cập nhật xuất hiện — trong giai đoạn đang phát triển hãy đặt cả hai giá trị này trong `app_config.json` về `0.0.1`; khi phát hành thật thì đặt lại cho khớp bản phát hành (muốn thử với máy chủ khác thì build với `PEADRIVE_VERSION_API`, xem dòng dưới).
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
- Vị trí *Bộ nhớ dùng chung* (Shared Drive) được backend hỗ trợ nhưng đang bị ẩn bằng CSS trong `index.html`.
- **Quyền `drive.file` (bản mặc định)**: peaDrive chỉ sửa, xoá, đổi tên, chia sẻ được mục do chính nó tạo (các mục khác bị làm mờ trong menu chuột phải) và chỉ tải lên được vào *Drive của tôi* hoặc thư mục do peaDrive tạo. Thư mục trùng tên của bạn được giữ nguyên: peaDrive dùng thư mục `<tên> (peaDrive)` bên cạnh. Bản copy dự phòng khi hết quota tải chỉ chạy nếu Drive cho phép copy file nguồn — chưa kiểm chứng bằng tài khoản thật (xem [`docs/GOOGLE_VERIFICATION.md`](docs/GOOGLE_VERIFICATION.md)). Bản `full-drive` không có các giới hạn này.
- Bản copy dự phòng cần dung lượng trống trong Drive của bạn (tài khoản miễn phí 15 GB). Nếu app bị tắt đột ngột khi đang copy, bản tạm nằm trong thư mục `peaDrive Temp` ở My Drive — có thể xoá tay.
- File Google Docs/Sheets/Slides được xuất sang docx/xlsx/pptx qua `files.export` (API giới hạn 10 MB); giao diện hiện đang làm mờ chúng nên không chọn tải được.
- Chưa ký số (code signing/notarization): Windows SmartScreen / macOS Gatekeeper sẽ cảnh báo với bản tự build.
