use vmini_core::{Rect, RefreshRequest, Waveform};

#[derive(Clone, Copy, Debug)]
pub struct AdaptiveScheduler {
    pub ema_du_us: u32,
    pub ema_du4_us: u32,
    pub ema_gc16_us: u32,
    pub pages_since_flash: u32,
    pub flash_every: u32,
}

impl Default for AdaptiveScheduler {
    fn default() -> Self {
        Self {
            ema_du_us: 177_000,
            ema_du4_us: 272_000,
            ema_gc16_us: 480_000,
            pages_since_flash: 0,
            flash_every: 16,
        }
    }
}

impl AdaptiveScheduler {
    pub fn record_duration_us(&mut self, w: Waveform, sample_us: u32) {
        match w {
            Waveform::Du => {
                self.ema_du_us = (((self.ema_du_us as u64) * 7 + (sample_us as u64)) >> 3)
                    .min(u32::MAX as u64) as u32;
            }
            Waveform::Du4 => {
                self.ema_du4_us = (((self.ema_du4_us as u64) * 7 + (sample_us as u64)) >> 3)
                    .min(u32::MAX as u64) as u32;
            }
            Waveform::Gc16 => {
                self.ema_gc16_us = (((self.ema_gc16_us as u64) * 7 + (sample_us as u64)) >> 3)
                    .min(u32::MAX as u64) as u32;
            }
            Waveform::Gl16 => {}
        }
    }

    pub fn choose_refresh(
        &mut self,
        dirty: Rect,
        has_image: bool,
        force_waveform: Option<Waveform>,
        full_hint: bool,
    ) -> RefreshRequest {
        if let Some(waveform) = force_waveform {
            return RefreshRequest { region: dirty, waveform, full_update: full_hint };
        }

        if has_image {
            return RefreshRequest { region: dirty, waveform: Waveform::Gl16, full_update: full_hint };
        }

        if dirty.area() >= 700_000 {
            self.pages_since_flash += 1;
            if self.pages_since_flash >= self.flash_every {
                self.pages_since_flash = 0;
                return RefreshRequest { region: dirty, waveform: Waveform::Gc16, full_update: true };
            }
            return RefreshRequest { region: dirty, waveform: Waveform::Du4, full_update: full_hint };
        }

        RefreshRequest { region: dirty, waveform: Waveform::Du, full_update: full_hint }
    }
}

