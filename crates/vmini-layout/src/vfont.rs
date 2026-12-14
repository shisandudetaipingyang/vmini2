use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct GlyphBitmap<'a> {
    pub width: u16,
    pub height: u16,
    pub advance: u16,
    pub bearing_x: i16,
    pub bearing_y: i16,
    pub alpha: &'a [u8],
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    codepoint: u32,
    width: u16,
    height: u16,
    advance: u16,
    bearing_x: i16,
    bearing_y: i16,
    bitmap_offset: u32,
}

pub struct VFontAtlas {
    px_size: u16,
    ascent: u16,
    descent: u16,
    entries: Vec<Entry>,
    bitmap: Vec<u8>,
    fallback_half: Vec<u8>,
    fallback_cjk: Vec<u8>,
}

impl VFontAtlas {
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() < 16 { return Err("vfont header truncated"); }
        if &bytes[0..4] != b"VFNT" { return Err("invalid vfont magic"); }
        if u16::from_le_bytes([bytes[4], bytes[5]]) != 1 { return Err("unsupported vfont version"); }
        let px_size = u16::from_le_bytes([bytes[6], bytes[7]]);
        let ascent = u16::from_le_bytes([bytes[8], bytes[9]]);
        let descent = u16::from_le_bytes([bytes[10], bytes[11]]);
        let count = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        let table_len = count.checked_mul(18).ok_or("entry table overflow")?;
        let blob_start = 16usize.checked_add(table_len).ok_or("entry table overflow")?;
        if blob_start > bytes.len() { return Err("entry table truncated"); }
        let mut entries = Vec::with_capacity(count);
        let mut previous = None;
        for i in 0..count {
            let p = 16 + i * 18;
            let codepoint = u32::from_le_bytes([bytes[p], bytes[p+1], bytes[p+2], bytes[p+3]]);
            if let Some(prev) = previous { if codepoint <= prev { return Err("codepoints not ascending"); } }
            previous = Some(codepoint);
            let width = u16::from_le_bytes([bytes[p+4], bytes[p+5]]);
            let height = u16::from_le_bytes([bytes[p+6], bytes[p+7]]);
            let advance = u16::from_le_bytes([bytes[p+8], bytes[p+9]]);
            let bearing_x = i16::from_le_bytes([bytes[p+10], bytes[p+11]]);
            let bearing_y = i16::from_le_bytes([bytes[p+12], bytes[p+13]]);
            let bitmap_offset = u32::from_le_bytes([bytes[p+14], bytes[p+15], bytes[p+16], bytes[p+17]]);
            let size = (width as usize).checked_mul(height as usize).ok_or("bitmap size overflow")?;
            let end = (bitmap_offset as usize).checked_add(size).ok_or("bitmap range overflow")?;
            if end > bytes.len() - blob_start { return Err("bitmap out of bounds"); }
            entries.push(Entry { codepoint, width, height, advance, bearing_x, bearing_y, bitmap_offset });
        }
        Ok(Self { px_size, ascent, descent, entries, bitmap: bytes[blob_start..].to_vec(), fallback_half: vec![0; 8 * 12], fallback_cjk: vec![0; 16 * 16] })
    }

    pub fn load_file(path: &Path) -> std::io::Result<Self> { Self::parse(&fs::read(path)?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)) }

    pub fn builtin_fallback(px_size: u16) -> Self {
        let px = px_size.clamp(12, 64);
        let mut entries = Vec::new();
        let mut bitmap = Vec::new();
        for cp in 0x20u32..=0x7eu32 {
            let mut glyph = vec![0u8; 8 * 12];
            let seed = cp.wrapping_mul(0x45d9f3b);
            for y in 2..10 { for x in 1..7 { if ((seed.wrapping_add((x * 13 + y * 7) as u32) >> ((x + y) & 7)) & 1) != 0 { glyph[y * 8 + x] = 255; } } }
            if cp == 0x20 { glyph.fill(0); }
            let off = bitmap.len() as u32; bitmap.extend_from_slice(&glyph);
            entries.push(Entry { codepoint: cp, width: 8, height: 12, advance: 8, bearing_x: 0, bearing_y: 10, bitmap_offset: off });
        }
        let mut half = vec![0u8; 8 * 12];
        for y in 1..11 { half[y * 8 + 1] = 255; half[y * 8 + 6] = 255; }
        let mut cjk = vec![0u8; 16 * 16];
        for i in 1..15 { cjk[i * 16 + 1] = 255; cjk[i * 16 + 14] = 255; cjk[1 * 16 + i] = 255; cjk[14 * 16 + i] = 255; }
        let ascent = ((px as u32 * 3) >> 2) as u16;
        Self { px_size: px, ascent, descent: px.saturating_sub(ascent), entries, bitmap, fallback_half: half, fallback_cjk: cjk }
    }

    pub fn px_size(&self) -> u16 { self.px_size }
    pub fn ascent(&self) -> u16 { self.ascent }
    pub fn line_height(&self) -> u16 { self.ascent.saturating_add(self.descent) }

    pub fn glyph(&self, ch: char) -> GlyphBitmap<'_> {
        let cp = ch as u32;
        if let Ok(i) = self.entries.binary_search_by_key(&cp, |e| e.codepoint) {
            let e = self.entries[i]; let start = e.bitmap_offset as usize; let end = start + e.width as usize * e.height as usize;
            return GlyphBitmap { width: e.width, height: e.height, advance: e.advance, bearing_x: e.bearing_x, bearing_y: e.bearing_y, alpha: &self.bitmap[start..end] };
        }
        if ch.is_whitespace() { return GlyphBitmap { width: 0, height: 0, advance: 8, bearing_x: 0, bearing_y: 0, alpha: &[] }; }
        if cp >= 0x2e80 { GlyphBitmap { width: 16, height: 16, advance: 16, bearing_x: 0, bearing_y: 14, alpha: &self.fallback_cjk } }
        else { GlyphBitmap { width: 8, height: 12, advance: 8, bearing_x: 0, bearing_y: 10, alpha: &self.fallback_half } }
    }
}

pub fn encode_vfont(px_size: u16, ascent: u16, descent: u16, glyphs: &[(char, u16, u16, u16, i16, i16, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new(); out.extend_from_slice(b"VFNT"); out.extend_from_slice(&1u16.to_le_bytes()); out.extend_from_slice(&px_size.to_le_bytes()); out.extend_from_slice(&ascent.to_le_bytes()); out.extend_from_slice(&descent.to_le_bytes()); out.extend_from_slice(&(glyphs.len() as u32).to_le_bytes());
    let table = glyphs.len() * 18; let mut blob = Vec::new();
    for (ch, w, h, adv, bx, by, alpha) in glyphs { out.extend_from_slice(&(*ch as u32).to_le_bytes()); out.extend_from_slice(&w.to_le_bytes()); out.extend_from_slice(&h.to_le_bytes()); out.extend_from_slice(&adv.to_le_bytes()); out.extend_from_slice(&bx.to_le_bytes()); out.extend_from_slice(&by.to_le_bytes()); out.extend_from_slice(&((blob.len()) as u32).to_le_bytes()); blob.extend_from_slice(alpha); }
    let _ = table; out.extend_from_slice(&blob); out
}
