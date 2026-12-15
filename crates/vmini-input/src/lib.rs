use vmini_core::{PANEL_HEIGHT, PANEL_WIDTH};

#[cfg(target_os = "linux")]
mod evdev;
#[cfg(target_os = "linux")]
pub use evdev::EvdevReader;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawInputEvent {
    pub tv_sec: isize,
    pub tv_usec: isize,
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

#[cfg(target_pointer_width = "32")]
const _: [(); 16] = [(); core::mem::size_of::<RawInputEvent>()];
#[cfg(target_pointer_width = "64")]
const _: [(); 24] = [(); core::mem::size_of::<RawInputEvent>()];

pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;
pub const EV_ABS: u16 = 3;
pub const SYN_REPORT: u16 = 0;
pub const BTN_TOUCH: u16 = 0x14a;
pub const KEY_POWER: u16 = 116;
pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const ABS_MT_SLOT: u16 = 0x2f;
pub const ABS_MT_POSITION_X: u16 = 0x35;
pub const ABS_MT_POSITION_Y: u16 = 0x36;
pub const ABS_MT_TRACKING_ID: u16 = 0x39;
pub const SWIPE_MIN_PX: i32 = 48;

#[derive(Clone, Copy, Debug)]
pub struct TouchCalibration {
    pub min_x: i32,
    pub min_y: i32,
    pub scale_x_q16: u32,
    pub scale_y_q16: u32,
    pub swap_xy: bool,
    pub invert_x: bool,
    pub invert_y: bool,
}

impl TouchCalibration {
    pub fn kpw4_default() -> Self { Self { min_x: 0, min_y: 0, scale_x_q16: 1 << 16, scale_y_q16: 1 << 16, swap_xy: false, invert_x: false, invert_y: false } }
    pub fn from_max_4096() -> Self { Self { scale_x_q16: ((PANEL_WIDTH << 16) >> 12), scale_y_q16: ((PANEL_HEIGHT << 16) >> 12), ..Self::kpw4_default() } }
    pub fn from_abs_max(max_x: i32, max_y: i32) -> Self {
        Self::from_abs_range(0, max_x, 0, max_y)
    }
    pub fn from_abs_range(min_x: i32, max_x: i32, min_y: i32, max_y: i32) -> Self {
        let span_x = max_x.saturating_sub(min_x);
        let span_y = max_y.saturating_sub(min_y);
        let sx = if span_x <= 0 { 1 << 16 } else { (((PANEL_WIDTH as u64) << 16) / span_x as u64).min(u32::MAX as u64) as u32 };
        let sy = if span_y <= 0 { 1 << 16 } else { (((PANEL_HEIGHT as u64) << 16) / span_y as u64).min(u32::MAX as u64) as u32 };
        Self { min_x, min_y, scale_x_q16: sx, scale_y_q16: sy, ..Self::kpw4_default() }
    }
    pub fn map(&self, raw_x: i32, raw_y: i32) -> (u32, u32) {
        let rx = raw_x.saturating_sub(self.min_x).max(0) as u64;
        let ry = raw_y.saturating_sub(self.min_y).max(0) as u64;
        let mut x = ((rx * self.scale_x_q16 as u64) >> 16) as u32;
        let mut y = ((ry * self.scale_y_q16 as u64) >> 16) as u32;
        if self.swap_xy { core::mem::swap(&mut x, &mut y); }
        x = x.min(PANEL_WIDTH - 1); y = y.min(PANEL_HEIGHT - 1);
        if self.invert_x { x = (PANEL_WIDTH - 1) - x; }
        if self.invert_y { y = (PANEL_HEIGHT - 1) - y; }
        (x, y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent { TouchDown { x: u32, y: u32 }, TouchMove { x: u32, y: u32 }, TouchUp { x: u32, y: u32 }, Tap { x: u32, y: u32 }, Swipe { dx: i32, dy: i32 }, PowerKey }

#[derive(Clone, Copy, Debug)]
pub struct MtSlot { pub tracking_id: i32, pub x: i32, pub y: i32 }

pub struct TouchDecoder {
    pub slots: [MtSlot; 8], pub cur_slot: usize, pub primary_slot: Option<usize>, pub down_emitted: bool,
    pub start_x: u32, pub start_y: u32, pub last_x: u32, pub last_y: u32, pub calibration: TouchCalibration,
    pub seen_mt_tracking: bool,
}

impl Default for TouchDecoder { fn default() -> Self { Self { slots: [MtSlot { tracking_id: -1, x: 0, y: 0 }; 8], cur_slot: 0, primary_slot: None, down_emitted: false, start_x: 0, start_y: 0, last_x: 0, last_y: 0, calibration: TouchCalibration::kpw4_default(), seen_mt_tracking: false } } }

impl TouchDecoder {
    pub fn new(calibration: TouchCalibration) -> Self { Self { calibration, ..Self::default() } }
    pub fn feed(&mut self, ev: &RawInputEvent) -> Vec<InputEvent> {
        let kind = ev.kind;
        let code = ev.code;
        let value = ev.value;
        let mut out = Vec::new();
        if kind == EV_KEY && code == KEY_POWER && value == 1 { out.push(InputEvent::PowerKey); }
        if kind == EV_ABS { match code {
            ABS_MT_SLOT => { self.cur_slot = (value.max(0) as usize).min(7); }
            ABS_MT_TRACKING_ID => { self.seen_mt_tracking = true; self.slots[self.cur_slot].tracking_id = value; }
            ABS_X => self.slots[0].x = value,
            ABS_Y => self.slots[0].y = value,
            ABS_MT_POSITION_X => self.slots[self.cur_slot].x = value,
            ABS_MT_POSITION_Y => self.slots[self.cur_slot].y = value,
            _ => {}
        }} else if kind == EV_KEY && code == BTN_TOUCH && !self.seen_mt_tracking { self.slots[0].tracking_id = if value == 1 { 0 } else { -1 }; }
        if kind != EV_SYN || code != SYN_REPORT { return out; }
        if self.primary_slot.is_none() { if let Some(s) = self.slots.iter().position(|v| v.tracking_id >= 0) { let (x,y)=self.calibration.map(self.slots[s].x,self.slots[s].y); self.primary_slot=Some(s); self.down_emitted=true; self.start_x=x; self.start_y=y; self.last_x=x; self.last_y=y; out.push(InputEvent::TouchDown{x,y}); } return out; }
        let s=self.primary_slot.unwrap(); if self.slots[s].tracking_id < 0 { out.push(InputEvent::TouchUp{x:self.last_x,y:self.last_y}); let dx=self.last_x as i32-self.start_x as i32; let dy=self.last_y as i32-self.start_y as i32; if dx.abs() < SWIPE_MIN_PX && dy.abs() < SWIPE_MIN_PX { out.push(InputEvent::Tap{x:self.last_x,y:self.last_y}); } else { out.push(InputEvent::Swipe { dx, dy }); } self.primary_slot=None; self.down_emitted=false; return out; }
        let (x,y)=self.calibration.map(self.slots[s].x,self.slots[s].y); if (x,y)!=(self.last_x,self.last_y) { self.last_x=x; self.last_y=y; out.push(InputEvent::TouchMove{x,y}); } out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(kind: u16, code: u16, value: i32) -> RawInputEvent { RawInputEvent { tv_sec: 0, tv_usec: 0, kind, code, value } }
    #[test]
    fn tap_roundtrip() {
        let mut d = TouchDecoder::new(TouchCalibration::kpw4_default());
        let _ = d.feed(&ev(EV_ABS, ABS_MT_SLOT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, 1));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_X, 100));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_Y, 100));
        let _ = d.feed(&ev(EV_KEY, BTN_TOUCH, 1));
        let _ = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, -1));
        let out = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert!(out.iter().any(|e| matches!(e, InputEvent::Tap { .. })));
    }
    #[test]
    fn swipe_detection() {
        let mut d = TouchDecoder::new(TouchCalibration::kpw4_default());
        let _ = d.feed(&ev(EV_ABS, ABS_MT_SLOT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, 1));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_X, 100));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_Y, 100));
        let _ = d.feed(&ev(EV_KEY, BTN_TOUCH, 1));
        let _ = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_X, 220));
        let _ = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, -1));
        let out = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert!(out.iter().any(|e| matches!(e, InputEvent::Swipe { dx: 120, dy: 0 })));
    }
    #[test]
    fn multitouch_second_finger_ignored() {
        let mut d = TouchDecoder::new(TouchCalibration::kpw4_default());
        let _ = d.feed(&ev(EV_ABS, ABS_MT_SLOT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, 1));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_X, 100));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_Y, 100));
        let _ = d.feed(&ev(EV_KEY, BTN_TOUCH, 1));
        let _ = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_SLOT, 1));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, 2));
        let second = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert!(!second.iter().any(|e| matches!(e, InputEvent::TouchDown { .. } | InputEvent::TouchUp { .. })));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, -1));
        let second_up = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert!(!second_up.iter().any(|e| matches!(e, InputEvent::TouchDown { .. } | InputEvent::TouchUp { .. })));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_SLOT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_POSITION_X, 220));
        let _ = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        let _ = d.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, -1));
        let out = d.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert!(out.iter().any(|e| matches!(e, InputEvent::Swipe { dx: 120, dy: 0 })));
    }
    #[test]
    fn power_key_event() {
        let mut d = TouchDecoder::new(TouchCalibration::kpw4_default());
        let out = d.feed(&ev(EV_KEY, KEY_POWER, 1));
        assert!(out.iter().any(|e| matches!(e, InputEvent::PowerKey)));
    }
    #[test]
    fn calibration_bounds_and_invert() {
        let c = TouchCalibration::from_max_4096();
        assert_eq!(c.map(-5, -5), (0, 0));
        assert_eq!(c.map(9999, 9999), (PANEL_WIDTH - 1, PANEL_HEIGHT - 1));
        let mut inverted = c;
        inverted.invert_x = true;
        assert_eq!(inverted.map(0, 0).0, PANEL_WIDTH - 1);
    }
}

