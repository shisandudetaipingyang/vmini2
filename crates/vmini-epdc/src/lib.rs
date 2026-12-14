pub mod adaptive;
pub mod mxcfb;
#[cfg(target_os = "linux")]
pub mod fb0;
#[cfg(target_os = "linux")]
pub use fb0::Fb0EpdcSink;

pub use vmini_core::{PANEL_HEIGHT, PANEL_PIXELS, PANEL_WIDTH, Rect, RefreshRequest, Waveform};
use vmini_neon::{blue_noise_dither_row, has_high_gray_variance, hash_y8_row};

pub trait EpdcSink {
    fn present_rect(&mut self, shadow_y8: &[u8], stride: usize, req: &RefreshRequest) -> std::io::Result<u32>;
}

pub struct SimEpdcSink {
    pub history: Vec<RefreshRequest>,
}

impl SimEpdcSink {
    pub fn new() -> Self { Self { history: Vec::new() } }
}

impl EpdcSink for SimEpdcSink {
    fn present_rect(&mut self, _shadow_y8: &[u8], _stride: usize, req: &RefreshRequest) -> std::io::Result<u32> {
        self.history.push(req.clone());
        Ok(0)
    }
}

pub fn save_pgm(path: &std::path::Path, shadow_y8: &[u8]) -> std::io::Result<()> {
    if shadow_y8.len() != PANEL_PIXELS {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "bad framebuffer length"));
    }
    let mut f = std::fs::File::create(path)?;
    use std::io::Write;
    f.write_all(b"P5\n1072 1448\n255\n")?;
    f.write_all(shadow_y8)
}

pub struct EpdcCompositor<S: EpdcSink> {
    shadow_y8: Vec<u8>,
    dither_y8: Vec<u8>,
    row_hashes: Vec<[u32; 4]>,
    scheduler: adaptive::AdaptiveScheduler,
    sink: S,
}

impl<S: EpdcSink> EpdcCompositor<S> {
    pub fn new(sink: S) -> Self {
        let white = vec![0xFFu8; PANEL_WIDTH as usize];
        Self {
            shadow_y8: vec![0xFF; PANEL_PIXELS],
            dither_y8: vec![0xFF; PANEL_PIXELS],
            row_hashes: vec![hash_y8_row(&white); PANEL_HEIGHT as usize],
            scheduler: Default::default(),
            sink,
        }
    }
    pub fn sink(&self) -> &S { &self.sink }
    pub fn sink_mut(&mut self) -> &mut S { &mut self.sink }
    pub fn scheduler(&self) -> &adaptive::AdaptiveScheduler { &self.scheduler }
    pub fn shadow(&self) -> &[u8] { &self.shadow_y8 }
    pub fn dithered(&self) -> &[u8] { &self.dither_y8 }
    pub fn canvas_mut(&mut self) -> &mut [u8] { &mut self.shadow_y8 }
    pub fn clear(&mut self, val: u8) { self.shadow_y8.fill(val); }
    pub fn fill_rect(&mut self, rect: Rect, val: u8) {
        let x0 = rect.x.min(PANEL_WIDTH) as usize;
        let y0 = rect.y.min(PANEL_HEIGHT) as usize;
        let x1 = rect.x.saturating_add(rect.w).min(PANEL_WIDTH) as usize;
        let y1 = rect.y.saturating_add(rect.h).min(PANEL_HEIGHT) as usize;
        for y in y0..y1 { self.shadow_y8[y * PANEL_WIDTH as usize + x0..y * PANEL_WIDTH as usize + x1].fill(val); }
    }
    pub fn draw_rect_border(&mut self, rect: Rect, thickness: u32, val: u8) {
        if thickness == 0 { return; }
        self.fill_rect(Rect::new(rect.x, rect.y, rect.w, thickness.min(rect.h)), val);
        self.fill_rect(Rect::new(rect.x, rect.y.saturating_add(rect.h.saturating_sub(thickness)), rect.w, thickness.min(rect.h)), val);
        self.fill_rect(Rect::new(rect.x, rect.y, thickness.min(rect.w), rect.h), val);
        self.fill_rect(Rect::new(rect.x.saturating_add(rect.w.saturating_sub(thickness)), rect.y, thickness.min(rect.w), rect.h), val);
    }
    pub fn commit(&mut self, force_waveform: Option<Waveform>, full_hint: bool) -> std::io::Result<Option<(RefreshRequest, u32)>> {
        let mut staged = Vec::new(); let mut min_y = PANEL_HEIGHT as usize; let mut max_y = 0usize; let mut has_image = false;
        for y in 0..PANEL_HEIGHT as usize {
            let row = &self.shadow_y8[y * PANEL_WIDTH as usize..(y + 1) * PANEL_WIDTH as usize];
            let h = hash_y8_row(row);
            if h == self.row_hashes[y] { continue; }
            let drow = &mut self.dither_y8[y * PANEL_WIDTH as usize..(y + 1) * PANEL_WIDTH as usize];
            drow.copy_from_slice(row);
            if has_high_gray_variance(row) { has_image = true; blue_noise_dither_row(drow, y); }
            min_y = min_y.min(y); max_y = max_y.max(y); staged.push((y, h));
        }
        if staged.is_empty() { return Ok(None); }
        let dirty = Rect::new(0, min_y as u32, PANEL_WIDTH, (max_y - min_y + 1) as u32);
        let req = self.scheduler.choose_refresh(dirty, has_image, force_waveform, full_hint);
        let elapsed = self.sink.present_rect(&self.dither_y8, PANEL_WIDTH as usize, &req)?;
        for (y, h) in staged { self.row_hashes[y] = h; }
        self.scheduler.record_duration_us(req.waveform, elapsed);
        Ok(Some((req, elapsed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn mxcfb_abi_sizes() { assert_eq!(std::mem::size_of::<mxcfb::MxcfbUpdateData>(), 72); assert_eq!(std::mem::size_of::<mxcfb::MxcfbMarkerData>(), 8); assert_eq!(std::mem::size_of::<mxcfb::MxcfbRect>(), 16); }
    #[test] fn dirty_row_diff_and_noop_second_commit() { let mut c = EpdcCompositor::new(SimEpdcSink::new()); c.fill_rect(Rect::new(1,1,1,1), 0); assert_eq!(c.commit(None,false).unwrap().unwrap().0.waveform, Waveform::Du); assert!(c.commit(None,false).unwrap().is_none()); }
    #[test] fn image_region_triggers_gl16_without_mutating_shadow() { let mut c = EpdcCompositor::new(SimEpdcSink::new()); c.fill_rect(Rect::new(0,0,128,32),127); let (req, _) = c.commit(None, false).unwrap().unwrap(); assert_eq!(req.waveform, Waveform::Gl16); assert_eq!(c.shadow()[0],127); assert_eq!(c.dithered()[0] >> 4,c.dithered()[0]&15); }
    #[test] fn save_pgm_rejects_bad_len() { assert_eq!(save_pgm(std::path::Path::new("x"), &[0u8;10]).unwrap_err().kind(), std::io::ErrorKind::InvalidInput); }
    #[test] fn ema_does_not_overflow_u32() { let mut s=adaptive::AdaptiveScheduler::default(); s.record_duration_us(Waveform::Du,u32::MAX); assert!(s.ema_du_us>177_000); }
}
