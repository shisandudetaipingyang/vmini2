use std::{io, path::{Path, PathBuf}, sync::mpsc, thread};
use vmini_core::{PANEL_PIXELS, Waveform};
use vmini_input::InputEvent;
use vmini_cache::{LocalStore, BookMeta, PageRingCache, save_snapshot_atomic, load_snapshot};
use vmini_layout::{VFontAtlas, LayoutConfig, PageLayout, parse_weread_html, paginate, render_page_y8};
use vmini_ime::{ImeAction, ImeState};
use crate::power::PowerController;
use crate::render::{draw_bookshelf, draw_thoughts_drawer, draw_search, draw_settings, draw_qr_login, draw_sleep};
use crate::weread::{SyncMsg, WeReadClient};

fn load_best_font(data_dir: &Path) -> VFontAtlas {
    let candidates = [
        data_dir.join("default.vfont"),
        PathBuf::from("/mnt/us/vmini2/fonts/default.vfont"),
        PathBuf::from("/mnt/base-us/vmini2/fonts/default.vfont"),
    ];
    for p in &candidates {
        if let Ok(f) = VFontAtlas::load_file(p) {
            eprintln!("[vmini-ui] loaded font: {}", p.display());
            return f;
        }
    }
    VFontAtlas::builtin_fallback(28)
}

pub enum Screen { Bookshelf, Reader, ThoughtsDrawer, Search, QrLogin, Settings, Sleep }
pub struct FrameDecision { pub force_waveform: Option<Waveform>, pub full_hint: bool, pub exit_requested: bool }
pub struct ReaderApp {
    store: LocalStore, data_dir: PathBuf, dry_run: bool, screen: Screen, frame: Vec<u8>,
    font: VFontAtlas, pages: PageRingCache, layout: Vec<PageLayout>, page: usize,
    book: Option<String>, ime: ImeState, power: PowerController, sleeping: bool,
    status: String, qr_payload: String, search_query: String, search_results: Vec<BookMeta>,
    tx: mpsc::Sender<SyncMsg>, rx: mpsc::Receiver<SyncMsg>,
}
impl ReaderApp {
    pub fn new(data_dir: &Path, dry_run: bool) -> io::Result<Self> {
        let mut store = LocalStore::open(data_dir)?;
        if store.books().is_empty() {
            store.upsert_book(BookMeta { book_id: "book_santi".into(), title: "Santi".into(), author: String::new(), chapter_count: 1, cur_chapter: 0, cur_page: 0, updated_at: 0 });
            store.upsert_book(BookMeta { book_id: "book_sapiens".into(), title: "Sapiens".into(), author: String::new(), chapter_count: 1, cur_chapter: 0, cur_page: 0, updated_at: 0 });
            let html = "<p>欢迎阅读演示章节。愿你在文字中发现新的世界。</p>";
            store.save_chapter_blob("book_santi", 0, html)?;
            store.save_chapter_blob("book_sapiens", 0, html)?;
        }
        let (tx, rx) = mpsc::channel();
        let font = load_best_font(data_dir);
        let has_ck = WeReadClient::new(data_dir).has_cookies();
        let status = if has_ck { "SYNCING".into() } else { "TAP QR".into() };
        let mut app = Self { store, data_dir: data_dir.into(), dry_run, screen: Screen::Bookshelf,
            frame: vec![255; PANEL_PIXELS], font, pages: PageRingCache::new_panel(),
            layout: Vec::new(), page: 0, book: None, ime: ImeState::default(), power: PowerController::new(dry_run), sleeping: false,
            status, qr_payload: String::new(), search_query: String::new(), search_results: Vec::new(), tx, rx };
        let snap = data_dir.join("last_page.vms1");
        if snap.exists() { app.frame = load_snapshot(&snap)?.into_iter().take(PANEL_PIXELS).collect(); app.frame.resize(PANEL_PIXELS, 255); }
        else { app.render_current(); }
        if !dry_run && has_ck { app.spawn_sync_shelf(); }
        Ok(app)
    }
    fn spawn_sync_shelf(&self) {
        let (dir, tx) = (self.data_dir.clone(), self.tx.clone());
        thread::spawn(move || {
            match WeReadClient::new(&dir).fetch_shelf() {
                Ok(books) => { let _ = tx.send(SyncMsg::ShelfReady(books)); }
                Err(e) => { let _ = tx.send(SyncMsg::Status(if e.contains("expired") { "RE-LOGIN".into() } else { "OFFLINE".into() })); }
            }
        });
    }
    fn spawn_qr_login(&mut self) {
        self.qr_payload = "LOADING QR...".into();
        if self.dry_run { return; }
        let (dir, tx) = (self.data_dir.clone(), self.tx.clone());
        thread::spawn(move || {
            let cli = WeReadClient::new(&dir);
            match cli.start_qr_login() {
                Ok((uid, url)) => {
                    let _ = tx.send(SyncMsg::QrReady { uid: uid.clone(), url });
                    match cli.wait_and_complete_login(&uid) {
                        Ok(()) => { let _ = tx.send(SyncMsg::LoginOk); if let Ok(b) = cli.fetch_shelf() { let _ = tx.send(SyncMsg::ShelfReady(b)); } }
                        Err(e) => { let _ = tx.send(SyncMsg::LoginErr(e)); }
                    }
                }
                Err(_) => { let _ = tx.send(SyncMsg::LoginErr("NET ERR: CHECK WIFI".into())); }
            }
        });
    }
    fn spawn_search(&mut self, query: String) {
        self.search_query = query.clone();
        self.search_results = self.store.search_local_books(&query).into_iter().cloned().collect();
        if self.dry_run || query.trim().is_empty() { return; }
        let (dir, tx) = (self.data_dir.clone(), self.tx.clone());
        thread::spawn(move || { if let Ok(res) = WeReadClient::new(&dir).search_books(&query) { let _ = tx.send(SyncMsg::SearchReady(res)); } });
    }
    fn spawn_fetch_chapter(&self, book_id: String, chapter_idx: u32) {
        if self.dry_run { return; }
        let (dir, tx) = (self.data_dir.clone(), self.tx.clone());
        thread::spawn(move || { if let Ok(html) = WeReadClient::new(&dir).fetch_book_content(&book_id, chapter_idx) { let _ = tx.send(SyncMsg::ChapterReady { book_id, chapter_idx, html }); } });
    }
    pub fn poll_sync(&mut self) -> Option<FrameDecision> {
        let mut dirty = false;
        while let Ok(msg) = self.rx.try_recv() {
            dirty = true;
            match msg {
                SyncMsg::Status(s) => self.status = s,
                SyncMsg::QrReady { url, .. } => self.qr_payload = url,
                SyncMsg::LoginOk => { self.status = "LOGGED IN".into(); self.screen = Screen::Bookshelf; }
                SyncMsg::LoginErr(e) => self.qr_payload = e,
                SyncMsg::ShelfReady(books) => { for b in books { self.store.upsert_book(b); } let _ = self.store.flush_idle(); self.status = "WEREAD OK".into(); }
                SyncMsg::SearchReady(res) => { if !res.is_empty() { self.search_results = res; } }
                SyncMsg::ChapterReady { book_id, chapter_idx, html } => {
                    let _ = self.store.save_chapter_blob(&book_id, chapter_idx, &html);
                    if self.book.as_deref() == Some(book_id.as_str()) { self.layout = paginate(&parse_weread_html(&html), &self.font, &LayoutConfig::default()); self.page = 0; }
                }
            }
        }
        if dirty { Some(self.render_current()) } else { None }
    }
    pub fn screen(&self) -> &Screen { &self.screen }
    pub fn is_sleeping(&self) -> bool { self.sleeping }
    pub fn frame_y8(&self) -> &[u8] { &self.frame }
    pub fn cur_page(&self) -> usize { self.page }
    pub fn open_book(&mut self, id: &str) -> io::Result<()> {
        let html = match self.store.load_chapter_blob(id, 0) {
            Ok(h) => h,
            Err(_) => { self.spawn_fetch_chapter(id.to_string(), 0); "<p>Loading WeRead chapter...</p>".into() }
        };
        let blocks = parse_weread_html(&html);
        self.layout = paginate(&blocks, &self.font, &LayoutConfig::default());
        self.pages = PageRingCache::new_panel(); self.book = Some(id.into()); self.page = 0; self.screen = Screen::Reader; Ok(())
    }
    pub fn handle_event(&mut self, ev: InputEvent) -> FrameDecision {
        if matches!(ev, InputEvent::PowerKey) { self.sleeping = !self.sleeping; self.screen = if self.sleeping { Screen::Sleep } else { Screen::Bookshelf }; let _ = self.store.flush_idle(); let _ = save_snapshot_atomic(&self.data_dir.join("last_page.vms1"), &self.frame); return FrameDecision { force_waveform: Some(Waveform::Gc16), full_hint: true, exit_requested: false }; }
        if self.sleeping { return FrameDecision { force_waveform: Some(Waveform::Gl16), full_hint: false, exit_requested: false }; }
        if self.ime.active {
            if let InputEvent::Tap { x, y } = ev {
                match self.ime.handle_tap(x, y) {
                    ImeAction::CommitText(q) => self.spawn_search(q),
                    ImeAction::Cancel => { if matches!(self.screen, Screen::Search) && self.search_results.is_empty() { self.screen = Screen::Bookshelf; } }
                    _ => {}
                }
                return self.render_current();
            }
        }
        match (&self.screen, ev) {
            (Screen::Bookshelf, InputEvent::Tap { x, y }) if y >= 1320 => {
                if x < 268 { self.screen = Screen::Search; self.ime.open("Search", &self.search_query.clone()); }
                else if x < 536 { self.screen = Screen::QrLogin; self.spawn_qr_login(); }
                else if x < 804 { self.screen = Screen::Settings; }
                else {
                    let _ = self.store.flush_idle();
                    let _ = save_snapshot_atomic(&self.data_dir.join("last_page.vms1"), &self.frame);
                    return FrameDecision { force_waveform: None, full_hint: false, exit_requested: true };
                }
            }
            (Screen::Bookshelf, InputEvent::Tap { y, .. }) if (136..1300).contains(&y) => {
                let idx = ((y - 136) / 204) as usize;
                let id = self.store.books().get(idx).map(|b| b.book_id.clone());
                if let Some(id) = id { let _ = self.open_book(&id); }
            }
            (Screen::Search, InputEvent::Tap { y, .. }) if (150..250).contains(&y) => { self.ime.open("Search", &self.search_query.clone()); }
            (Screen::Search, InputEvent::Tap { y, .. }) if (290..1130).contains(&y) => {
                let idx = ((y - 290) / 120) as usize;
                if let Some(b) = self.search_results.get(idx).cloned() { let id = b.book_id.clone(); self.store.upsert_book(b); let _ = self.open_book(&id); }
            }
            (Screen::Reader, InputEvent::Swipe { dx, .. }) => { if dx < 0 { self.page = self.page.saturating_add(1).min(self.layout.len().saturating_sub(1)); } else { self.page = self.page.saturating_sub(1); } },
            (Screen::Reader, InputEvent::Tap { y, .. }) if y >= 1240 => self.screen = Screen::ThoughtsDrawer,
            (Screen::Reader, InputEvent::Tap { x, .. }) if x >= 720 => { self.page = self.page.saturating_add(1).min(self.layout.len().saturating_sub(1)); }
            (Screen::Reader, InputEvent::Tap { x, .. }) if x <= 350 => { self.page = self.page.saturating_sub(1); }
            (Screen::Reader, InputEvent::Tap { .. }) => self.screen = Screen::Settings,
            (Screen::Settings, InputEvent::Tap { x, y }) => {
                if y < 290 { let current = self.font.px_size(); let next = if x >= 536 { current.saturating_add(2) } else { current.saturating_sub(2) }; self.font = VFontAtlas::builtin_fallback(next); self.pages.invalidate_all(); }
                else if y < 450 { self.power.adjust_frontlight(if x >= 536 { 2 } else { -2 }); }
                else if y < 610 { self.power.toggle_wifi(); }
                else if y < 770 { self.screen = Screen::Bookshelf; }
                else if y < 930 { let _ = self.store.flush_idle(); let _ = save_snapshot_atomic(&self.data_dir.join("last_page.vms1"), &self.frame); return FrameDecision { force_waveform: None, full_hint: false, exit_requested: true }; }
            }
            (Screen::ThoughtsDrawer, InputEvent::Tap { y, .. }) if y < 120 || y >= 1300 => self.screen = Screen::Reader,
            (Screen::Search | Screen::QrLogin, InputEvent::Tap { y, .. }) if y < 120 || y >= 1300 => self.screen = Screen::Bookshelf,
            _ => {}
        } self.render_current()
    }
    pub fn render_current(&mut self) -> FrameDecision {
        self.frame.fill(255);
        let books = self.store.books();
        let search_titles: Vec<String> = self.search_results.iter().map(|b| b.title.clone()).collect();
        match self.screen {
            Screen::Bookshelf => draw_bookshelf(&mut self.frame, &self.font, &books, &self.status, self.power.battery_percent()),
            Screen::ThoughtsDrawer => draw_thoughts_drawer(&mut self.frame, &self.font, &[]),
            Screen::Search => draw_search(&mut self.frame, &self.font, &self.search_query, &search_titles),
            Screen::Settings => draw_settings(&mut self.frame, &self.font, self.font.px_size(), self.power.frontlight(), self.power.wifi_enabled()),
            Screen::QrLogin => draw_qr_login(&mut self.frame, &self.font, &self.qr_payload),
            Screen::Sleep => draw_sleep(&mut self.frame, &self.font, "Sleeping"),
            Screen::Reader => { if let Some(p) = self.layout.get(self.page) { render_page_y8(p, &self.font, &[], &mut self.frame); } }
        }
        if self.ime.active { self.ime.render_to_y8(&mut self.frame); }
        if matches!(self.screen, Screen::Reader) {
            FrameDecision { force_waveform: Some(Waveform::Du), full_hint: false, exit_requested: false }
        } else {
            FrameDecision { force_waveform: Some(Waveform::Gc16), full_hint: true, exit_requested: false }
        }
    }
}
