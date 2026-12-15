use std::{io, path::{Path, PathBuf}};
use vmini_core::{PANEL_PIXELS, Waveform};
use vmini_input::InputEvent;
use vmini_cache::{LocalStore, BookMeta, PageRingCache, save_snapshot_atomic, load_snapshot};
use vmini_layout::{VFontAtlas, LayoutConfig, PageLayout, parse_weread_html, paginate, render_page_y8};
use vmini_ime::ImeState;
use crate::power::PowerController;
use crate::render::{draw_bookshelf, draw_thoughts_drawer, draw_search, draw_settings, draw_qr_login, draw_sleep};

pub enum Screen { Bookshelf, Reader, ThoughtsDrawer, Search, QrLogin, Settings, Sleep }
pub struct FrameDecision { pub force_waveform: Option<Waveform>, pub full_hint: bool, pub exit_requested: bool }
pub struct ReaderApp {
    store: LocalStore, data_dir: PathBuf, dry_run: bool, screen: Screen, frame: Vec<u8>,
    font: VFontAtlas, pages: PageRingCache, layout: Vec<PageLayout>, page: usize,
    book: Option<String>, ime: ImeState, power: PowerController, sleeping: bool,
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
        let mut app = Self { store, data_dir: data_dir.into(), dry_run, screen: Screen::Bookshelf,
            frame: vec![255; PANEL_PIXELS], font: VFontAtlas::builtin_fallback(28), pages: PageRingCache::new_panel(),
            layout: Vec::new(), page: 0, book: None, ime: ImeState::default(), power: PowerController::new(dry_run), sleeping: false };
        let snap = data_dir.join("last_page.vms1");
        if snap.exists() { app.frame = load_snapshot(&snap)?.into_iter().take(PANEL_PIXELS).collect(); app.frame.resize(PANEL_PIXELS, 255); }
        else { app.render_current(); }
        Ok(app)
    }
    pub fn screen(&self) -> &Screen { &self.screen }
    pub fn is_sleeping(&self) -> bool { self.sleeping }
    pub fn frame_y8(&self) -> &[u8] { &self.frame }
    pub fn cur_page(&self) -> usize { self.page }
    pub fn open_book(&mut self, id: &str) -> io::Result<()> {
        let html = self.store.load_chapter_blob(id, 0)?;
        let blocks = parse_weread_html(&html);
        self.layout = paginate(&blocks, &self.font, &LayoutConfig::default());
        self.pages = PageRingCache::new_panel(); self.book = Some(id.into()); self.page = 0; self.screen = Screen::Reader; Ok(())
    }
    pub fn handle_event(&mut self, ev: InputEvent) -> FrameDecision {
        if matches!(ev, InputEvent::PowerKey) { self.sleeping = !self.sleeping; self.screen = if self.sleeping { Screen::Sleep } else { Screen::Bookshelf }; let _ = self.store.flush_idle(); let _ = save_snapshot_atomic(&self.data_dir.join("last_page.vms1"), &self.frame); return FrameDecision { force_waveform: Some(Waveform::Gc16), full_hint: true, exit_requested: false }; }
        if self.sleeping { return FrameDecision { force_waveform: Some(Waveform::Gl16), full_hint: false, exit_requested: false }; }
        if self.ime.active { if let InputEvent::Tap { x, y } = ev { let _ = self.ime.handle_tap(x, y); return self.render_current(); } }
        match (&self.screen, ev) {
            (Screen::Bookshelf, InputEvent::Tap { x, y }) if y >= 1320 => {
                if x < 268 { self.screen = Screen::Search; }
                else if x < 536 { self.screen = Screen::QrLogin; }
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
        match self.screen {
            Screen::Bookshelf => draw_bookshelf(&mut self.frame, &self.font, &books, "Bookshelf", self.power.battery_percent()),
            Screen::ThoughtsDrawer => draw_thoughts_drawer(&mut self.frame, &self.font, &[]),
            Screen::Search => draw_search(&mut self.frame, &self.font, "", &[]),
            Screen::Settings => draw_settings(&mut self.frame, &self.font, self.font.px_size(), self.power.frontlight(), self.power.wifi_enabled()),
            Screen::QrLogin => draw_qr_login(&mut self.frame, &self.font, "vmini"),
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
