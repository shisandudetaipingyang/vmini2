use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapabilitySet {
    pub qr_login: bool,
    pub shelf: bool,
    pub chapter_plain: bool,
    pub thoughts_read: bool,
    pub thoughts_write: bool,
    pub search_online: bool,
    pub relay_fallback: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncErrorKind {
    AuthExpired,
    RateLimit,
    SchemaChanged,
    DeviceBlocked,
    ContentDenied,
    ContentNeedsRelay,
    NetworkOffline,
    IoError,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncError {
    pub kind: SyncErrorKind,
    pub message: String,
}

impl fmt::Display for SyncError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrChallenge {
    pub uid: String,
    pub qr_url: String,
    pub expires_in_secs: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QrPollState {
    Pending,
    Scanned,
    Confirmed { vid: String, access_token: String },
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterPayload {
    pub book_id: String,
    pub chapter_idx: u32,
    pub title: String,
    pub html: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub book_id: String,
    pub title: String,
    pub author: String,
}

pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub set_cookies: Vec<String>,
}

pub trait HttpTransport {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, SyncError>;
    fn post_json(
        &self,
        url: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse, SyncError>;
}

pub trait WeReadAdapter {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> CapabilitySet;
    fn start_qr_login(&mut self) -> Result<QrChallenge, SyncError>;
    fn poll_qr_login(&mut self, uid: &str) -> Result<QrPollState, SyncError>;
    fn fetch_shelf(&mut self) -> Result<Vec<vmini_cache::BookMeta>, SyncError>;
    fn fetch_chapter(
        &mut self,
        book_id: &str,
        chapter_idx: u32,
    ) -> Result<ChapterPayload, SyncError>;
    fn fetch_thoughts(
        &mut self,
        book_id: &str,
        chapter_idx: u32,
    ) -> Result<Vec<vmini_cache::ThoughtNote>, SyncError>;
    fn push_mutation(&mut self, op: &vmini_cache::MutationOp) -> Result<(), SyncError>;
    fn search_books(&mut self, query: &str) -> Result<Vec<SearchHit>, SyncError>;
}

pub fn json_get_str(json: &str, key: &str) -> Option<String> {
    let quoted_key = format!("\"{}\"", key);
    let key_pos = json.find(&quoted_key)?;
    let after_key = &json[key_pos + quoted_key.len()..];
    let colon = after_key.find(':')?;
    let value = after_key[colon + 1..].trim_start();
    if !value.starts_with('"') {
        return None;
    }
    let bytes = value.as_bytes();
    let mut index = 1usize;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Some(json_unescape(&value[1..index]));
        }
        index += 1;
    }
    None
}

pub fn json_get_u64(json: &str, key: &str) -> Option<u64> {
    let quoted_key = format!("\"{}\"", key);
    let key_pos = json.find(&quoted_key)?;
    let after_key = &json[key_pos + quoted_key.len()..];
    let colon = after_key.find(':')?;
    let value = after_key[colon + 1..].trim_start();
    let end = value
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(value.len());
    if end == 0 {
        return None;
    }
    value[..end].parse().ok()
}

pub fn json_escape(s: &str) -> String {
    let mut escaped = String::with_capacity(s.len());
    for character in s.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '\u{08}' => escaped.push_str("\\b"),
            '\u{0c}' => escaped.push_str("\\f"),
            character if character.is_control() => {
                let code = character as u32;
                escaped.push_str("\\u");
                push_hex4(&mut escaped, code);
            }
            character => escaped.push(character),
        }
    }
    escaped
}

fn json_unescape(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut characters = s.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            result.push(character);
            continue;
        }
        match characters.next() {
            Some('"') => result.push('"'),
            Some('\\') => result.push('\\'),
            Some('/') => result.push('/'),
            Some('b') => result.push('\u{08}'),
            Some('f') => result.push('\u{0c}'),
            Some('n') => result.push('\n'),
            Some('r') => result.push('\r'),
            Some('t') => result.push('\t'),
            Some('u') => {
                let mut value = 0u32;
                let mut valid = true;
                for _ in 0..4 {
                    match characters.next().and_then(|digit| digit.to_digit(16)) {
                        Some(digit) => value = (value << 4) | digit,
                        None => {
                            valid = false;
                            break;
                        }
                    }
                }
                if valid {
                    if let Some(decoded) = char::from_u32(value) {
                        result.push(decoded);
                    }
                }
            }
            Some(other) => result.push(other),
            None => result.push('\\'),
        }
    }
    result
}

fn push_hex4(output: &mut String, value: u32) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let shifts = [12u32, 8, 4, 0];
    for shift in shifts {
        output.push(HEX[((value >> shift) & 0x0f) as usize] as char);
    }
}
