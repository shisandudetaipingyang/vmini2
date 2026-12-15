pub mod lexicon;

use vmini_core::{PANEL_HEIGHT as PANEL_H, PANEL_WIDTH as PANEL_W, Rect};

pub const IME_TOP_Y: u32 = 940;
pub const IME_HEIGHT: u32 = PANEL_H - IME_TOP_Y;
pub const IME_RECT: Rect = Rect {
    x: 0,
    y: IME_TOP_Y,
    w: PANEL_W,
    h: IME_HEIGHT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    Chinese,
    English,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeAction {
    None,
    Updated { dirty: Rect },
    CommitText(String),
    Cancel,
}

#[derive(Clone, Debug)]
pub struct ImeState {
    pub mode: InputMode,
    pub text: String,
    pub composing: String,
    pub candidates: Vec<&'static str>,
    pub active: bool,
    pub prompt: String,
}

impl Default for ImeState {
    fn default() -> Self {
        Self {
            mode: InputMode::Chinese,
            text: String::new(),
            composing: String::new(),
            candidates: Vec::new(),
            active: false,
            prompt: String::new(),
        }
    }
}

impl ImeState {
    pub fn open(&mut self, prompt: &str, initial: &str) {
        self.prompt.clear();
        self.prompt.push_str(prompt);
        self.text.clear();
        self.text.push_str(initial);
        self.composing.clear();
        self.candidates.clear();
        self.mode = InputMode::Chinese;
        self.active = true;
    }

    pub fn close(&mut self) {
        self.active = false;
        self.composing.clear();
        self.candidates.clear();
    }

    fn updated(dirty: Rect) -> ImeAction {
        ImeAction::Updated { dirty }
    }

    fn refresh_candidates(&mut self) {
        self.candidates = if self.composing.is_empty() {
            Vec::new()
        } else {
            crate::lexicon::lookup_candidates(&self.composing, 6)
        };
    }

    fn append_letter(&mut self, letter: char) {
        if self.mode == InputMode::Chinese {
            self.composing.push(letter);
            self.refresh_candidates();
        } else {
            self.text.push(letter);
        }
    }

    fn backspace(&mut self) {
        if self.mode == InputMode::Chinese && !self.composing.is_empty() {
            self.composing.pop();
            self.refresh_candidates();
        } else {
            self.text.pop();
        }
    }

    pub fn handle_tap(&mut self, x: u32, y: u32) -> ImeAction {
        if !self.active || x >= PANEL_W || y < IME_TOP_Y || y >= PANEL_H {
            return ImeAction::None;
        }
        if y < 1016 {
            return Self::updated(Rect { x: 0, y: IME_TOP_Y, w: PANEL_W, h: 76 });
        }
        if y < 1092 {
            let slot = ((x as u64) * 6 / PANEL_W as u64) as usize;
            if let Some(candidate) = self.candidates.get(slot).copied() {
                self.text.push_str(candidate);
                self.composing.clear();
                self.candidates.clear();
                return Self::updated(Rect { x: 0, y: IME_TOP_Y, w: PANEL_W, h: 152 });
            }
            return ImeAction::None;
        }
        if y < 1180 {
            let index = ((x as u64) * 10 / PANEL_W as u64) as usize;
            if let Some(letter) = "qwertyuiop".chars().nth(index) {
                self.append_letter(letter);
                return Self::updated(Rect { x: 0, y: 1092, w: PANEL_W, h: 88 });
            }
        } else if y < 1268 {
            let index = ((x as u64) * 9 / PANEL_W as u64) as usize;
            if let Some(letter) = "asdfghjkl".chars().nth(index) {
                self.append_letter(letter);
                return Self::updated(Rect { x: 0, y: 1180, w: PANEL_W, h: 88 });
            }
        } else if y < 1356 {
            if x >= PANEL_W.saturating_sub(PANEL_W / 5) {
                self.backspace();
            } else {
                let index = ((x as u64) * 7 / (PANEL_W as u64 * 4 / 5)) as usize;
                if let Some(letter) = "zxcvbnm".chars().nth(index) {
                    self.append_letter(letter);
                } else {
                    return ImeAction::None;
                }
            }
            return Self::updated(Rect { x: 0, y: 1268, w: PANEL_W, h: 88 });
        } else if x < 220 {
            self.mode = if self.mode == InputMode::Chinese { InputMode::English } else { InputMode::Chinese };
            self.refresh_candidates();
            return Self::updated(Rect { x: 0, y: 1356, w: 220, h: 92 });
        } else if x < 640 {
            if self.mode == InputMode::Chinese && !self.candidates.is_empty() {
                self.text.push_str(self.candidates[0]);
                self.composing.clear();
                self.candidates.clear();
            } else {
                self.text.push(' ');
            }
            return Self::updated(Rect { x: 0, y: 940, w: PANEL_W, h: 152 });
        } else if x < 840 {
            self.close();
            return ImeAction::Cancel;
        } else if x < 1072 {
            let committed = self.text.clone();
            self.close();
            return ImeAction::CommitText(committed);
        }
        ImeAction::None
    }

    pub fn render_to_y8(&self, fb: &mut [u8]) {
        let width = PANEL_W as usize;
        let height = PANEL_H as usize;
        for yy in IME_TOP_Y as usize..(IME_TOP_Y + IME_HEIGHT) as usize {
            for xx in 0..width {
                let i = yy.saturating_mul(width).saturating_add(xx);
                if i < fb.len() {
                    fb[i] = 255;
                }
            }
        }
        let draw = |fb: &mut [u8], x: usize, y: usize, w: usize, h: usize, value: u8| {
            for yy in y..y.saturating_add(h) {
                for xx in x..x.saturating_add(w) {
                    let i = yy.saturating_mul(width).saturating_add(xx);
                    if yy < height && xx < width && i < fb.len() {
                        fb[i] = value;
                    }
                }
            }
        };
        draw(fb, 0, IME_TOP_Y as usize, width, 2, 0);
        draw(fb, 0, 1014, width, 2, 0);
        draw(fb, 0, 1090, width, 2, 0);
        draw(fb, 0, 1354, width, 2, 0);
        draw(fb, 0, 1446, width, 2, 0);
        for x in [220usize, 640, 840, 1072] {
            draw(fb, x, 1356, 2, 92, 0);
        }
        for x in 0..10 {
            draw(fb, x * width / 10, 1092, 1, 88, 0);
        }
        for x in 0..9 {
            draw(fb, x * width / 9, 1180, 1, 88, 0);
        }
        let row3_left = width * 4 / 5;
        for x in 0..=7 {
            draw(fb, x * row3_left / 7, 1268, 2, 88, 0);
        }
        let draw_char = |fb: &mut [u8], x0: usize, y0: usize, sc: usize, ch: char| {
            let bits: [u8; 7] = match ch.to_ascii_uppercase() {
                'A'=>[0x0E,0x11,0x11,0x1F,0x11,0x11,0x11],'B'=>[0x1E,0x11,0x11,0x1E,0x11,0x11,0x1E],
                'C'=>[0x0F,0x10,0x10,0x10,0x10,0x10,0x0F],'D'=>[0x1E,0x11,0x11,0x11,0x11,0x11,0x1E],
                'E'=>[0x1F,0x10,0x10,0x1E,0x10,0x10,0x1F],'F'=>[0x1F,0x10,0x10,0x1E,0x10,0x10,0x10],
                'G'=>[0x0F,0x10,0x10,0x17,0x11,0x11,0x0F],'H'=>[0x11,0x11,0x11,0x1F,0x11,0x11,0x11],
                'I'=>[0x1F,0x04,0x04,0x04,0x04,0x04,0x1F],'J'=>[0x01,0x01,0x01,0x01,0x11,0x11,0x0E],
                'K'=>[0x11,0x12,0x14,0x18,0x14,0x12,0x11],'L'=>[0x10,0x10,0x10,0x10,0x10,0x10,0x1F],
                'M'=>[0x11,0x1B,0x15,0x15,0x11,0x11,0x11],'N'=>[0x11,0x19,0x15,0x13,0x11,0x11,0x11],
                'O'=>[0x0E,0x11,0x11,0x11,0x11,0x11,0x0E],'P'=>[0x1E,0x11,0x11,0x1E,0x10,0x10,0x10],
                'Q'=>[0x0E,0x11,0x11,0x11,0x15,0x12,0x0D],'R'=>[0x1E,0x11,0x11,0x1E,0x14,0x12,0x11],
                'S'=>[0x0F,0x10,0x10,0x0E,0x01,0x01,0x1E],'T'=>[0x1F,0x04,0x04,0x04,0x04,0x04,0x04],
                'U'=>[0x11,0x11,0x11,0x11,0x11,0x11,0x0E],'V'=>[0x11,0x11,0x11,0x11,0x11,0x0A,0x04],
                'W'=>[0x11,0x11,0x11,0x15,0x15,0x15,0x0A],'X'=>[0x11,0x11,0x0A,0x04,0x0A,0x11,0x11],
                'Y'=>[0x11,0x11,0x0A,0x04,0x04,0x04,0x04],'Z'=>[0x1F,0x01,0x02,0x04,0x08,0x10,0x1F],
                '/'=>[0x01,0x02,0x02,0x04,0x08,0x08,0x10],' '=>[0;7], _=>[0x00,0x00,0x0E,0x0E,0x0E,0x00,0x00],
            };
            for (ry, row) in bits.iter().enumerate() {
                for rx in 0..5 {
                    if row & (1 << (4 - rx)) != 0 {
                        draw(fb, x0 + rx * sc, y0 + ry * sc, sc, sc, 0);
                    }
                }
            }
        };
        let draw_str = |fb: &mut [u8], x0: usize, y0: usize, sc: usize, s: &str| {
            for (i, ch) in s.chars().enumerate() {
                draw_char(fb, x0 + i * 6 * sc, y0, sc, ch);
            }
        };
        for (i, ch) in "QWERTYUIOP".chars().enumerate() { draw_char(fb, i * width / 10 + 40, 1120, 4, ch); }
        for (i, ch) in "ASDFGHJKL".chars().enumerate() { draw_char(fb, i * width / 9 + 46, 1208, 4, ch); }
        for (i, ch) in "ZXCVBNM".chars().enumerate() { draw_char(fb, i * row3_left / 7 + 48, 1296, 4, ch); }
        draw_str(fb, row3_left + 72, 1296, 4, "DEL");
        draw_str(fb, 48, 1388, 4, if self.mode == InputMode::Chinese { "CN/EN" } else { "EN/CN" });
        draw_str(fb, 360, 1388, 4, "SPACE");
        draw_str(fb, 668, 1388, 4, "BACK");
        draw_str(fb, 896, 1388, 4, "GO");
        let preview = format!("{} {}", self.text, self.composing);
        draw_str(fb, 24, 964, 4, preview.trim());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_du_selects_candidate() {
        let mut ime = ImeState::default();
        ime.open("输入", "");
        ime.handle_tap(280, 1210);
        ime.handle_tap(690, 1120);
        assert_eq!(ime.composing, "du");
        assert!(!ime.candidates.is_empty());
        let _ = ime.handle_tap(80, 1040);
        assert!(ime.composing.is_empty());
        assert_eq!(ime.text, "读");
    }

    #[test]
    fn backspace_and_mode_switch() {
        let mut ime = ImeState::default();
        ime.open("", "x");
        ime.handle_tap(280, 1210);
        ime.handle_tap(1000, 1300);
        assert!(ime.composing.is_empty());
        ime.handle_tap(100, 1400);
        assert_eq!(ime.mode, InputMode::English);
    }

    #[test]
    fn done_cancel_and_render() {
        let mut ime = ImeState::default();
        ime.open("", "ok");
        let mut fb = vec![0u8; (PANEL_W * PANEL_H) as usize];
        ime.render_to_y8(&mut fb);
        assert!(fb.iter().any(|&p| p == 255));
        ime.open("", "ok");
        assert_eq!(ime.handle_tap(900, 1400), ImeAction::CommitText("ok".into()));
        ime.open("", "");
        assert_eq!(ime.handle_tap(700, 1400), ImeAction::Cancel);
    }
}
