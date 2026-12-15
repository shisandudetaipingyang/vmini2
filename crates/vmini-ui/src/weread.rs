use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::io::Write;
use vmini_cache::BookMeta;

const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

#[derive(Clone, Debug)]
pub enum SyncMsg {
    Status(String),
    QrReady { uid: String, url: String },
    LoginOk,
    LoginErr(String),
    ShelfReady(Vec<BookMeta>),
    SearchReady(Vec<BookMeta>),
    ChapterReady { book_id: String, chapter_idx: u32, html: String },
}

pub struct WeReadClient {
    cookie_path: PathBuf,
}

impl WeReadClient {
    pub fn new(data_dir: &Path) -> Self {
        Self { cookie_path: data_dir.join("weread_cookies.txt") }
    }

    pub fn has_cookies(&self) -> bool {
        std::fs::read_to_string(&self.cookie_path)
            .map(|s| s.contains("wr_skey") || s.contains("wr_vid"))
            .unwrap_or(false)
    }

    fn curl_req(&self, method: &str, url: &str, body: Option<&str>, timeout_secs: u32) -> Result<String, String> {
        let cookie = self.cookie_path.to_string_lossy().to_string();
        let mut cmd = Command::new("curl");
        cmd.args([
            "-sS", "-L",
            "--connect-timeout", "10",
            "--max-time", &timeout_secs.to_string(),
            "-A", UA,
            "-H", "Accept: application/json, text/plain, */*",
            "-H", "Referer: https://weread.qq.com/",
            "-b", &cookie,
            "-c", &cookie,
            "-X", method,
        ]);
        if body.is_some() {
            cmd.args(["-H", "Content-Type: application/json", "--data-binary", "@-"]);
        }
        cmd.arg(url);
        cmd.stdin(if body.is_some() { Stdio::piped() } else { Stdio::null() })
           .stdout(Stdio::piped())
           .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| format!("curl spawn: {e}"))?;
        if let Some(payload) = body {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(payload.as_bytes());
            }
        }
        let out = child.wait_with_output().map_err(|e| format!("curl wait: {e}"))?;
        if !out.status.success() {
            return Err(format!("curl err: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn start_qr_login(&self) -> Result<(String, String), String> {
        let resp = self.curl_req("POST", "https://weread.qq.com/web/login/getuid", Some("{}"), 15)?;
        let uid = json_str(&resp, "uid").ok_or_else(|| "missing uid in getuid".to_string())?;
        let url = format!("https://weread.qq.com/web/confirm?pf=2&uid={uid}");
        Ok((uid, url))
    }

    pub fn wait_and_complete_login(&self, uid: &str) -> Result<(), String> {
        let body = format!("{{\"uid\":\"{}\"}}", json_esc(uid));
        for _ in 0..4 {
            let resp = match self.curl_req("POST", "https://weread.qq.com/web/login/getinfo", Some(&body), 25) {
                Ok(r) => r,
                Err(_) => continue,
            };
            if resp.contains("\"vid\"") || resp.contains("\"code\"") || resp.contains("\"redirect_uri\"") {
                if let Some(redir) = json_str(&resp, "redirect_uri") {
                    let _ = self.curl_req("GET", &redir, None, 15);
                }
                let _ = self.curl_req("POST", "https://weread.qq.com/web/login/weblogin", Some(&resp), 15);
                if self.has_cookies() || resp.contains("\"skey\"") {
                    return Ok(());
                }
            }
        }
        Err("QR login timeout".into())
    }

    pub fn fetch_shelf(&self) -> Result<Vec<BookMeta>, String> {
        let resp = self.curl_req("GET", "https://weread.qq.com/web/shelf/sync", None, 20)?;
        if resp.contains("\"errcode\":-2012") || resp.contains("\"errCode\":-2012") {
            return Err("login expired".into());
        }
        let books = parse_books_from_json(&resp);
        if books.is_empty() {
            return Err("empty shelf or not logged in".into());
        }
        Ok(books)
    }

    pub fn search_books(&self, query: &str) -> Result<Vec<BookMeta>, String> {
        let url = format!(
            "https://weread.qq.com/web/search/global?keyword={}&maxIdx=0&fragmentSize=120&count=8",
            url_encode(query)
        );
        let resp = self.curl_req("GET", &url, None, 15)?;
        Ok(parse_books_from_json(&resp))
    }

    pub fn fetch_book_content(&self, book_id: &str, chapter_idx: u32) -> Result<String, String> {
        let info_url = format!("https://weread.qq.com/web/book/info?bookId={}", url_encode(book_id));
        let info = self.curl_req("GET", &info_url, None, 15).unwrap_or_default();
        let title = json_str(&info, "title").unwrap_or_else(|| book_id.to_string());
        let author = json_str(&info, "author").unwrap_or_default();
        let intro = json_str(&info, "intro").unwrap_or_default();

        let ch_body = format!("{{\"bookIds\":[\"{}\"],\"synckeys\":[0]}}", json_esc(book_id));
        let ch_resp = self.curl_req("POST", "https://weread.qq.com/web/book/chapterInfos", Some(&ch_body), 15).unwrap_or_default();
        let chapters = parse_chapter_titles(&ch_resp);

        let mut html = format!("<h1>{}</h1><p>{}</p>", title, author);
        if !intro.is_empty() {
            html.push_str(&format!("<p>{}</p>", intro));
        }
        if let Some((uid, ch_title)) = chapters.get(chapter_idx as usize) {
            html.push_str(&format!("<h2>{}</h2>", ch_title));
            let read_body = format!(
                "{{\"bookId\":\"{}\",\"chapterUid\":{},\"st\":0}}",
                json_esc(book_id), uid
            );
            if let Ok(ch_txt) = self.curl_req("POST", "https://weread.qq.com/web/book/chapter/e_0", Some(&read_body), 15) {
                let cleaned = extract_readable_text(&ch_txt);
                if !cleaned.is_empty() {
                    html.push_str(&cleaned);
                }
            }
        }
        if !chapters.is_empty() {
            html.push_str("<h2>目录</h2>");
            for (_, ct) in chapters.iter().take(20) {
                html.push_str(&format!("<p>{}</p>", ct));
            }
        }
        Ok(html)
    }
}

fn json_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn json_str(src: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":", key);
    let idx = src.find(&pat)?;
    let rest = src[idx + pat.len()..].trim_start();
    if !rest.starts_with('"') { return None; }
    let bytes = rest.as_bytes();
    let mut i = 1;
    let mut esc = false;
    let mut out = String::new();
    while i < bytes.len() {
        let b = bytes[i];
        if esc {
            match b {
                b'n' => out.push('\n'),
                b'r' => {}
                b't' => out.push(' '),
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                _ => out.push(b as char),
            }
            esc = false;
            i += 1;
        } else if b == b'\\' {
            esc = true;
            i += 1;
        } else if b == b'"' {
            return Some(out);
        } else {
            let ch = rest[i..].chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    None
}

fn json_u64(src: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{}\":", key);
    let idx = src.find(&pat)?;
    let rest = src[idx + pat.len()..].trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    if end == 0 { None } else { rest[..end].parse().ok() }
}

fn parse_books_from_json(json: &str) -> Vec<BookMeta> {
    let mut books = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = json[pos..].find("\"bookId\":") {
        let start = pos + rel;
        let end = (start + 900).min(json.len());
        let slice = &json[start..end];
        if let (Some(book_id), Some(title)) = (json_str(slice, "bookId"), json_str(slice, "title")) {
            if !books.iter().any(|b: &BookMeta| b.book_id == book_id) {
                let author = json_str(slice, "author").unwrap_or_default();
                let chapter_count = json_u64(slice, "chapterCount").unwrap_or(1).max(1) as u32;
                books.push(BookMeta {
                    book_id,
                    title,
                    author,
                    chapter_count,
                    cur_chapter: 0,
                    cur_page: 0,
                    updated_at: 0,
                });
            }
        }
        pos = start + 9;
        if books.len() >= 20 { break; }
    }
    books
}

fn parse_chapter_titles(json: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = json[pos..].find("\"chapterUid\":") {
        let start = pos + rel;
        let end = (start + 300).min(json.len());
        let slice = &json[start..end];
        if let (Some(uid), Some(title)) = (json_u64(slice, "chapterUid"), json_str(slice, "title")) {
            out.push((uid, title));
        }
        pos = start + 13;
        if out.len() >= 50 { break; }
    }
    out
}

fn extract_readable_text(raw: &str) -> String {
    if raw.contains("<p") {
        return raw.to_string();
    }
    if let Some(txt) = json_str(raw, "content").or_else(|| json_str(raw, "text")) {
        return format!("<p>{}</p>", txt);
    }
    String::new()
}
