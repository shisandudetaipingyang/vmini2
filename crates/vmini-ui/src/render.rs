use vmini_core::{PANEL_HEIGHT, PANEL_PIXELS, PANEL_WIDTH};
use vmini_cache::{BookMeta, ThoughtNote};
use vmini_layout::VFontAtlas;
use crate::font5x7::glyph5x7;

type Frame<'a> = &'a mut [u8];
const W: usize = PANEL_WIDTH as usize;
const H: usize = PANEL_HEIGHT as usize;

fn fill_rect(fb: Frame<'_>, x: usize, y: usize, w: usize, h: usize, c: u8) {
    for yy in y.min(H)..(y + h).min(H) {
        let a = yy * W + x.min(W);
        let b = (yy * W + (x + w).min(W)).min(PANEL_PIXELS);
        if a < b { fb[a..b].fill(c); }
    }
}

fn draw_border(fb: Frame<'_>, x: usize, y: usize, w: usize, h: usize, t: usize, c: u8) {
    fill_rect(fb, x, y, w, t, c); fill_rect(fb, x, y + h.saturating_sub(t), w, t, c);
    fill_rect(fb, x, y, t, h, c); fill_rect(fb, x + w.saturating_sub(t), y, t, h, c);
}

fn draw_label(fb: Frame<'_>, x: usize, y: usize, scale: usize, text: &str, fg: u8) {
    let mut ox = x;
    for ch in text.bytes() {
        let g = glyph5x7(ch as char);
        for (ry, row) in g.iter().enumerate() { for rx in 0..5 { if row & (1 << (4-rx)) != 0 { fill_rect(fb, ox + rx*scale, y + ry*scale, scale, scale, fg); } } }
        ox += 6 * scale;
    }
}

fn draw_text(fb: Frame<'_>, font: &VFontAtlas, x: usize, y: usize, text: &str) {
    let mut ox = x;
    for ch in text.chars() {
        if ch.is_ascii() { draw_label(fb, ox, y, 4, &ch.to_string(), 0); ox += 24; }
        else {
            let g = font.glyph(ch);
            let (gw, gh) = (g.width as usize, g.height as usize);
            let sc = if gh <= 16 { 3 } else { 1 };
            for yy in 0..gh { for xx in 0..gw { let a = g.alpha[yy * gw + xx]; if a > 0 { fill_rect(fb, ox + xx * sc, y + yy * sc, sc, sc, 255u8.saturating_sub(a)); } } }
            ox += (g.advance as usize).max(gw) * sc + sc;
        }
    }
}

fn draw_header(fb: Frame<'_>, title: &str, right: &str) { fill_rect(fb,0,0,W,112,236); fill_rect(fb,0,109,W,3,0); draw_label(fb,32,34,4,title,0); draw_label(fb,W.saturating_sub(right.len()*24+32),34,4,right,0); }
fn draw_footer(fb: Frame<'_>, text: &str) { fill_rect(fb,0,1320,W,128,236); fill_rect(fb,0,1320,W,3,0); draw_label(fb,32,1360,4,text,0); }
fn card(fb: Frame<'_>, y: usize, title: &str, sub: &str) { draw_border(fb,48,y,976,180,4,0); draw_label(fb,80,y+32,4,title,0); draw_label(fb,80,y+104,4,sub,0); }

pub fn draw_bookshelf(fb: Frame<'_>, font: &VFontAtlas, books: &[BookMeta], _status: &str, battery: u8) {
    fb.fill(255); draw_header(fb,"VMINI2",&format!("BAT {}%",battery));
    for (i,b) in books.iter().take(5).enumerate() { card(fb,136+i*204,&b.title,&format!("CH {}/{}",b.cur_chapter + 1,b.chapter_count.max(1))); }
    fill_rect(fb,0,1320,W,128,236); fill_rect(fb,0,1320,W,3,0);
    for i in 1..4 { fill_rect(fb,i*268,1320,3,128,0); }
    for (i,s) in ["SEARCH","QR","SET","EXIT"].iter().enumerate() { draw_label(fb,64+i*268,1360,4,s,0); }
    let _ = font;
}

pub fn draw_thoughts_drawer(fb: Frame<'_>, font: &VFontAtlas, notes: &[ThoughtNote]) { fb.fill(255); draw_header(fb,"THOUGHTS",""); if notes.is_empty() { draw_label(fb,300,500,4,"NO NOTES YET",0); } else { for (i,n) in notes.iter().enumerate().take(8) { draw_text(fb,font,64,150+i*120,&n.content); } } draw_footer(fb,"TAP TOP OR BOTTOM TO RETURN"); }
pub fn draw_search(fb: Frame<'_>, font: &VFontAtlas, query: &str, results: &[String]) { fb.fill(255); draw_header(fb,"SEARCH",""); draw_border(fb,48,150,976,100,3,0); draw_text(fb,font,72,180,query); for (i,b) in results.iter().enumerate().take(7) { draw_text(fb,font,64,290+i*120,b); } draw_footer(fb,"TAP TOP OR BOTTOM TO RETURN"); }
pub fn draw_settings(fb: Frame<'_>, _font: &VFontAtlas, font_px: u16, frontlight: u8, wifi: bool) { fb.fill(255); draw_header(fb,"SETTINGS",""); let a=[format!("FONT SIZE: {} [-] [+]",font_px),format!("FRONTLIGHT: {}/24 [-] [+]",frontlight),format!("WIFI: {}",if wifi{"ON"}else{"OFF"}),"BACK TO BOOKSHELF".into(),"EXIT VMINI2".into()]; for (i,s) in a.iter().enumerate() { draw_border(fb,48,140+i*160,976,140,3,0); draw_label(fb,80,190+i*160,4,s,0); } }
pub fn draw_qr_login(fb: Frame<'_>, _font: &VFontAtlas, payload: &str) { fb.fill(255); draw_header(fb,"QR LOGIN",""); let x=326; let y=170; let h=payload.bytes().fold(0u64,|a,b|a.wrapping_mul(131).wrapping_add(b as u64)); for cy in 0..21 { for cx in 0..21 { let finder=(cx<7&&cy<7)||(cx>=14&&cy<7)||(cx<7&&cy>=14); let on=if finder { (cx==0||cx==6||cy==0||cy==6)||((2..=4).contains(&cx)&&(2..=4).contains(&cy)) } else { ((h.wrapping_add((cx+cy*21) as u64)>>((cx+cy)%32))&1)!=0 }; if on { fill_rect(fb,x+cx*20,y+cy*20,20,20,0); } } } draw_border(fb,x,y,420,420,3,0); draw_label(fb,390,630,4,"SCAN WITH WEREAD",0); draw_footer(fb,"TAP TOP OR BOTTOM TO RETURN"); }
pub fn draw_sleep(fb: Frame<'_>, _font: &VFontAtlas, label: &str) { fb.fill(255); let x=136; let y=520; draw_border(fb,x,y,800,360,6,0); draw_label(fb,x+120,y+130,6,label,0); }
