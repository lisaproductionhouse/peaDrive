//! Kiểm thử đầu-cuối: Manager → Job → worker pool → ring → writer → file, chống lại một Drive giả lập chạy cục bộ.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use md5::{Digest, Md5};
use peadrive_core::auth::{Auth, Endpoints, MemoryStore, StaticToken, TokenSource};
use peadrive_core::config::{OAuthConfig, Settings};
use peadrive_core::drive::{ClientPool, DriveClient};
use peadrive_core::engine::{JobSnapshot, JobStatus, Manager};
use peadrive_core::util::hex;
use sha2::Sha256;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const FILE_ID: &str = "FILEID_1234567890abcdef";
const QUOTA_ID: &str = "QUOTAFILE_1234567890abcd";
const COPY_ID: &str = "COPYID_1234567890abcdefgh";
const SIZE: u64 = 20 * 1024 * 1024 + 12_345;

fn pat(i: u64) -> u8 {
    ((i.wrapping_mul(2_654_435_761) >> 13) as u8) ^ (i as u8)
}

enum Resp {
    Json(u16, String),
    Empty(u16),
    Media { a: u64, b: u64, cut: Option<usize> },
}

struct Req {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

#[derive(Default)]
struct Mock {
    media_calls: AtomicUsize,
    copied: AtomicUsize,
    flaky: AtomicBool,
    quota_blocked: AtomicBool,
    delay_ms: AtomicU64,
    deleted: Mutex<Vec<String>>,
    md5: String,
    pkce_challenge: Mutex<Option<String>>,
    last_q: Mutex<String>,
    last_order: Mutex<String>,
    /// (đường dẫn, giá trị header Authorization) của MỌI request.
    bearers: Mutex<Vec<(String, String)>>,
    /// "<đường dẫn> <giá trị X-Goog-Drive-Resource-Keys>"
    rk_headers: Mutex<Vec<String>>,
    /// bearer → (email, tên) cho `about` (nhận diện tài khoản khi đăng nhập).
    identities: Mutex<HashMap<String, (String, String)>>,
    token_seq: AtomicUsize,
    /// 0 = đã mới nhất, 1 = có bản mới, 2 = BẮT BUỘC cập nhật, 3 = HTTP 500, khác = ok:false
    version_mode: AtomicU8,
    version_query: Mutex<String>,
    patched: Mutex<Vec<(String, String)>>,
    created: Mutex<Vec<String>>,
    shared: Mutex<Vec<String>>,
    /// Chuỗi `scope` mà endpoint token giả trả về (None = không có trường này, như các test cũ).
    token_scope: Mutex<Option<String>>,
    /// true = `files/root` trả 403 (kiểm thử: định vị link trong Drive của tôi là best-effort, không làm hỏng link).
    root_fails: AtomicBool,
}

impl Mock {
    fn new() -> Arc<Self> {
        let mut h = Md5::new();
        let mut off = 0u64;
        while off < SIZE {
            let n = (1u64 << 20).min(SIZE - off);
            h.update((off..off + n).map(pat).collect::<Vec<u8>>());
            off += n;
        }
        Arc::new(Mock { md5: hex(&h.finalize()), ..Default::default() })
    }

    /// Cây giả cho các test định vị link trong "Drive của tôi" (`files/root` → MYROOT): tên, mime, cha, thuộc tính thêm.
    fn tree_meta(&self, id: &str) -> Option<Resp> {
        const FOLDER: &str = "application/vnd.google-apps.folder";
        let err404 = || Some(Resp::Json(404, r#"{"error":{"code":404,"message":"File not found"}}"#.into()));
        let (name, mime, parents, extra) = match id {
            "root" if self.root_fails.load(Ordering::SeqCst) => return Some(Resp::Json(403, r#"{"error":{"code":403,"message":"forbidden"}}"#.into())),
            "root" => ("My Drive", FOLDER, "", ""),
            "MYFOLDER_A_1234567890" => ("Ảnh", FOLDER, r#"["MYROOT_1234567890"]"#, ""),
            "MYFOLDER_B_1234567890" => ("2026", FOLDER, r#"["MYFOLDER_A_1234567890"]"#, ""),
            "MYFILE_1234567890" => ("anh.jpg", "image/jpeg", r#"["MYFOLDER_B_1234567890"]"#, ""),
            "MYROOTFILE_1234567890" => ("ghi-chu.txt", "text/plain", r#"["MYROOT_1234567890"]"#, ""),
            "SHAREDFOLDER_1234567890" => ("Của người khác", FOLDER, "", ""),
            "SHAREDFILE_1234567890" => ("chia-se.pdf", "application/pdf", r#"["OTHERSFOLDER_1234567890"]"#, ""),
            "TEAMFILE_1234567890" => ("nhom.pdf", "application/pdf", r#"["TEAMROOT_1234567890"]"#, r#","driveId":"TEAM1_1234567890""#),
            "TRASHED_1234567890" => ("da-xoa.txt", "text/plain", r#"["MYROOT_1234567890"]"#, r#","trashed":true"#),
            "OTHERSFOLDER_1234567890" => return err404(),
            _ => return None,
        };
        let real = if id == "root" { "MYROOT_1234567890" } else { id };
        let parents = if parents.is_empty() { String::new() } else { format!(r#","parents":{parents}"#) };
        Some(Resp::Json(
            200,
            format!(r#"{{"id":"{real}","name":"{name}","mimeType":"{mime}"{parents}{extra},"modifiedTime":"2026-01-01T00:00:00Z"}}"#),
        ))
    }

    fn meta(&self, id: &str, rk: Option<&str>) -> Resp {
        if let Some(r) = self.tree_meta(id) {
            return r;
        }
        let rk_json = rk.map(|k| format!(r#","resourceKey":"{k}""#)).unwrap_or_default();
        // File Google gốc. Drive thật vẫn trả `size` (dung lượng lưu trữ) cho Docs/Sheets/Slides, KHÁC dung lượng file xuất ra.
        for (prefix, kind) in [("GDOC", "document"), ("GSHEET", "spreadsheet"), ("GSLIDE", "presentation"), ("GDRAW", "drawing")] {
            if id.starts_with(prefix) {
                return Resp::Json(
                    200,
                    format!(r#"{{"id":"{id}","name":"{id}","mimeType":"application/vnd.google-apps.{kind}","size":"1024","modifiedTime":"2026-01-01T00:00:00Z"}}"#),
                );
            }
        }
        if id.starts_with("LINKFOLDER") {
            return Resp::Json(
                200,
                format!(
                    r#"{{"id":"{id}","name":"Thư mục chia sẻ","mimeType":"application/vnd.google-apps.folder","modifiedTime":"2026-01-01T00:00:00Z","webViewLink":"https://drive.google.com/drive/folders/{id}"{rk_json}}}"#
                ),
            );
        }
        Resp::Json(
            200,
            format!(
                r#"{{"id":"{id}","name":"big.bin","mimeType":"application/octet-stream","size":"{SIZE}","md5Checksum":"{}","modifiedTime":"2026-01-01T00:00:00Z","webViewLink":"https://drive.google.com/file/d/{id}/view","capabilities":{{"canDownload":true}}{rk_json}}}"#,
                self.md5
            ),
        )
    }

    fn route(&self, r: &Req) -> Resp {
        let seg: Vec<&str> = r.path.trim_start_matches('/').split('/').collect();
        match (r.method.as_str(), seg.as_slice()) {
            ("GET", ["files", id]) if r.query.get("alt").map(String::as_str) == Some("media") => self.media(id, r),
            ("GET", ["files", id, "export"]) => {
                if id.ends_with("HUGE") {
                    return Resp::Json(403, r#"{"error":{"code":403,"message":"This file is too large to be exported.","errors":[{"reason":"exportSizeLimitExceeded"}]}}"#.into());
                }
                Resp::Json(200, "x".repeat(EXPORTED))
            }
            ("GET", ["files", id]) => {
                let rk = r.headers.get("x-goog-drive-resource-keys").and_then(|v| v.split_once('/')).map(|(_, k)| k.to_string());
                self.meta(id, rk.as_deref())
            }
            ("GET", ["files"]) => {
                let q = r.query.get("q").cloned().unwrap_or_default();
                *self.last_q.lock().unwrap() = q.clone();
                *self.last_order.lock().unwrap() = r.query.get("orderBy").cloned().unwrap_or_default();
                if q.contains("peaDrive Temp") {
                    return Resp::Json(200, r#"{"files":[]}"#.into());
                }
                Resp::Json(
                    200,
                    r#"{"files":[
                      {"id":"FOLDER1_1234567890","name":"Tài liệu","mimeType":"application/vnd.google-apps.folder","modifiedTime":"2026-01-02T03:04:05Z","ownedByMe":true,"owners":[{"displayName":"Tôi","emailAddress":"me@example.com"}]},
                      {"id":"FILEID_1234567890abcdef","name":"big.bin","mimeType":"application/octet-stream","size":"21000000","modifiedTime":"2026-01-03T00:00:00Z","webViewLink":"https://drive.google.com/file/d/FILEID_1234567890abcdef/view","capabilities":{"canDownload":true},"ownedByMe":true,"owners":[{"displayName":"Tôi","emailAddress":"me@example.com"}]},
                      {"id":"DOC1_1234567890","name":"Báo cáo","mimeType":"application/vnd.google-apps.document","modifiedTime":"2026-01-04T00:00:00Z","ownedByMe":false,"owners":[{"displayName":"Lan Anh","emailAddress":"lan.anh@example.com"}]},
                      {"id":"SHORT1_1234567890","name":"lối tắt","mimeType":"application/vnd.google-apps.shortcut","shortcutDetails":{"targetId":"TARGETFOLDER_1234567890","targetMimeType":"application/vnd.google-apps.folder"}},
                      {"id":"NODL_1234567890","name":"khoá.zip","mimeType":"application/zip","size":"10","capabilities":{"canDownload":false},"ownedByMe":false,"owners":[{"emailAddress":"dung@example.com"}]}
                    ]}"#
                        .into(),
                )
            }
            ("GET", ["drives"]) => Resp::Json(200, r#"{"drives":[{"id":"DRIVE1_1234567890","name":"Nhóm A"}]}"#.into()),
            ("POST", ["files"]) => {
                let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
                let name = v["name"].as_str().unwrap_or("").to_string();
                self.created.lock().unwrap().push(format!("{name}|{}|{}", v["parents"][0].as_str().unwrap_or(""), v["mimeType"].as_str().unwrap_or("")));
                Resp::Json(200, format!(r#"{{"id":"NEWFOLDER_1234567890","name":{}}}"#, serde_json::Value::String(name)))
            }
            ("PATCH", ["files", id]) => {
                self.patched.lock().unwrap().push((id.to_string(), String::from_utf8_lossy(&r.body).into_owned()));
                Resp::Json(200, format!(r#"{{"id":"{id}"}}"#))
            }
            ("POST", ["files", id, "permissions"]) => {
                self.shared.lock().unwrap().push(format!("{id}|{}", String::from_utf8_lossy(&r.body)));
                Resp::Json(200, r#"{"id":"perm1"}"#.into())
            }
            ("POST", ["files", _, "copy"]) => {
                self.copied.fetch_add(1, Ordering::SeqCst);
                self.meta(COPY_ID, None)
            }
            ("DELETE", ["files", id]) => {
                self.deleted.lock().unwrap().push(id.to_string());
                Resp::Empty(204)
            }
            ("GET", ["about"]) => {
                let bearer = r.headers.get("authorization").and_then(|h| h.strip_prefix("Bearer ")).unwrap_or("").to_string();
                let (email, name) = self.identities.lock().unwrap().get(&bearer).cloned().unwrap_or(("me@example.com".into(), "Me".into()));
                Resp::Json(
                    200,
                    format!(r#"{{"user":{{"emailAddress":"{email}","displayName":"{name}"}},"storageQuota":{{"limit":"16106127360","usage":"1000"}}}}"#),
                )
            }
            ("GET", ["app-api", "check_version.php"]) => self.version(r),
            ("POST", ["token"]) => self.token(r),
            _ => Resp::Json(404, r#"{"error":{"code":404,"message":"not found","errors":[{"reason":"notFound"}]}}"#.into()),
        }
    }

    /// Giả lập `check_version.php` của máy chủ thật.
    fn version(&self, r: &Req) -> Resp {
        *self.version_query.lock().unwrap() =
            format!("app={}&version={}", r.query.get("app").cloned().unwrap_or_default(), r.query.get("version").cloned().unwrap_or_default());
        let tpl = |latest: &str, min: &str, force: bool, update: bool, status: &str| {
            format!(
                r#"{{"ok":true,"app":"peadrive","current_version":"1.0.5","latest_version":"{latest}","min_required_version":"{min}","valid":{},"force_update":{force},"update_available":{update},"status":"{status}"}}"#,
                !force
            )
        };
        match self.version_mode.load(Ordering::SeqCst) {
            0 => Resp::Json(200, tpl("1.0.5", "1.0.0", false, false, "up_to_date")),
            1 => Resp::Json(200, tpl("1.0.9", "1.0.0", false, true, "update_available")),
            2 => Resp::Json(200, tpl("1.0.9", "1.0.9", true, true, "force_update")),
            3 => Resp::Json(500, "<html>lỗi máy chủ</html>".into()),
            _ => Resp::Json(404, r#"{"ok":false,"error":"unknown_app"}"#.into()),
        }
    }

    fn media(&self, id: &str, r: &Req) -> Resp {
        if id == QUOTA_ID && self.quota_blocked.load(Ordering::SeqCst) {
            return Resp::Json(
                403,
                r#"{"error":{"code":403,"message":"The download quota for this file has been exceeded.","errors":[{"reason":"downloadQuotaExceeded"}]}}"#
                    .into(),
            );
        }
        let (a, b) = r
            .headers
            .get("range")
            .and_then(|v| v.strip_prefix("bytes="))
            .and_then(|v| v.split_once('-'))
            .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            .unwrap_or((0, SIZE - 1));
        let n = self.media_calls.fetch_add(1, Ordering::SeqCst) + 1;
        if self.flaky.load(Ordering::SeqCst) {
            if n % 11 == 0 {
                return Resp::Json(
                    403,
                    r#"{"error":{"code":403,"message":"rate","errors":[{"reason":"userRateLimitExceeded"}]}}"#.into(),
                );
            }
            if n % 7 == 0 {
                return Resp::Media { a, b, cut: Some(((b - a + 1) / 2) as usize) };
            }
        }
        Resp::Media { a, b, cut: None }
    }

    /// Kiểm tra PKCE thật sự: sha256(code_verifier) phải khớp code_challenge đã gửi lên URL đăng nhập.
    fn token(&self, r: &Req) -> Resp {
        let form: HashMap<String, String> = url::form_urlencoded::parse(&r.body).into_owned().collect();
        let challenge = self.pkce_challenge.lock().unwrap().clone().unwrap_or_default();
        let verifier = form.get("code_verifier").cloned().unwrap_or_default();
        let ok = form.get("code").map(String::as_str) == Some("CODE123")
            && form.get("client_id").map(String::as_str) == Some("cid")
            && URL_SAFE_NO_PAD.encode(<Sha256 as Digest>::digest(verifier.as_bytes())) == challenge;
        if ok {
            let n = self.token_seq.fetch_add(1, Ordering::SeqCst) + 1;
            let scope = match self.token_scope.lock().unwrap().clone() {
                Some(s) => format!(r#","scope":{}"#, serde_json::Value::String(s)),
                None => String::new(),
            };
            Resp::Json(200, format!(r#"{{"access_token":"ACCESS_{n}","expires_in":3600,"refresh_token":"REFRESH_{n}"{scope}}}"#))
        } else {
            Resp::Json(400, r#"{"error":"invalid_grant","error_description":"bad verifier"}"#.into())
        }
    }
}

async fn read_req(sock: &mut TcpStream) -> Option<Req> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let head_end = loop {
        let n = sock.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let url = url::Url::parse(&format!("http://x{}", first.next()?)).ok()?;
    let headers: HashMap<String, String> =
        lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string())).collect();
    let clen: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    while buf.len() < head_end + clen {
        let n = sock.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    Some(Req {
        method,
        path: url.path().to_string(),
        query: url.query_pairs().into_owned().collect(),
        headers,
        body: buf[head_end..head_end + clen].to_vec(),
    })
}

async fn serve(mock: Arc<Mock>, mut sock: TcpStream) {
    let Some(req) = read_req(&mut sock).await else { return };
    if let Some(a) = req.headers.get("authorization") {
        mock.bearers.lock().unwrap().push((req.path.clone(), a.clone()));
    }
    if let Some(k) = req.headers.get("x-goog-drive-resource-keys") {
        mock.rk_headers.lock().unwrap().push(format!("{} {k}", req.path));
    }
    let delay = mock.delay_ms.load(Ordering::SeqCst);
    if delay > 0 && (req.query.get("alt").is_some() || req.path.ends_with("/export")) {
        tokio::time::sleep(Duration::from_millis(delay)).await;
    }
    match mock.route(&req) {
        Resp::Json(code, body) => {
            let head = format!(
                "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(body.as_bytes()).await;
        }
        Resp::Empty(code) => {
            let _ = sock.write_all(format!("HTTP/1.1 {code} X\r\nConnection: close\r\n\r\n").as_bytes()).await;
        }
        Resp::Media { a, b, cut } => {
            let body: Vec<u8> = (a..=b).map(pat).collect();
            let head = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nContent-Range: bytes {a}-{b}/{SIZE}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = sock.write_all(head.as_bytes()).await;
            let send = cut.unwrap_or(body.len());
            let _ = sock.write_all(&body[..send]).await;
        }
    }
    let _ = sock.shutdown().await;
}

async fn start(mock: Arc<Mock>) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else { return };
            tokio::spawn(serve(mock.clone(), sock));
        }
    });
    port
}

fn settings() -> Settings {
    Settings { workers: 4, chunk_mib: 1, file_ring_mib: 8, parallel_files: 2, max_retries: 6, verify_md5: true, ..Settings::default() }
}

fn manager(port: u16, data: &Path, s: Settings) -> Manager {
    let tokens: Arc<dyn TokenSource> = Arc::new(StaticToken("test-token".into()));
    let client = DriveClient::with_base(tokens, format!("http://127.0.0.1:{port}")).unwrap();
    Manager::new(ClientPool::fixed("test", client), data.to_path_buf(), s)
}

async fn wait_for(mgr: &Manager, id: u64, want: JobStatus) -> JobSnapshot {
    let t0 = Instant::now();
    loop {
        let s = mgr.list().into_iter().find(|j| j.id == id).expect("job tồn tại");
        if s.status == want {
            return s;
        }
        if matches!(s.status, JobStatus::Failed | JobStatus::Cancelled) {
            panic!("job kết thúc sai: {:?} {:?}", s.status, s.error);
        }
        assert!(t0.elapsed() < Duration::from_secs(120), "quá thời gian chờ {want:?}; hiện tại: {s:?}");
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}

fn verify_file(path: &Path) {
    let mut f = File::open(path).unwrap();
    let mut buf = vec![0u8; 1 << 20];
    let mut off = 0u64;
    loop {
        let n = f.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        for (i, b) in buf[..n].iter().enumerate() {
            assert_eq!(*b, pat(off + i as u64), "sai byte tại offset {}", off + i as u64);
        }
        off += n as u64;
    }
    assert_eq!(off, SIZE, "sai kích thước file");
}

fn no_leftovers(dir: &Path) {
    let names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(!names.iter().any(|n| n.ends_with(".part") || n.ends_with(".peadrive")), "còn file tạm: {names:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn downloads_with_parallel_chunks_and_verifies_md5() {
    let mock = Mock::new();
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let mgr = manager(port, &dir.path().join("data"), settings());

    let r = mgr.enqueue(&[FILE_ID.to_string()], dir.path()).await.unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let id = r.jobs[0].id;
    let done = wait_for(&mgr, id, JobStatus::Completed).await;

    verify_file(&dir.path().join("big.bin"));
    no_leftovers(dir.path());
    assert_eq!(done.written, SIZE);
    assert_eq!(done.chunks_total, 21, "20 MiB + 12345 B với chunk 1 MiB = 21 chunk");
    assert_eq!(mock.media_calls.load(Ordering::SeqCst), 21, "mỗi chunk đúng một request Range khi mạng ổn");

    // Tải lại: file đã có cùng dung lượng → Skipped, không gọi thêm media.
    let again = mgr.enqueue(&[FILE_ID.to_string()], dir.path()).await.unwrap();
    assert_eq!(again.jobs[0].status, JobStatus::Skipped);
    assert_eq!(mock.media_calls.load(Ordering::SeqCst), 21);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn survives_mid_stream_disconnects_and_rate_limits() {
    let mock = Mock::new();
    mock.flaky.store(true, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let mgr = manager(port, &dir.path().join("data"), settings());

    let r = mgr.enqueue(&[FILE_ID.to_string()], dir.path()).await.unwrap();
    let done = wait_for(&mgr, r.jobs[0].id, JobStatus::Completed).await;

    verify_file(&dir.path().join("big.bin"));
    no_leftovers(dir.path());
    assert!(mock.media_calls.load(Ordering::SeqCst) > 21, "phải có thử lại sau khi ngắt kết nối / rate limit");
    assert!(done.rate_limited > 0, "phải ghi nhận rate limit");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn quota_exceeded_falls_back_to_personal_copy_and_cleans_up() {
    let mock = Mock::new();
    mock.quota_blocked.store(true, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let mgr = manager(port, &dir.path().join("data"), settings());

    let r = mgr.enqueue(&[QUOTA_ID.to_string()], dir.path()).await.unwrap();
    wait_for(&mgr, r.jobs[0].id, JobStatus::Completed).await;

    verify_file(&dir.path().join("big.bin"));
    no_leftovers(dir.path());
    assert_eq!(mock.copied.load(Ordering::SeqCst), 1);
    assert_eq!(mock.deleted.lock().unwrap().as_slice(), [COPY_ID], "bản copy tạm phải bị xoá sau khi tải xong");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn quota_exceeded_without_fallback_fails_cleanly() {
    let mock = Mock::new();
    mock.quota_blocked.store(true, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let mgr = manager(port, &dir.path().join("data"), Settings { copy_fallback: false, ..settings() });

    let r = mgr.enqueue(&[QUOTA_ID.to_string()], dir.path()).await.unwrap();
    let id = r.jobs[0].id;
    let t0 = Instant::now();
    let snap = loop {
        let s = mgr.list().into_iter().find(|j| j.id == id).unwrap();
        if s.status == JobStatus::Failed {
            break s;
        }
        assert!(t0.elapsed() < Duration::from_secs(30), "kỳ vọng Failed, hiện tại {:?}", s.status);
        tokio::time::sleep(Duration::from_millis(40)).await;
    };
    assert!(snap.error.unwrap().contains("downloadQuotaExceeded"));
    assert_eq!(mock.copied.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_resume_and_restore_after_restart() {
    let mock = Mock::new();
    mock.delay_ms.store(250, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let mgr = manager(port, &data, settings());

    let r = mgr.enqueue(&[FILE_ID.to_string()], dir.path()).await.unwrap();
    let id = r.jobs[0].id;
    tokio::time::sleep(Duration::from_millis(700)).await;
    mgr.pause(id);
    wait_for(&mgr, id, JobStatus::Paused).await;
    let served_before = mock.media_calls.load(Ordering::SeqCst);
    assert!(dir.path().join("big.bin.part").exists() && dir.path().join("big.bin.peadrive").exists());

    // Mô phỏng tắt/mở lại app: Manager mới đọc jobs.json, job ở trạng thái Paused.
    mgr.shutdown().await;
    drop(mgr);
    mock.delay_ms.store(0, Ordering::SeqCst);
    let mgr2 = manager(port, &data, settings());
    let restored = mgr2.list();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].status, JobStatus::Paused);
    assert!(restored[0].note.as_deref().unwrap_or("").contains("Khôi phục"));

    mgr2.resume(restored[0].id);
    wait_for(&mgr2, restored[0].id, JobStatus::Completed).await;
    verify_file(&dir.path().join("big.bin"));
    no_leftovers(dir.path());
    let total = mock.media_calls.load(Ordering::SeqCst);
    assert!(total < served_before + 21, "resume không được tải lại các chunk đã xong ({served_before} → {total})");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancel_removes_partial_files() {
    let mock = Mock::new();
    mock.delay_ms.store(300, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let mgr = manager(port, &dir.path().join("data"), settings());

    let r = mgr.enqueue(&[FILE_ID.to_string()], dir.path()).await.unwrap();
    let id = r.jobs[0].id;
    tokio::time::sleep(Duration::from_millis(500)).await;
    mgr.cancel(id);
    let t0 = Instant::now();
    loop {
        if mgr.list()[0].status == JobStatus::Cancelled {
            break;
        }
        assert!(t0.elapsed() < Duration::from_secs(20));
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!dir.path().join("big.bin").exists());
    no_leftovers(dir.path());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn oauth_pkce_flow_against_mock_token_endpoint() {
    let mock = Mock::new();
    let port = start(mock.clone()).await;
    let cfg = OAuthConfig { client_id: "cid".into(), client_secret: "sec".into(), ..OAuthConfig::default() };
    let eps = Endpoints {
        auth: format!("http://127.0.0.1:{port}/auth"),
        token: format!("http://127.0.0.1:{port}/token"),
        revoke: format!("http://127.0.0.1:{port}/revoke"),
        about: format!("http://127.0.0.1:{port}/about"),
    };
    let auth = Auth::with_endpoints(cfg, Arc::new(MemoryStore::default()), eps).unwrap();
    assert!(!auth.is_signed_in().await);

    let m2 = mock.clone();
    auth.sign_in(move |url| {
        // "Trình duyệt": đọc URL đăng nhập rồi redirect về loopback kèm code.
        let u = url::Url::parse(url).unwrap();
        let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["response_type"], "code");
        assert_eq!(q["access_type"], "offline");
        assert_eq!(q["prompt"], "select_account consent", "luôn hiện hộp chọn tài khoản để chuyển/thêm tài khoản");
        // Hai bản build xin hai bộ scope khác nhau (cờ `full-drive`); mỗi bản bị khoá ĐÚNG bộ scope của mình.
        let (expected_scope, why) = if cfg!(feature = "full-drive") {
            ("https://www.googleapis.com/auth/drive", "bản `full-drive` chỉ xin đúng scope `drive` (phải khớp consent screen của project cá nhân)")
        } else {
            (
                "https://www.googleapis.com/auth/drive.readonly https://www.googleapis.com/auth/drive.file",
                "chỉ xin đúng hai scope này (phải khớp consent screen); tuyệt đối không xin `drive` toàn quyền",
            )
        };
        assert_eq!(q["scope"], expected_scope, "{why}");
        assert!(q["redirect_uri"].starts_with("http://127.0.0.1:"));
        *m2.pkce_challenge.lock().unwrap() = Some(q["code_challenge"].clone());
        let (redirect, state) = (q["redirect_uri"].clone(), q["state"].clone());
        tokio::spawn(async move {
            let port: u16 = redirect.rsplit(':').next().unwrap().parse().unwrap();
            let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            s.write_all(format!("GET /?code=CODE123&state={state} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.unwrap();
            let mut sink = Vec::new();
            let _ = s.read_to_end(&mut sink).await;
        });
        Ok(())
    })
    .await
    .expect("đăng nhập PKCE phải thành công");

    assert!(auth.is_signed_in().await);
    assert_eq!(auth.active().await.unwrap().email, "me@example.com", "danh tính lấy từ Drive about");
    assert_eq!(auth.token_for("me@example.com").await.unwrap(), "ACCESS_1");
}

use peadrive_core::auth::Grants;
use peadrive_core::config::{SCOPE_DRIVE_FILE, SCOPE_DRIVE_READONLY};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_in_records_granted_scopes_and_rejects_a_missing_read_scope() {
    let mock = Mock::new();
    let port = start(mock.clone()).await;
    let cfg = OAuthConfig { client_id: "cid".into(), client_secret: "sec".into(), ..OAuthConfig::default() };
    let eps = Endpoints {
        auth: format!("http://127.0.0.1:{port}/auth"),
        token: format!("http://127.0.0.1:{port}/token"),
        revoke: format!("http://127.0.0.1:{port}/revoke"),
        about: format!("http://127.0.0.1:{port}/about"),
    };
    let auth = Auth::with_endpoints(cfg, Arc::new(MemoryStore::default()), eps).unwrap();

    // Người dùng bỏ tick "xem và tải file" ở màn hình đồng ý: chỉ còn drive.file → từ chối, không lưu tài khoản nào.
    *mock.token_scope.lock().unwrap() = Some(SCOPE_DRIVE_FILE.to_string());
    let err = auth.sign_in(fake_browser(mock.clone())).await.expect_err("thiếu quyền đọc phải bị từ chối");
    assert!(err.to_string().contains("Xem và tải xuống"), "{err}");
    assert!(!auth.is_signed_in().await, "không được lưu tài khoản khi thiếu quyền đọc");

    // Cấp đủ hai scope → đăng nhập được; quyền: đọc mọi file, chỉ ghi file do app tạo.
    *mock.token_scope.lock().unwrap() = Some(format!("{SCOPE_DRIVE_READONLY} {SCOPE_DRIVE_FILE}"));
    let info = auth.sign_in(fake_browser(mock.clone())).await.expect("đủ quyền thì đăng nhập được");
    assert_eq!(auth.grants_for(&info.id).await, Grants { read_all: true, write_own: true, write_all: false });

    // Token response không có `scope` (như Mock cũ): coi như đã cấp đúng những gì app xin (tuỳ bản build).
    *mock.token_scope.lock().unwrap() = None;
    let again = auth.sign_in(fake_browser(mock.clone())).await.unwrap();
    let requested = if cfg!(feature = "full-drive") { Grants::FULL } else { Grants { read_all: true, write_own: true, write_all: false } };
    assert_eq!(auth.grants_for(&again.id).await, requested);
}

// ───────────────────────── Giao diện ↔ Service ─────────────────────────

use peadrive_core::auth::{AccountInfo, Tokens};
use peadrive_core::backend::Backend;
use peadrive_core::engine::QueueItem;
use peadrive_core::service::{DownloadRequest, Location, Readiness, Service, ServiceConfig, ServiceError, SessionAction, SwitchOutcome};
use std::path::PathBuf;

struct Harness {
    api: Arc<Service>,
    auth: Arc<Auth>,
    mock: Arc<Mock>,
    dir: tempfile::TempDir,
    opened: Arc<Mutex<Vec<String>>>,
    revealed: Arc<Mutex<Vec<PathBuf>>>,
}

const UPDATE_URL: &str = "https://www.peamark.com/app-api/download.php?app=peadrive&os=win";

fn tokens(access: &str) -> Tokens {
    Tokens { access_token: access.into(), refresh_token: Some(format!("refresh-{access}")), expires_at: peadrive_core::util::now_unix() + 3600, scope: None }
}

fn account(email: &str, name: &str) -> AccountInfo {
    AccountInfo { id: email.to_lowercase(), email: email.into(), name: name.into() }
}

async fn harness(configured: bool, signed_in: bool) -> Harness {
    let mock = Mock::new();
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let base = format!("http://127.0.0.1:{port}");
    let data = dir.path().join("data");
    let oauth = if configured { OAuthConfig { client_id: "cid".into(), client_secret: "sec".into(), ..Default::default() } } else { OAuthConfig::default() };
    let eps = Endpoints { auth: format!("{base}/auth"), token: format!("{base}/token"), revoke: format!("{base}/revoke"), about: format!("{base}/about") };
    let auth = Auth::open(oauth, Arc::new(MemoryStore::default()), Some(data.join("accounts.json")), eps).unwrap();
    if signed_in {
        auth.import_session(account("me@example.com", "Me"), tokens("tok-A")).await.unwrap();
    }
    let pool = ClientPool::with_base(auth.clone(), base.clone());
    let manager = Manager::new(pool.clone(), data.clone(), settings());
    let downloads = dir.path().join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let (opened, revealed) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (o2, r2) = (opened.clone(), revealed.clone());
    let api = Service::new(
        auth.clone(),
        pool,
        manager,
        ServiceConfig {
            data_dir: data,
            default_dir: downloads.clone(),
            places: vec![("Downloads".into(), downloads)],
            version: "9.9.9".into(),
            opener: Arc::new(move |u| {
                o2.lock().unwrap().push(u.to_string());
                Ok(())
            }),
            reveal: Arc::new(move |p| {
                r2.lock().unwrap().push(p.to_path_buf());
                Ok(())
            }),
            version_api: format!("{base}/app-api/check_version.php"),
            app_slug: "peadrive".into(),
            update_url: UPDATE_URL.into(),
        },
    )
    .unwrap();
    Harness { api, auth, mock, dir, opened, revealed }
}

async fn queue_item_when(api: &Service, status: &str) -> QueueItem {
    let t0 = Instant::now();
    loop {
        let q = api.queue().await.unwrap().queue;
        if let Some(it) = q.items.iter().find(|i| i.status == status) {
            return it.clone();
        }
        assert!(t0.elapsed() < Duration::from_secs(90), "chờ trạng thái {status}; hiện tại {q:?}");
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}

fn one(id: &str) -> [DownloadRequest; 1] {
    [DownloadRequest { id: id.into(), resource_key: None }]
}

async fn opened_url(h: &Harness) -> String {
    let t0 = Instant::now();
    loop {
        if let Some(u) = h.opened.lock().unwrap().last().cloned() {
            return u;
        }
        assert!(t0.elapsed() < Duration::from_secs(10), "login không mở trình duyệt");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn service_contract() {
    let h = harness(true, true).await;
    let api = &h.api;

    // —— tài khoản ——
    let st = api.status().await.unwrap();
    assert_eq!((st.version.as_str(), st.connected()), ("9.9.9", true));
    assert_eq!(st.account().unwrap().email, "me@example.com");
    let a = api.about().await.unwrap();
    assert_eq!((a.email.as_str(), a.display_name.as_str(), a.storage_usage, a.storage_limit), ("me@example.com", "Me", 1000, Some(16_106_127_360)));

    // —— duyệt Drive ——
    let items = api.list_drive(Location::My, "root", None).await.unwrap();
    assert_eq!(items.len(), 5);
    assert!(h.mock.last_q.lock().unwrap().contains("'root' in parents"));
    assert_eq!((items[0].name.as_str(), items[0].is_dir), ("Tài liệu", true));
    assert_eq!((items[1].size, items[1].can_download), (21_000_000, true));
    assert!(items[1].web_view_link.as_deref().unwrap().starts_with("https://drive.google.com/"));
    assert!(items[2].is_google_doc && items[2].downloadable(), "file Google Docs giờ chọn tải được");
    assert_eq!((items[3].id.as_str(), items[3].is_dir), ("TARGETFOLDER_1234567890", true), "shortcut phải trỏ tới đích");
    assert!(!items[4].can_download && !items[4].downloadable());
    // Drive giả không báo isAppAuthorized ⇒ coi là sửa được; riêng shortcut (mục 3) thì không: thao tác sẽ rơi vào file đích
    // không do app tạo. Bản `full-drive` (toàn quyền) sửa được mọi mục, kể cả shortcut.
    let can: Vec<bool> = items.iter().map(|i| i.can_modify).collect();
    assert_eq!(can, vec![true, true, true, cfg!(feature = "full-drive"), true]);
    api.list_drive(Location::Shared, "", None).await.unwrap();
    assert!(h.mock.last_q.lock().unwrap().contains("sharedWithMe = true"));
    let team = api.list_drive(Location::SharedDrives, "root", None).await.unwrap();
    assert_eq!((team[0].name.as_str(), team[0].is_dir), ("Nhóm A", true));
    assert!(api.list_drive(Location::My, "../etc", None).await.is_err(), "ID lạ phải bị chặn");

    // Các vị trí ở thanh bên: Có gắn dấu sao / Thùng rác / Bộ nhớ.
    for (loc, needle, order) in [(Location::Starred, "starred = true", ""), (Location::Trash, "trashed = true", "modifiedTime desc"), (Location::Storage, "'me' in owners", "quotaBytesUsed desc")] {
        api.list_drive(loc, "root", None).await.unwrap();
        assert!(h.mock.last_q.lock().unwrap().contains(needle), "{loc:?}: q = {}", h.mock.last_q.lock().unwrap());
        assert_eq!(*h.mock.last_order.lock().unwrap(), order, "{loc:?}");
    }
    assert!(h.mock.last_q.lock().unwrap().contains("mimeType != 'application/vnd.google-apps.folder'"), "Bộ nhớ chỉ liệt kê file");
    api.list_drive(Location::Trash, "SOMEFOLDER_123456", None).await.unwrap();
    assert_eq!(*h.mock.last_q.lock().unwrap(), "'SOMEFOLDER_123456' in parents", "trong Thùng rác không được lọc trashed = false");

    // —— thao tác trên Drive ——
    let m = api.mkdir(" Mới ", "root").await.unwrap();
    assert_eq!(m.id, "NEWFOLDER_1234567890");
    assert!(h.mock.created.lock().unwrap().iter().any(|c| c == "Mới|root|application/vnd.google-apps.folder"), "tên được cắt khoảng trắng");
    assert_eq!(api.mkdir("  ", "root").await.unwrap_err().to_string(), "Tên thư mục trống");
    assert_eq!(api.rename(FILE_ID, " ").await.unwrap_err().to_string(), "Tên mới trống");
    api.rename(FILE_ID, "đổi.bin").await.unwrap();
    assert_eq!(api.delete(&[FILE_ID.to_string()], false).await.unwrap(), 1);
    api.delete(&[COPY_ID.to_string()], true).await.unwrap();
    let patched = h.mock.patched.lock().unwrap().clone();
    assert!(patched[0].1.contains("đổi.bin") && patched[1].1.contains("\"trashed\":true"), "{patched:?}");
    assert_eq!(h.mock.deleted.lock().unwrap().as_slice(), [COPY_ID]);
    assert_eq!(api.share(FILE_ID).await.unwrap(), format!("https://drive.google.com/file/d/{FILE_ID}/view"));
    assert!(h.mock.shared.lock().unwrap()[0].contains("\"type\":\"anyone\""));

    // —— duyệt máy ——
    let downloads = h.dir.path().join("Downloads");
    std::fs::write(downloads.join("x.txt"), b"hi").unwrap();
    let loc = api.list_local("").await.unwrap();
    assert_eq!(loc.items[0].name, "x.txt");
    assert_eq!(loc.current_path, downloads.to_string_lossy().into_owned());
    let pc = api.list_local("::drives").await.unwrap();
    assert_eq!((pc.current_path.as_str(), pc.items[0].kind), ("::drives", Some("place")));
    api.reveal(Path::new("/tmp/x")).unwrap();
    assert_eq!(h.revealed.lock().unwrap()[0], PathBuf::from("/tmp/x"));

    // —— tải lên thủ công: đầu vào sai thì báo rõ ràng (luồng tải thật được kiểm thử ở tests/smart_upload.rs) ——
    let missing = h.dir.path().join("khong-co-file-nay");
    let up = api.upload("root", vec![missing.to_string_lossy().into_owned()], false).await.unwrap_err().to_string();
    assert!(up.contains("không đọc được"), "{up}");
    let none = api.upload("root", vec![], false).await.unwrap_err().to_string();
    assert!(none.contains("Chưa chọn"), "{none}");
    let bad_id = api.upload("../x", vec!["a".into()], false).await.unwrap_err().to_string();
    assert!(bad_id.contains("ID không hợp lệ"), "{bad_id}");

    // —— tải xuống + hàng đợi ——
    let out = h.dir.path().join("out");
    assert_eq!(api.download(&[], "").await.unwrap_err().to_string(), "Chưa chọn mục nào để tải");
    assert!(api.download(&one(FILE_ID), "::drives").await.is_err(), "trang Máy tính không phải nơi lưu");
    assert_eq!(api.download(&one(FILE_ID), &out.to_string_lossy()).await.unwrap().added, 1);
    let item = queue_item_when(api, "completed").await;
    assert_eq!((item.direction, item.name.as_str(), item.error_msg.as_str()), ("download", "big.bin", ""));
    assert_eq!((item.total_bytes, item.done_bytes), (SIZE, SIZE));
    assert!(item.destination.ends_with("big.bin"));
    verify_file(&out.join("big.bin"));
    api.clear_finished().unwrap();
    assert!(api.queue().await.unwrap().queue.items.is_empty());

    // —— tải từ link (dest rỗng → thư mục Downloads mặc định) ——
    let lk = api.download_link(FILE_ID, "").await.unwrap();
    assert_eq!((lk.name.as_str(), lk.is_dir), ("big.bin", false));
    assert_eq!(lk.dest_dir, downloads);
    queue_item_when(api, "completed").await;
    verify_file(&downloads.join("big.bin"));

    // —— cập nhật, mở link, phiên làm việc ——
    let u = api.check_update(false).await.unwrap();
    assert_eq!((u.available, u.current.as_str()), (false, "v9.9.9"));
    api.open_url("https://example.com/x").unwrap();
    assert_eq!(h.opened.lock().unwrap().as_slice(), ["https://example.com/x"]);
    assert!(api.open_url("file:///etc/passwd").is_err(), "chỉ mở https");
    api.set_auto_resume(true).unwrap();
    assert!(api.session_info().unwrap().auto_resume);
    assert!(std::fs::read_to_string(h.dir.path().join("data/settings.json")).unwrap().contains("\"autoResume\": true"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn login_without_embedded_oauth_client_is_a_build_error() {
    // `OAuthConfig::default()` = bản build chưa nhúng Client ID (hằng số trong config.rs bị bỏ trống).
    let h = harness(false, false).await;
    let api = &h.api;
    let st = api.status().await.unwrap();
    assert_eq!((st.connected(), st.oauth_configured), (false, false));
    let e = api.login().err().unwrap();
    assert_eq!(e, ServiceError::OAuthNotConfigured);
    assert!(e.to_string().contains("Client ID") && !e.to_string().contains("Cài đặt"), "không chỉ người dùng vào Cài đặt: {e}");

    // Cài đặt chỉ có thiết lập cá nhân, được kẹp về khoảng hợp lệ và lưu lại.
    let mut cur = api.settings().unwrap();
    cur.settings.workers = 99;
    let saved = api.save_settings(cur.settings).unwrap();
    assert_eq!(saved.settings.workers, 32);
    assert!(std::fs::read_to_string(h.dir.path().join("data/settings.json")).unwrap().contains("\"workers\": 32"));
    assert!(!h.dir.path().join("data/oauth.json").exists(), "không ghi oauth.json");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn login_opens_the_browser_and_resolves_with_the_new_account() {
    let h = harness(true, false).await;
    let api = &h.api;
    h.mock.identities.lock().unwrap().insert("ACCESS_1".into(), ("new@example.com".into(), "Mới".into()));

    let task = api.login().unwrap(); // trả về ngay
    let url = opened_url(&h).await;
    assert!(url.contains("client_id=cid") && url.contains("code_challenge_method=S256") && url.contains("127.0.0.1"), "{url}");
    (fake_browser(h.mock.clone()))(&url).unwrap();
    let account = tokio::time::timeout(Duration::from_secs(10), task).await.unwrap().expect("không bị thay thế").unwrap();
    assert_eq!(account.id, "new@example.com");
    assert_eq!(api.status().await.unwrap().active.as_deref(), Some("new@example.com"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_newer_login_replaces_the_one_still_waiting() {
    let h = harness(true, false).await;
    let first = h.api.login().unwrap();
    opened_url(&h).await;
    let _second = h.api.login().unwrap();
    let replaced = tokio::time::timeout(Duration::from_secs(10), first).await.unwrap();
    assert!(replaced.is_none(), "lần chờ cũ bị huỷ: {replaced:?}");
}

/// Chấm trạng thái ở thanh dưới phản ánh thật việc đã đăng nhập và liên lạc được với Google.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn status_dot_reports_real_readiness() {
    let h = harness(true, false).await;
    assert_eq!(h.api.status().await.unwrap().readiness, Readiness::NotSignedIn);
    assert_eq!(h.api.queue().await.unwrap().readiness, Readiness::NotSignedIn);

    let h = harness(true, true).await;
    assert_eq!(h.api.status().await.unwrap().readiness, Readiness::Ready);
    assert_eq!(h.api.queue().await.unwrap().readiness, Readiness::Ready);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn global_pause_then_restart_shows_restored_and_session_actions() {
    let mock = Mock::new();
    mock.delay_ms.store(250, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let mgr = manager(port, &data, settings());

    let r = mgr.enqueue(&[FILE_ID.to_string()], dir.path()).await.unwrap();
    let id = r.jobs[0].id;
    tokio::time::sleep(Duration::from_millis(600)).await;
    mgr.pause_all();
    let t0 = Instant::now();
    while mgr.queue_view().items[0].status != "paused" {
        assert!(t0.elapsed() < Duration::from_secs(20), "không chuyển sang paused");
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert!(mgr.queue_view().paused && mgr.is_paused());
    mgr.shutdown().await;
    drop(mgr);
    mock.delay_ms.store(0, Ordering::SeqCst);

    // Mở lại app: job ở trạng thái "restored" và UI sẽ hỏi có tiếp tục không.
    let mgr2 = manager(port, &data, settings());
    let v = mgr2.queue_view();
    assert_eq!((v.items[0].status, v.paused), ("restored", false));
    let info = mgr2.session_info();
    assert_eq!(info.restored, 1);
    assert!(info.bytes_left > 0 && info.bytes_left < SIZE, "một phần đã tải xong trước khi dừng: còn {}", info.bytes_left);
    assert!(!mgr2.session_action("bogus"));
    assert!(mgr2.session_action("later"));
    assert_eq!(mgr2.queue_view().items[0].status, "held");
    assert_eq!(mgr2.session_info().restored, 0);

    mgr2.resume(id);
    wait_for(&mgr2, id, JobStatus::Completed).await;
    verify_file(&dir.path().join("big.bin"));
    no_leftovers(dir.path());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn session_discard_removes_job_and_partial_files() {
    let mock = Mock::new();
    mock.delay_ms.store(250, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let mgr = manager(port, &data, settings());
    mgr.enqueue(&[FILE_ID.to_string()], dir.path()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    mgr.shutdown().await;
    drop(mgr);

    let mgr2 = manager(port, &data, settings());
    assert_eq!(mgr2.session_info().restored, 1);
    assert!(dir.path().join("big.bin.part").exists());
    assert!(mgr2.session_action("discard"));
    assert!(mgr2.list().is_empty());
    tokio::time::sleep(Duration::from_millis(400)).await;
    no_leftovers(dir.path());
}

// ───────────────────────── Đa tài khoản · Link Mode · Kiểm tra phiên bản ─────────────────────────

/// "Trình duyệt" giả: đọc URL đăng nhập rồi redirect về loopback kèm code.
fn fake_browser(mock: Arc<Mock>) -> impl FnOnce(&str) -> peadrive_core::Result<()> {
    move |url| {
        let u = url::Url::parse(url).unwrap();
        let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
        *mock.pkce_challenge.lock().unwrap() = Some(q["code_challenge"].clone());
        let (redirect, state) = (q["redirect_uri"].clone(), q["state"].clone());
        tokio::spawn(async move {
            let port: u16 = redirect.rsplit(':').next().unwrap().parse().unwrap();
            let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            s.write_all(format!("GET /?code=CODE123&state={state} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.unwrap();
            let mut sink = Vec::new();
            let _ = s.read_to_end(&mut sink).await;
        });
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn switching_accounts_is_instant_and_jobs_keep_their_own_account() {
    let h = harness(true, true).await; // A = me@example.com (token tok-A), đang dùng
    let api = &h.api;
    h.auth.import_session(account("b@example.com", "Bờ"), tokens("tok-B")).await.unwrap(); // B trở thành tài khoản đang dùng
    let st = api.status().await.unwrap();
    assert_eq!((st.accounts.len(), st.active.as_deref()), (2, Some("b@example.com")));

    // Chuyển sang A: tức thì — không mở trình duyệt, không gọi mạng.
    match api.switch_account("me@example.com").await.unwrap() {
        SwitchOutcome::Switched(a) => assert_eq!(a.email, "me@example.com"),
        other => panic!("{other:?}"),
    }
    assert!(h.opened.lock().unwrap().is_empty());

    // Tải một file chậm bằng tài khoản A, rồi chuyển sang B giữa chừng.
    h.mock.delay_ms.store(250, Ordering::SeqCst);
    let out = h.dir.path().join("out");
    api.download(&one(FILE_ID), &out.to_string_lossy()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    api.switch_account("b@example.com").await.unwrap();
    assert_eq!(api.status().await.unwrap().active.as_deref(), Some("b@example.com"));
    let working = queue_item_when(api, "working").await;
    assert!(working.source.contains("me@example.com"), "tác vụ gắn với tài khoản A: {working:?}");
    h.mock.delay_ms.store(0, Ordering::SeqCst);
    queue_item_when(api, "completed").await;
    verify_file(&out.join("big.bin"));

    // Mọi request tải của tác vụ đều dùng token của A, kể cả sau khi giao diện đã chuyển sang B.
    let tok_for_media: std::collections::HashSet<String> =
        h.mock.bearers.lock().unwrap().iter().filter(|(p, _)| p == &format!("/files/{FILE_ID}")).map(|(_, b)| b.clone()).collect();
    assert_eq!(tok_for_media, ["Bearer tok-A".to_string()].into(), "tác vụ của A không được dùng token của B");

    // Còn các thao tác duyệt Drive mới thì dùng tài khoản đang chọn (B).
    api.list_drive(Location::My, "root", None).await.unwrap();
    assert_eq!(h.mock.bearers.lock().unwrap().iter().rev().find(|(p, _)| p == "/files").unwrap().1, "Bearer tok-B");

    // Gỡ tài khoản không phải đang dùng: B vẫn là tài khoản đang dùng.
    let rm = api.remove_account(Some("me@example.com")).await.unwrap();
    assert_eq!((rm.active.as_deref(), rm.accounts.len()), (Some("b@example.com"), 1));
    // "Đăng xuất": gỡ nốt tài khoản đang dùng → chưa kết nối.
    api.remove_account(None).await.unwrap();
    let st = api.status().await.unwrap();
    assert_eq!((st.connected(), st.accounts.len()), (false, 0));
    assert!(matches!(api.list_drive(Location::My, "root", None).await, Err(ServiceError::SignedOut(_))));
    let saved = std::fs::read_to_string(h.dir.path().join("data/accounts.json")).unwrap();
    assert!(!saved.contains("example.com"), "accounts.json phải được cập nhật: {saved}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removing_the_active_account_falls_back_to_another_and_pauses_its_jobs() {
    let h = harness(true, true).await;
    let api = &h.api;
    h.auth.import_session(account("b@example.com", "Bờ"), tokens("tok-B")).await.unwrap();
    api.switch_account("me@example.com").await.unwrap();

    h.mock.delay_ms.store(250, Ordering::SeqCst);
    let out = h.dir.path().join("out");
    api.download(&one(FILE_ID), &out.to_string_lossy()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;

    let rm = api.remove_account(Some("me@example.com")).await.unwrap();
    assert_eq!(rm.active.as_deref(), Some("b@example.com"), "tự chuyển sang tài khoản còn lại");
    let paused = queue_item_when(api, "paused").await;
    assert_eq!(paused.name, "big.bin", "tác vụ của tài khoản bị gỡ được tạm dừng, không bị mất");
    assert!(out.join("big.bin.part").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn second_sign_in_adds_an_account_and_accounts_survive_restart() {
    let mock = Mock::new();
    let port = start(mock.clone()).await;
    mock.identities.lock().unwrap().insert("ACCESS_1".into(), ("First@Example.com".into(), "Một".into()));
    mock.identities.lock().unwrap().insert("ACCESS_2".into(), ("second@example.com".into(), "Hai".into()));
    let dir = tempfile::tempdir().unwrap();
    let index = dir.path().join("accounts.json");
    let store = Arc::new(MemoryStore::default());
    let eps = || Endpoints {
        auth: format!("http://127.0.0.1:{port}/auth"),
        token: format!("http://127.0.0.1:{port}/token"),
        revoke: format!("http://127.0.0.1:{port}/revoke"),
        about: format!("http://127.0.0.1:{port}/about"),
    };
    let cfg = OAuthConfig { client_id: "cid".into(), client_secret: "sec".into(), ..Default::default() };

    let auth = Auth::open(cfg.clone(), store.clone(), Some(index.clone()), eps()).unwrap();
    let a = auth.sign_in(fake_browser(mock.clone())).await.unwrap();
    assert_eq!((a.id.as_str(), a.email.as_str()), ("first@example.com", "First@Example.com"), "id = email viết thường");
    let b = auth.sign_in(fake_browser(mock.clone())).await.unwrap();
    assert_eq!(b.id, "second@example.com");
    let list = auth.accounts().await;
    assert_eq!((list.accounts.len(), list.active.as_deref()), (2, Some("second@example.com")));
    assert_eq!(auth.token_for("first@example.com").await.unwrap(), "ACCESS_1");
    assert_eq!(auth.token_for("second@example.com").await.unwrap(), "ACCESS_2");

    // "Khởi động lại": danh sách ở accounts.json, token ở keychain (store) → chuyển tức thì, không mạng.
    let auth2 = Auth::open(cfg, store, Some(index), eps()).unwrap();
    let list = auth2.accounts().await;
    assert_eq!((list.accounts.len(), list.active.as_deref()), (2, Some("second@example.com")));
    let before = mock.bearers.lock().unwrap().len();
    auth2.switch("first@example.com").await.unwrap();
    assert_eq!(auth2.token_for("first@example.com").await.unwrap(), "ACCESS_1");
    assert_eq!(mock.bearers.lock().unwrap().len(), before, "chuyển tài khoản không được gọi mạng");
    assert!(matches!(auth2.switch("nobody@example.com").await, Err(peadrive_core::Error::BadInput(_))));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn account_without_tokens_asks_for_relogin() {
    let dir = tempfile::tempdir().unwrap();
    let index = dir.path().join("accounts.json");
    std::fs::write(&index, r#"{"active":"x@example.com","accounts":[{"id":"x@example.com","email":"x@example.com","name":"X"}]}"#).unwrap();
    let auth = Auth::open(OAuthConfig::default(), Arc::new(MemoryStore::default()), Some(index), Endpoints::default()).unwrap();
    assert!(matches!(auth.switch("x@example.com").await, Err(peadrive_core::Error::NotSignedIn)));
    assert!(matches!(auth.token_for("x@example.com").await, Err(peadrive_core::Error::NotSignedIn)));
}

/// Danh sách Drive báo chủ sở hữu từng mục để giao diện đánh dấu mục không phải của mình và lọc "chỉ mục tôi sở hữu".
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn drive_list_reports_who_owns_each_item() {
    let h = harness(true, true).await;
    let l = h.api.list_drive(Location::My, "", None).await.unwrap();
    let by_name = |n: &str| l.iter().find(|i| i.name == n).unwrap_or_else(|| panic!("thiếu mục {n}")).clone();
    let mine = by_name("Tài liệu");
    assert_eq!((mine.owned_by_me, mine.owner.as_deref()), (Some(true), Some("Tôi (me@example.com)")));
    let theirs = by_name("Báo cáo");
    assert_eq!((theirs.owned_by_me, theirs.owner.as_deref()), (Some(false), Some("Lan Anh (lan.anh@example.com)")));
    assert_eq!(by_name("khoá.zip").owner.as_deref(), Some("dung@example.com"), "chỉ có email thì hiện email");
    // Drive không khai báo (vd. mục trong Shared Drive) → None: chưa biết, KHÔNG phải "của người khác".
    let unknown = by_name("lối tắt");
    assert!(unknown.owned_by_me.is_none() && unknown.owner.is_none());
}

/// Link trỏ tới mục nằm trong "Drive của tôi" của tài khoản đang dùng: báo vị trí để giao diện mở thẳng tới đó.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_inside_my_drive_reports_where_to_open_it() {
    let h = harness(true, true).await;
    let api = &h.api;
    let folder_link = |id: &str| format!("https://drive.google.com/drive/folders/{id}");
    let file_link = |id: &str| format!("https://drive.google.com/file/d/{id}/view?usp=sharing");
    let spot = |t: &peadrive_core::service::LinkTarget| t.my_drive.clone().expect("phải nằm trong Drive của tôi");
    let names = |t: &peadrive_core::service::LinkTarget| spot(t).crumbs.into_iter().map(|c| c.name).collect::<Vec<_>>();

    // Thư mục sâu hai cấp: mở thẳng thư mục đó (Ảnh › 2026), không chọn mục nào.
    let v = api.open_link(&folder_link("MYFOLDER_B_1234567890")).await.unwrap();
    assert_eq!(names(&v), ["Ảnh", "2026"]);
    assert_eq!(spot(&v).crumbs[1].id, "MYFOLDER_B_1234567890");
    assert!(spot(&v).select.is_none());
    assert_eq!(v.entry.name, "2026", "phần phân giải link vẫn như cũ");

    // Tệp trong thư mục sâu: mở thư mục chứa nó rồi chọn tệp.
    let v = api.open_link(&file_link("MYFILE_1234567890")).await.unwrap();
    assert_eq!(names(&v), ["Ảnh", "2026"]);
    assert_eq!(spot(&v).select.as_deref(), Some("MYFILE_1234567890"));

    // Thư mục nằm ngay ở gốc; tệp nằm ngay ở gốc (không có breadcrumb, vẫn chọn tệp).
    let v = api.open_link(&folder_link("MYFOLDER_A_1234567890")).await.unwrap();
    assert_eq!(names(&v), ["Ảnh"]);
    let v = api.open_link(&file_link("MYROOTFILE_1234567890")).await.unwrap();
    assert!(spot(&v).crumbs.is_empty());
    assert_eq!(spot(&v).select.as_deref(), Some("MYROOTFILE_1234567890"));
}

/// Mọi trường hợp KHÔNG chắc chắn thuộc Drive của tôi đều giữ cơ chế link cũ: link vẫn phân giải được, không có `my_drive`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_outside_my_drive_keeps_the_regular_link_flow() {
    let h = harness(true, true).await;
    let api = &h.api;
    let folder_link = |id: &str| format!("https://drive.google.com/drive/folders/{id}");
    let file_link = |id: &str| format!("https://drive.google.com/file/d/{id}/view?usp=sharing");
    for (what, link, name) in [
        ("mục được chia sẻ, không có cha", folder_link("SHAREDFOLDER_1234567890"), "Của người khác"),
        ("cha thuộc chủ sở hữu khác, không đọc được", file_link("SHAREDFILE_1234567890"), "chia-se.pdf"),
        ("Shared Drive", file_link("TEAMFILE_1234567890"), "nhom.pdf"),
        ("trong thùng rác", file_link("TRASHED_1234567890"), "da-xoa.txt"),
    ] {
        let v = api.open_link(&link).await.unwrap_or_else(|e| panic!("{what}: link vẫn phải phân giải được: {e}"));
        assert_eq!(v.entry.name, name, "{what}");
        assert!(v.my_drive.is_none(), "{what}: không được báo my_drive");
    }
    // Không hỏi được gốc "Drive của tôi" (403): vẫn phân giải bình thường, chỉ không có my_drive (định vị là best-effort).
    h.mock.root_fails.store(true, Ordering::SeqCst);
    let v = api.open_link(&folder_link("MYFOLDER_B_1234567890")).await.unwrap();
    assert_eq!(v.entry.name, "2026");
    assert!(v.my_drive.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_mode_resolves_lists_and_downloads_with_resource_keys() {
    let h = harness(true, true).await;
    let api = &h.api;
    let link = "https://drive.google.com/drive/folders/LINKFOLDER_1234567890?resourcekey=0-KEYabc";

    let root = api.open_link(link).await.unwrap();
    assert_eq!((root.entry.is_dir, root.entry.name.as_str(), root.entry.resource_key.as_deref()), (true, "Thư mục chia sẻ", Some("0-KEYabc")));
    assert!(root.my_drive.is_none(), "link ngoài Drive của tôi vẫn đi đường Link Mode");
    assert!(h.mock.rk_headers.lock().unwrap().iter().any(|k| k == "/files/LINKFOLDER_1234567890 LINKFOLDER_1234567890/0-KEYabc"), "metadata của link phải kèm resourcekey");
    assert!(api.open_link("").await.is_err());
    assert!(api.open_link("https://example.com/x").await.is_err());

    // Nội dung của link: độc lập với My Drive, kèm resourcekey của thư mục.
    let l = api.list_drive(Location::Link, "LINKFOLDER_1234567890", Some("0-KEYabc")).await.unwrap();
    assert_eq!(l.len(), 5);
    assert_eq!(*h.mock.last_q.lock().unwrap(), "'LINKFOLDER_1234567890' in parents and trashed = false");
    assert!(h.mock.rk_headers.lock().unwrap().iter().any(|k| k == "/files LINKFOLDER_1234567890/0-KEYabc"));
    assert!(api.list_drive(Location::Link, "LINKFOLDER_1234567890", Some("a b")).await.is_err(), "resourcekey lạ bị chặn");

    // Tải một file trong link: resourcekey được chuyển tới cả metadata lẫn luồng tải.
    let out = h.dir.path().join("out");
    let item = DownloadRequest { id: FILE_ID.into(), resource_key: Some("0-FILEKEY".into()) };
    api.download(&[item], &out.to_string_lossy()).await.unwrap();
    queue_item_when(api, "completed").await;
    verify_file(&out.join("big.bin"));
    let want = format!("/files/{FILE_ID} {FILE_ID}/0-FILEKEY");
    let n = h.mock.rk_headers.lock().unwrap().iter().filter(|k| **k == want).count();
    assert!(n >= 2, "metadata + các request Range đều phải gửi resourcekey (thấy {n})");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn version_check_blocks_an_outdated_app_completely() {
    let h = harness(true, true).await;
    let api = &h.api;

    // 1) Đã mới nhất: không chặn; gửi đúng app + version.
    api.startup_check().await;
    assert!(!api.is_blocked());
    assert_eq!(*h.mock.version_query.lock().unwrap(), "app=peadrive&version=9.9.9");
    let u = api.check_update(false).await.unwrap();
    assert_eq!((u.available, u.force, u.current.as_str(), u.url.as_str()), (false, false, "v9.9.9", UPDATE_URL));

    // 2) Có bản mới nhưng không bắt buộc.
    h.mock.version_mode.store(1, Ordering::SeqCst);
    let u = api.check_update(true).await.unwrap();
    assert_eq!((u.available, u.force, u.version.as_deref()), (true, false, Some("1.0.9")));
    assert!(!api.is_blocked());
    api.queue().await.unwrap();

    // 3) Tải dở dang rồi máy chủ báo BẮT BUỘC cập nhật → chặn hoàn toàn và tạm dừng tác vụ.
    h.mock.delay_ms.store(250, Ordering::SeqCst);
    let out = h.dir.path().join("out");
    api.download(&one(FILE_ID), &out.to_string_lossy()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    h.mock.version_mode.store(2, Ordering::SeqCst);
    let u = api.check_update(true).await.unwrap();
    assert_eq!((u.force, u.status.as_str()), (true, "force_update"));
    assert!(api.is_blocked());

    // Mọi hàm nghiệp vụ đều phải từ chối. Thêm hàm mới vào `Service` thì thêm vào đây.
    let id = [FILE_ID.to_string()];
    let paths = || vec!["a".to_string()];
    let refused = [
        ("accounts", api.accounts().await.err()),
        ("switch_account", api.switch_account("me@example.com").await.err()),
        ("remove_account", api.remove_account(None).await.err()),
        ("login", api.login().err()),
        ("about", api.about().await.err()),
        ("list_drive", api.list_drive(Location::My, "root", None).await.err()),
        ("open_link", api.open_link(FILE_ID).await.err()),
        ("mkdir", api.mkdir("x", "root").await.err()),
        ("rename", api.rename(FILE_ID, "x").await.err()),
        ("delete", api.delete(&id, true).await.err()),
        ("share", api.share(FILE_ID).await.err()),
        ("list_local", api.list_local("").await.err()),
        ("reveal", api.reveal(Path::new("/tmp")).err()),
        ("download", api.download(&one(FILE_ID), "").await.err()),
        ("download_link", api.download_link(FILE_ID, "").await.err()),
        ("upload", api.upload("root", paths(), false).await.err()),
        ("smart_start", api.smart_start("root", paths(), vec!["mp4".into()]).await.err()),
        ("smart_list", api.smart_list().err()),
        ("smart_stop", api.smart_stop(None).err()),
        ("queue", api.queue().await.err()),
        ("cancel", api.cancel(None).err()),
        ("retry", api.retry("1").err()),
        ("pause_all", api.pause_all().err()),
        ("resume_all", api.resume_all().err()),
        ("clear_finished", api.clear_finished().err()),
        ("session_info", api.session_info().err()),
        ("session_action", api.session_action(SessionAction::Discard).err()),
        ("set_auto_resume", api.set_auto_resume(true).err()),
        ("settings", api.settings().err()),
        ("save_settings", api.save_settings(Settings::default()).err()),
        ("open_url", api.open_url("https://example.com/").err()),
    ];
    for (name, e) in refused {
        assert_eq!(e, Some(ServiceError::Outdated), "{name}");
    }
    assert!(ServiceError::Outdated.to_string().contains("Phiên bản ứng dụng của bạn đã cũ"));
    assert!(h.mock.deleted.lock().unwrap().is_empty() && h.mock.shared.lock().unwrap().is_empty(), "không được gọi Drive khi bị chặn");

    let st = api.status().await.unwrap();
    assert_eq!((st.blocked, st.update_url.as_str()), (true, UPDATE_URL));
    let t0 = Instant::now();
    while api.manager().queue_view().items[0].status != "paused" {
        assert!(t0.elapsed() < Duration::from_secs(20), "tác vụ đang chạy phải được tạm dừng khi bị chặn");
        tokio::time::sleep(Duration::from_millis(40)).await;
    }

    // Chỉ mở được đúng trang cập nhật bằng trình duyệt mặc định.
    api.open_url(UPDATE_URL).unwrap();
    assert_eq!(h.opened.lock().unwrap().as_slice(), [UPDATE_URL]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn version_check_never_blocks_when_the_server_cannot_answer() {
    for mode in [3u8, 4] {
        let h = harness(true, true).await;
        h.mock.version_mode.store(mode, Ordering::SeqCst);
        h.api.startup_check().await;
        assert!(!h.api.is_blocked(), "mode {mode}: máy chủ lỗi/không rõ thì không chặn app");
        let u = h.api.check_update(false).await.unwrap();
        assert_eq!((u.available, u.force, u.status.as_str()), (false, false, "unknown"));
        h.api.queue().await.unwrap();
    }
}

// ───────────────────────── Tải trực tiếp Google Docs / Sheets / Slides ─────────────────────────

const EXPORTED: usize = 5000;

async fn settled(mgr: &Manager, id: u64) -> JobSnapshot {
    let t0 = Instant::now();
    loop {
        let s = mgr.list().into_iter().find(|j| j.id == id).expect("job tồn tại");
        if !matches!(s.status, JobStatus::Queued | JobStatus::Running) {
            return s;
        }
        assert!(t0.elapsed() < Duration::from_secs(60), "quá thời gian chờ: {s:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn google_files_download_directly_as_office_files() {
    let port = start(Mock::new()).await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let mgr = manager(port, &dir.path().join("data"), settings());

    for (input, ext) in [("GDOC_1234567890", "docx"), ("GSHEET_1234567890", "xlsx"), ("GSLIDE_1234567890", "pptx"), ("GDRAW_1234567890", "pdf")] {
        let r = mgr.enqueue(&[input.to_string()], &out).await.unwrap();
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        let job = settled(&mgr, r.jobs[0].id).await;
        assert_eq!((job.status, job.error.as_deref()), (JobStatus::Completed, None), "{input}");
        assert!(job.dest.ends_with(&format!("{input}.{ext}")), "{}", job.dest);
        assert_eq!(std::fs::metadata(&job.dest).unwrap().len(), EXPORTED as u64);
        let item = mgr.queue_view().items.into_iter().find(|i| i.id == job.id.to_string()).unwrap();
        assert_eq!((item.done_bytes, item.total_bytes), (EXPORTED as u64, EXPORTED as u64), "hàng đợi phải hiện dung lượng file xuất ra, không phải `size` của Drive");
    }
    no_leftovers(&out);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancel_during_google_export_stops_at_once_and_leaves_no_file() {
    let mock = Mock::new();
    mock.delay_ms.store(3000, Ordering::SeqCst);
    let port = start(mock).await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let mgr = manager(port, &dir.path().join("data"), settings());

    let id = mgr.enqueue(&["GDOC_1234567890".to_string()], &out).await.unwrap().jobs[0].id;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let t0 = Instant::now();
    mgr.cancel(id);
    assert_eq!(settled(&mgr, id).await.status, JobStatus::Cancelled);
    assert!(t0.elapsed() < Duration::from_secs(2), "phải dừng ngay, không chờ Drive xuất xong");
    tokio::time::sleep(Duration::from_millis(3200)).await;
    assert_eq!(std::fs::read_dir(&out).map(|d| d.count()).unwrap_or(0), 0, "không được để lại file nào");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_during_google_export_stops_at_once_and_can_resume() {
    let mock = Mock::new();
    mock.delay_ms.store(3000, Ordering::SeqCst);
    let port = start(mock.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let mgr = manager(port, &dir.path().join("data"), settings());

    let id = mgr.enqueue(&["GSHEET_1234567890".to_string()], &out).await.unwrap().jobs[0].id;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let t0 = Instant::now();
    mgr.pause(id);
    assert_eq!(settled(&mgr, id).await.status, JobStatus::Paused);
    assert!(t0.elapsed() < Duration::from_secs(2), "phải dừng ngay, không chờ Drive xuất xong");

    mock.delay_ms.store(0, Ordering::SeqCst);
    mgr.resume(id);
    let job = settled(&mgr, id).await;
    assert_eq!(job.status, JobStatus::Completed);
    assert!(Path::new(&job.dest).is_file());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn google_export_over_the_10mb_limit_says_why() {
    let port = start(Mock::new()).await;
    let dir = tempfile::tempdir().unwrap();
    let mgr = manager(port, &dir.path().join("data"), settings());

    let id = mgr.enqueue(&["GSLIDE_1234567890_HUGE".to_string()], &dir.path().join("out")).await.unwrap().jobs[0].id;
    let job = settled(&mgr, id).await;
    assert_eq!(job.status, JobStatus::Failed);
    let msg = job.error.unwrap();
    assert!(msg.contains("10 MB"), "thông báo phải nói rõ giới hạn: {msg}");
}

// ───────────────────────── Cầu nối cho giao diện không chạy trên Tokio (GPUI) ─────────────────────────

/// Executor tối giản, KHÔNG phải Tokio — đóng vai executor của GPUI.
fn block_on<F: std::future::Future>(f: F) -> F::Output {
    struct Unpark(std::thread::Thread);
    impl std::task::Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark()
        }
    }
    let waker = Arc::new(Unpark(std::thread::current())).into();
    let mut cx = std::task::Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(v) => return v,
            std::task::Poll::Pending => std::thread::park(),
        }
    }
}

#[test]
fn backend_is_usable_from_a_thread_without_tokio_and_saves_the_queue_on_shutdown() {
    fn assert_shareable<T: Send + Sync + 'static>() {}
    assert_shareable::<Backend>();

    // Drive giả chạy trên runtime riêng của test; phần "giao diện" bên dưới không ở trong runtime nào.
    let server = tokio::runtime::Runtime::new().unwrap();
    let mock = Mock::new();
    let port = server.block_on(start(mock.clone()));
    let base = format!("http://127.0.0.1:{port}");
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let eps = Endpoints { auth: format!("{base}/auth"), token: format!("{base}/token"), revoke: format!("{base}/revoke"), about: format!("{base}/about") };
    let oauth = OAuthConfig { client_id: "cid".into(), client_secret: "sec".into(), ..Default::default() };
    let auth = Auth::open(oauth, Arc::new(MemoryStore::default()), Some(data.join("accounts.json")), eps).unwrap();
    server.block_on(auth.import_session(account("me@example.com", "Me"), tokens("tok-A"))).unwrap();

    let opened = Arc::new(Mutex::new(Vec::new()));
    let o2 = opened.clone();
    let backend = Backend::build(|| {
        let pool = ClientPool::with_base(auth.clone(), base.clone());
        let manager = Manager::new(pool.clone(), data.clone(), settings());
        Service::new(
            auth.clone(),
            pool,
            manager,
            ServiceConfig {
                data_dir: data.clone(),
                default_dir: dir.path().join("Downloads"),
                places: vec![],
                version: "9.9.9".into(),
                opener: Arc::new(move |u| {
                    o2.lock().unwrap().push(u.to_string());
                    Ok(())
                }),
                reveal: Arc::new(|_| Ok(())),
                version_api: format!("{base}/app-api/check_version.php"),
                app_slug: "peadrive".into(),
                update_url: UPDATE_URL.into(),
            },
        )
    })
    .unwrap();

    let st = block_on(backend.call(|s| async move { s.status().await })).unwrap();
    assert_eq!(st.readiness, Readiness::Ready);
    let items = block_on(backend.call(|s| async move { s.list_drive(Location::My, "", None).await })).unwrap();
    assert_eq!(items.len(), 5);

    // Đăng nhập gọi được thẳng từ luồng thường và chờ được bằng executor khác Tokio.
    let waiting = backend.service().login().unwrap();
    let _newer = backend.service().login().unwrap();
    assert!(block_on(waiting).is_none());

    // Tải chậm rồi "thoát app": hàng đợi phải được lưu để lần sau hỏi tiếp tục.
    mock.delay_ms.store(250, Ordering::SeqCst);
    let out = dir.path().join("out").to_string_lossy().into_owned();
    let added = block_on(backend.call(|s| async move { s.download(&one(FILE_ID), &out).await })).unwrap();
    assert_eq!(added.added, 1);
    std::thread::sleep(Duration::from_millis(500));
    backend.service().pause_all().unwrap();
    backend.service().resume_all().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    backend.shutdown();
    let saved = std::fs::read_to_string(data.join("jobs.json")).unwrap();
    assert!(saved.contains(FILE_ID), "{saved}");
    assert_eq!(backend.service().manager().queue_view().items[0].status, "paused");
}

/// Nút ✕ của hàng đợi: dòng đã kết thúc thì gỡ khỏi danh sách ("Xoá khỏi danh sách"), file đã tải vẫn còn.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_row_button_removes_a_finished_job_from_the_queue() {
    let h = harness(true, true).await;
    let out = h.dir.path().join("out");
    h.api.download(&one(FILE_ID), &out.to_string_lossy()).await.unwrap();
    let item = queue_item_when(&h.api, "completed").await;
    h.api.cancel(Some(&item.id)).unwrap();
    assert!(h.api.queue().await.unwrap().queue.items.is_empty(), "✕ ở dòng đã xong phải gỡ dòng đó");
    assert!(out.join("big.bin").is_file(), "không được xoá file đã tải");
}
