use vmini_core::PANEL_PIXELS;

pub const RING_SLOTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageKey {
    pub book_hash: u64,
    pub chapter_idx: u32,
    pub page_no: u32,
}

struct Slot {
    key: Option<PageKey>,
    y8: Vec<u8>,
}

pub struct PageRingCache {
    slots: Vec<Slot>,
    page_size: usize,
    active: Option<PageKey>,
    hits: u64,
    misses: u64,
}

impl PageRingCache {
    pub fn new_panel() -> Self {
        Self::with_page_size(PANEL_PIXELS)
    }

    pub fn with_page_size(page_size: usize) -> Self {
        let mut slots = Vec::with_capacity(RING_SLOTS);
        let mut index = 0;
        while index < RING_SLOTS {
            slots.push(Slot { key: None, y8: Vec::new() });
            index += 1;
        }
        Self { slots, page_size, active: None, hits: 0, misses: 0 }
    }

    pub fn set_active(&mut self, key: PageKey) {
        self.active = Some(key);
    }

    pub fn get(&mut self, key: PageKey) -> Option<&[u8]> {
        let slot = (key.page_no as usize) & (RING_SLOTS - 1);
        if self.slots[slot].key == Some(key) {
            self.hits += 1;
            Some(self.slots[slot].y8.as_slice())
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn put(&mut self, key: PageKey, data: &[u8]) -> bool {
        if data.len() != self.page_size {
            return false;
        }
        let slot = (key.page_no as usize) & (RING_SLOTS - 1);
        if self.slots[slot].key == self.active && self.active != Some(key) {
            return false;
        }
        if self.slots[slot].y8.len() != self.page_size {
            self.slots[slot].y8.resize(self.page_size, 0);
        }
        self.slots[slot].y8.copy_from_slice(data);
        self.slots[slot].key = Some(key);
        true
    }

    pub fn invalidate_all(&mut self) {
        for slot in &mut self.slots {
            slot.key = None;
        }
    }

    pub fn stats(&self) -> (u64, u64) {
        (self.hits, self.misses)
    }
}
