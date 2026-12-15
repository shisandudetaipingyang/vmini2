use vmini_core::{PANEL_HEIGHT, PANEL_PIXELS, PANEL_WIDTH};
use vmini_cache::{BookMeta, ThoughtNote};
use vmini_layout::VFontAtlas;

fn put(fb: &mut [u8], x: u32, y: u32, g: u8) {
    if x < PANEL_WIDTH && y < PANEL_HEIGHT {
        let i = y as usize * PANEL_WIDTH as usize + x as usize;
        if i < fb.len() && i < PANEL_PIXELS as usize { fb[i] = g; }
    }
}

pub fn fill_rect(fb: &mut [u8], x: u32, y: u32, w: u32, h: u32, gray: u8) {
    let x1 = x.saturating_add(w).min(PANEL_WIDTH);
    let y1 = y.saturating_add(h).min(PANEL_HEIGHT);
    let mut yy = y;
    while yy < y1 { let mut xx = x; while xx < x1 { put(fb, xx, yy, gray); xx += 1; } yy += 1; }
}

pub fn draw_border(fb: &mut [u8], x: u32, y: u32, w: u32, h: u32, thick: u32, gray: u8) {
    let mut t = 0; while t < thick {
        if w > t.saturating_mul(2) { fill_rect(fb, x + t, y + t, w - t*2, 1, gray); fill_rect(fb, x + t, y + h.saturating_sub(t+1), w - t*2, 1, gray); }
        if h > t.saturating_mul(2) { fill_rect(fb, x + t, y + t, 1, h - t*2, gray); fill_rect(fb, x + w.saturating_sub(t+1), y + t, 1, h - t*2, gray); }
        t += 1;
    }
}

pub fn draw_text(fb: &mut [u8], font: &VFontAtlas, x: u32, y: u32, text: &str) {
    let mut cx = x;
    for ch in text.chars() {
        let g = font.glyph(ch);
        let mut gy = 0; while gy < g.height { let mut gx = 0; while gx < g.width {
            let i = gy as usize * g.width as usize + gx as usize;
                if i < g.alpha.len() && g.alpha[i] > 0 { put(fb, cx + gx as u32, y + gy as u32, 255 - g.alpha[i]); } gx += 1;
        } gy += 1; }
        cx = cx.saturating_add(g.advance as u32);
    }
}

fn label(fb: &mut [u8], font: &VFontAtlas, x: u32, y: u32, s: &str) { draw_text(fb, font, x, y, s); }

pub fn draw_bookshelf(fb: &mut [u8], font: &VFontAtlas, books: &[BookMeta], status: &str, battery: u8) {
    fill_rect(fb, 0, 0, PANEL_WIDTH, PANEL_HEIGHT, 255); label(fb,font,8,8,status); label(fb,font, PANEL_WIDTH.saturating_sub(48),8,&format!("{}%", battery.min(100)));
    let mut y=40; for (i, _) in books.iter().enumerate() { draw_border(fb,8,y,PANEL_WIDTH.saturating_sub(16),48,1,0); label(fb,font,16,y+12,&format!("Book {}", i+1)); y += 56; if y+48 >= PANEL_HEIGHT.saturating_sub(32) { break; } }
    let by=PANEL_HEIGHT.saturating_sub(28); label(fb,font,8,by,"Search"); label(fb,font,72,by,"QR"); label(fb,font,112,by,"Settings"); label(fb,font,196,by,"Exit");
}

pub fn draw_thoughts_drawer(fb: &mut [u8], font: &VFontAtlas, thoughts: &[&ThoughtNote]) {
    fill_rect(fb,0,0,PANEL_WIDTH,PANEL_HEIGHT,255); label(fb,font,8,8,"< Back"); label(fb,font,80,8,"Thoughts"); let mut y=38;
    for (i, _) in thoughts.iter().enumerate() { draw_border(fb,8,y,PANEL_WIDTH.saturating_sub(16),48,1,0); label(fb,font,16,y+12,&format!("Thought {}",i+1)); y+=56; if y+48>=PANEL_HEIGHT.saturating_sub(30){break;} } label(fb,font,8,PANEL_HEIGHT.saturating_sub(24),"Write thought");
}

pub fn draw_search(fb: &mut [u8], font: &VFontAtlas, query: &str, hits: &[&BookMeta]) { fill_rect(fb,0,0,PANEL_WIDTH,PANEL_HEIGHT,255); label(fb,font,8,8,"Search:"); label(fb,font,64,8,query); let mut y=38; for (i,_) in hits.iter().enumerate(){ label(fb,font,12,y,&format!("{}",i+1)); draw_border(fb,32,y.saturating_sub(6),PANEL_WIDTH.saturating_sub(40),36,1,0); y+=44; } }

pub fn draw_settings(fb: &mut [u8], font: &VFontAtlas, font_px: u16, frontlight: u8, wifi: bool) { fill_rect(fb,0,0,PANEL_WIDTH,PANEL_HEIGHT,255); label(fb,font,8,8,"Settings"); label(fb,font,12,40,&format!("Font {}  -  +",font_px)); label(fb,font,12,68,&format!("Light {}  -  +",frontlight)); label(fb,font,12,96,if wifi{"Wi-Fi ON"}else{"Wi-Fi OFF"}); label(fb,font,12,PANEL_HEIGHT.saturating_sub(40),"Back to shelf"); label(fb,font,12,PANEL_HEIGHT.saturating_sub(20),"Exit to Kindle"); }

pub fn draw_qr_login(fb: &mut [u8], font: &VFontAtlas, qr_seed: &str) { fill_rect(fb,0,0,PANEL_WIDTH,PANEL_HEIGHT,255); let n=21u32; let cell=6u32; let ox=PANEL_WIDTH.saturating_sub(n*cell).saturating_add(0); let ox=ox.saturating_sub(0); let oy=24; let mut y=0; while y<n { let mut x=0; while x<n { let b=qr_seed.as_bytes(); let k=(x as usize*31+y as usize*17)%b.len().max(1); if !b.is_empty() && (b[k]&1)!=0 { fill_rect(fb,ox+x*cell,oy+y*cell,cell,cell,0); } x+=1;} y+=1;} label(fb,font,8,PANEL_HEIGHT.saturating_sub(24),"< Back"); }

pub fn draw_sleep(fb: &mut [u8], font: &VFontAtlas, title: &str) { fill_rect(fb,0,0,PANEL_WIDTH,PANEL_HEIGHT,0); label(fb,font,16,PANEL_HEIGHT >> 1,title); }
