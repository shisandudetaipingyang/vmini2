use vmini_core::{Rect, PANEL_HEIGHT, PANEL_WIDTH};

use crate::html::{BlockKind, TextBlock};
use crate::vfont::VFontAtlas;

#[derive(Clone, Copy, Debug)]
pub struct LayoutConfig {
    pub margin_x: u32,
    pub margin_y: u32,
    pub paragraph_gap: u32,
    pub heading_gap: u32,
    pub image_gap: u32,
    pub max_lines: u32,
    pub badge_size: u32,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self { margin_x: 64, margin_y: 72, paragraph_gap: 28, heading_gap: 36, image_gap: 24, max_lines: 0, badge_size: 20 }
    }
}

#[derive(Clone, Debug)]
pub struct GlyphSpan {
    pub rect: Rect,
    pub char_start: u32,
    pub char_end: u32,
    pub ch: char,
}

#[derive(Clone, Debug)]
pub struct ThoughtBadge {
    pub rect: Rect,
    pub char_start: u32,
    pub thought_count: u16,
}

#[derive(Clone, Debug)]
pub struct PageLayout {
    pub bounds: Rect,
    pub glyphs: Vec<GlyphSpan>,
    pub images: Vec<Rect>,
    pub badges: Vec<ThoughtBadge>,
}

impl PageLayout {
    pub fn hit_test(&self, x: u32, y: u32) -> Option<u32> {
        for g in &self.glyphs {
            if x >= g.rect.x && y >= g.rect.y && x < g.rect.x.saturating_add(g.rect.w) && y < g.rect.y.saturating_add(g.rect.h) {
                return Some(g.char_start);
            }
        }
        None
    }

    pub fn hit_test_badge(&self, x: u32, y: u32) -> Option<&ThoughtBadge> {
        self.badges.iter().find(|b| x >= b.rect.x && y >= b.rect.y && x < b.rect.x.saturating_add(b.rect.w) && y < b.rect.y.saturating_add(b.rect.h))
    }

    pub fn has_images(&self) -> bool { !self.images.is_empty() }
}

fn forbidden_head(ch: char) -> bool { "，。！？；：、）】』》〉〕］)」』’”".contains(ch) }
fn forbidden_tail(ch: char) -> bool { "（【『《〈〔［(「『‘“".contains(ch) }
fn is_break(ch: char) -> bool { ch == '\n' || ch == '\r' }

pub fn paginate(blocks: &[TextBlock], font: &VFontAtlas, cfg: &LayoutConfig) -> Vec<PageLayout> {
    let mut pages = Vec::new();
    let mut page = PageLayout { bounds: Rect { x: 0, y: 0, w: PANEL_WIDTH, h: PANEL_HEIGHT }, glyphs: Vec::new(), images: Vec::new(), badges: Vec::new() };
    let line_h = u32::from(font.line_height());
    let mut x = cfg.margin_x;
    let mut y = cfg.margin_y;
    let right = PANEL_WIDTH.saturating_sub(cfg.margin_x);
    let bottom = PANEL_HEIGHT.saturating_sub(cfg.margin_y);
    let mut lines = 0u32;
    let new_page = |pages: &mut Vec<PageLayout>, page: &mut PageLayout, x0: &mut u32, y0: &mut u32, n: &mut u32| {
        pages.push(page.clone());
        page.glyphs.clear(); page.images.clear(); page.badges.clear();
        *x0 = cfg.margin_x; *y0 = cfg.margin_y; *n = 0;
    };
    for block in blocks {
        match &block.kind {
            BlockKind::Image { width, height, .. } => {
                let w = (*width).min(PANEL_WIDTH.saturating_sub(cfg.margin_x.saturating_mul(2)));
                let h = *height;
                if y.saturating_add(h) > bottom && !page.glyphs.is_empty() { new_page(&mut pages, &mut page, &mut x, &mut y, &mut lines); }
                page.images.push(Rect { x: cfg.margin_x, y, w, h });
                y = y.saturating_add(h).saturating_add(cfg.image_gap); x = cfg.margin_x;
            }
            BlockKind::Heading(level) => {
                y = y.saturating_add(if *level > 0 { cfg.heading_gap } else { 0 }); x = cfg.margin_x;
                for (i, ch) in block.text.chars().enumerate() {
                    if y.saturating_add(line_h) > bottom || (cfg.max_lines != 0 && lines >= cfg.max_lines) { new_page(&mut pages, &mut page, &mut x, &mut y, &mut lines); }
                    let g = font.glyph(ch); let adv = u32::from(g.advance);
                    if x.saturating_add(adv) > right && x > cfg.margin_x { y = y.saturating_add(line_h); x = cfg.margin_x; lines = lines.saturating_add(1); }
                    page.glyphs.push(GlyphSpan { rect: Rect { x, y, w: u32::from(g.width), h: u32::from(g.height) }, char_start: block.char_start.saturating_add(i as u32), char_end: block.char_start.saturating_add(i as u32).saturating_add(1), ch }); x = x.saturating_add(adv);
                }
                y = y.saturating_add(line_h).saturating_add(cfg.paragraph_gap); x = cfg.margin_x; lines = lines.saturating_add(1);
            }
            BlockKind::Paragraph | BlockKind::BlockQuote => {
                let mut chars = block.text.chars().peekable(); let mut idx = 0u32;
                while let Some(ch) = chars.next() {
                    if is_break(ch) { y = y.saturating_add(line_h); x = cfg.margin_x; lines = lines.saturating_add(1); continue; }
                    let g = font.glyph(ch); let adv = u32::from(g.advance);
                    if x.saturating_add(adv) > right || (forbidden_head(ch) && x == cfg.margin_x) {
                        if forbidden_tail(ch) { /* retain the character on the next line when possible */ }
                        y = y.saturating_add(line_h); x = cfg.margin_x; lines = lines.saturating_add(1);
                    }
                    if y.saturating_add(line_h) > bottom || (cfg.max_lines != 0 && lines >= cfg.max_lines) { new_page(&mut pages, &mut page, &mut x, &mut y, &mut lines); }
                    page.glyphs.push(GlyphSpan { rect: Rect { x, y, w: u32::from(g.width), h: u32::from(g.height) }, char_start: block.char_start.saturating_add(idx), char_end: block.char_start.saturating_add(idx).saturating_add(1), ch }); x = x.saturating_add(adv); idx = idx.saturating_add(1);
                }
                if block.thought_count > 0 { page.badges.push(ThoughtBadge { rect: Rect { x: x.min(right.saturating_sub(cfg.badge_size)), y, w: cfg.badge_size, h: cfg.badge_size }, char_start: block.char_start, thought_count: block.thought_count }); }
                y = y.saturating_add(line_h).saturating_add(cfg.paragraph_gap); x = cfg.margin_x; lines = lines.saturating_add(1);
            }
        }
    }
    pages.push(page);
    pages
}

pub fn render_page_y8(page: &PageLayout, font: &VFontAtlas, highlights: &[(u32, u32)], out_y8: &mut [u8]) {
    for p in out_y8.iter_mut() { *p = 0xFF; }
    let width = PANEL_WIDTH as usize;
    let ascent = i32::from(font.ascent());
    for g in &page.glyphs {
        let bm = font.glyph(g.ch); let mut row = 0u32;
        let base_x = (g.rect.x as i32).saturating_add(i32::from(bm.bearing_x));
        let base_y = (g.rect.y as i32).saturating_add(ascent.saturating_sub(i32::from(bm.bearing_y)));
        while row < u32::from(bm.height) {
            let mut col = 0u32;
            while col < u32::from(bm.width) {
                let ox_i = base_x.saturating_add(col as i32);
                let oy_i = base_y.saturating_add(row as i32);
                if ox_i >= 0 && oy_i >= 0 && (ox_i as usize) < width {
                    let at = (oy_i as usize).saturating_mul(width).saturating_add(ox_i as usize);
                    if at < out_y8.len() {
                        let a = u16::from(bm.alpha[(row as usize).saturating_mul(bm.width as usize).saturating_add(col as usize)]);
                        if a == 255 {
                            out_y8[at] = 0;
                        } else if a > 0 {
                            let t = u16::from(out_y8[at]).saturating_mul(255u16.saturating_sub(a));
                            out_y8[at] = ((t.saturating_add(t >> 8).saturating_add(1)) >> 8) as u8;
                        }
                    }
                }
                col = col.saturating_add(1);
            }
            row = row.saturating_add(1);
        }
        for &(a, b) in highlights { if g.char_start < b && g.char_end > a { let yy = g.rect.y.saturating_add(g.rect.h.saturating_sub(1)) as usize; let start = g.rect.x as usize; let end = g.rect.x.saturating_add(g.rect.w) as usize; for xx in start..end { let at = yy.saturating_mul(width).saturating_add(xx); if at < out_y8.len() { out_y8[at] = 0; } } } }
    }
    for r in &page.images { draw_box(*r, out_y8, width, 16); }
    for b in &page.badges { draw_box(b.rect, out_y8, width, 0); }
}

fn draw_box(r: Rect, out: &mut [u8], width: usize, shade: u8) { if r.w == 0 || r.h == 0 { return; } let x1 = r.x.saturating_add(r.w).saturating_sub(1); let y1 = r.y.saturating_add(r.h).saturating_sub(1); let mut x = r.x; while x <= x1 { put(out, width, x, r.y, shade); put(out, width, x, y1, shade); x = x.saturating_add(1); } let mut y = r.y; while y <= y1 { put(out, width, r.x, y, shade); put(out, width, x1, y, shade); y = y.saturating_add(1); } }
fn put(out: &mut [u8], width: usize, x: u32, y: u32, v: u8) { let at = (y as usize).saturating_mul(width).saturating_add(x as usize); if at < out.len() { out[at] = v; } }
