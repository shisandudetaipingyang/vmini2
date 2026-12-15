use std::path::PathBuf;

use crate::adapter::{CapabilitySet, ChapterPayload, HttpResponse, HttpTransport, QrChallenge,
    QrPollState, SearchHit, SyncError, SyncErrorKind, WeReadAdapter};

pub struct CurlHttpTransport {
    pub cookie_jar: PathBuf,
    pub timeout_secs: u32,
}

impl HttpTransport for CurlHttpTransport {
    fn get(&self, _url: &str, _headers: &[(&str, &str)]) -> Result<HttpResponse, SyncError> {
        Err(SyncError { kind: SyncErrorKind::NetworkOffline, message: "curl transport unavailable".into() })
    }
    fn post_json(&self, _url: &str, _body: &str, _headers: &[(&str, &str)]) -> Result<HttpResponse, SyncError> {
        Err(SyncError { kind: SyncErrorKind::NetworkOffline, message: "curl transport unavailable".into() })
    }
}

pub struct WeReadWebAdapter<T: HttpTransport> {
    transport: T,
}

impl<T: HttpTransport> WeReadWebAdapter<T> {
    pub fn new(transport: T) -> Self { Self { transport } }

    pub fn map_http_status(status: u16, body: &str) -> Option<SyncErrorKind> {
        if status == 401 || status == 403 { Some(SyncErrorKind::AuthExpired) }
        else if status == 429 { Some(SyncErrorKind::RateLimit) }
        else if body.contains("encrypted") || body.contains("drm") { Some(SyncErrorKind::ContentNeedsRelay) }
        else if status >= 500 { Some(SyncErrorKind::NetworkOffline) }
        else { None }
    }

    fn unavailable<R>(&self) -> Result<R, SyncError> {
        let _ = &self.transport;
        Err(SyncError { kind: SyncErrorKind::NetworkOffline, message: "WeRead web endpoint unavailable".into() })
    }
}

impl<T: HttpTransport> WeReadAdapter for WeReadWebAdapter<T> {
    fn name(&self) -> &'static str { "weread-web" }
    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet { qr_login: true, shelf: true, chapter_plain: true, thoughts_read: true,
            thoughts_write: true, search_online: true, relay_fallback: true }
    }
    fn start_qr_login(&mut self) -> Result<QrChallenge, SyncError> { self.unavailable() }
    fn poll_qr_login(&mut self, _uid: &str) -> Result<QrPollState, SyncError> { self.unavailable() }
    fn fetch_shelf(&mut self) -> Result<Vec<vmini_cache::BookMeta>, SyncError> { self.unavailable() }
    fn fetch_chapter(&mut self, _book_id: &str, _chapter_idx: u32) -> Result<ChapterPayload, SyncError> { self.unavailable() }
    fn fetch_thoughts(&mut self, _book_id: &str, _chapter_idx: u32) -> Result<Vec<vmini_cache::ThoughtNote>, SyncError> { self.unavailable() }
    fn push_mutation(&mut self, _op: &vmini_cache::MutationOp) -> Result<(), SyncError> { self.unavailable() }
    fn search_books(&mut self, _query: &str) -> Result<Vec<SearchHit>, SyncError> { self.unavailable() }
}
