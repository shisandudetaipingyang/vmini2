pub const PANEL_WIDTH: u32 = 1072;
pub const PANEL_HEIGHT: u32 = 1448;
pub const PANEL_PIXELS: usize = 1072 * 1448;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub const fn new(x: u32, y: u32, w: u32, h: u32) -> Self { Self { x, y, w, h } }
    pub const fn full_panel() -> Self { Self::new(0, 0, PANEL_WIDTH, PANEL_HEIGHT) }
    pub const fn is_empty(self) -> bool { self.w == 0 || self.h == 0 }
    pub const fn area(self) -> u64 { (self.w as u64) * (self.h as u64) }
    pub const fn right(self) -> u32 { self.x.saturating_add(self.w) }
    pub const fn bottom(self) -> u32 { self.y.saturating_add(self.h) }
    pub fn clamp_to_panel(self) -> Self {
        let x = self.x.min(PANEL_WIDTH);
        let y = self.y.min(PANEL_HEIGHT);
        let right = self.right().min(PANEL_WIDTH);
        let bottom = self.bottom().min(PANEL_HEIGHT);
        Self::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
    }
    pub fn union(self, other: Self) -> Self {
        if self.is_empty() { return other; }
        if other.is_empty() { return self; }
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
    }
    pub const fn contains(self, px: u32, py: u32) -> bool {
        px >= self.x && py >= self.y && px < self.right() && py < self.bottom()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform { Du, Du4, Gl16, Gc16 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefreshRequest {
    pub region: Rect,
    pub waveform: Waveform,
    pub full_update: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookId(pub String);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterId(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncErrorKind { AuthExpired, RateLimit, SchemaChanged, DeviceBlocked, ContentDenied, ContentNeedsRelay, NetworkOffline }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonicalEvent {
    ShelfUpdated,
    ChapterAvailable { book_id: BookId, chapter_id: ChapterId },
    ProgressChanged { book_id: BookId },
    AnnotationsUpdated { book_id: BookId, chapter_id: ChapterId },
    SyncError { kind: SyncErrorKind, detail: String },
}
