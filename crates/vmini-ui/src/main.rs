use std::env;
use std::io;
use vmini_core::{Rect, Waveform, PANEL_HEIGHT, PANEL_WIDTH};
use vmini_epdc::{save_pgm, EpdcCompositor, EpdcSink, SimEpdcSink};
use vmini_input::InputEvent;

const BUTTON_W: u32 = 880;
const BUTTON_H: u32 = 160;
const GAP: u32 = 36;
const LEFT: u32 = (PANEL_WIDTH - BUTTON_W) / 2;
const TOP: u32 = 300;
const BUTTONS: [&str; 5] = [
    "DU FAST TAP",
    "DU4 PAGE TURN",
    "GL16 BLUE NOISE",
    "GC16 FULL CLEAR",
    "EXIT TO KINDLE",
];

pub struct AppState {
    pub tap_count: u32,
    pub page_num: u32,
    pub show_gradient: bool,
    pub last_commit_us: u32,
    pub should_exit: bool,
}

impl Default for AppState {
    fn default() -> Self { Self { tap_count: 0, page_num: 1, show_gradient: false, last_commit_us: 0, should_exit: false } }
}

fn glyph(c: u8) -> [u8; 7] {
    match c { b'A'=>[14,17,17,31,17,17,17], b'B'=>[30,17,17,30,17,17,30], b'C'=>[14,17,16,16,16,17,14], b'D'=>[30,17,17,17,17,17,30], b'E'=>[31,16,16,30,16,16,31], b'F'=>[31,16,16,30,16,16,16], b'G'=>[14,17,16,23,17,17,15], b'H'=>[17,17,17,31,17,17,17], b'I'=>[31,4,4,4,4,4,31], b'J'=>[7,2,2,2,2,18,12], b'K'=>[17,18,20,24,20,18,17], b'L'=>[16,16,16,16,16,16,31], b'M'=>[17,27,21,21,17,17,17], b'N'=>[17,25,21,19,17,17,17], b'O'=>[14,17,17,17,17,17,14], b'P'=>[30,17,17,30,16,16,16], b'Q'=>[14,17,17,17,21,18,13], b'R'=>[30,17,17,30,20,18,17], b'S'=>[15,16,16,14,1,1,30], b'T'=>[31,4,4,4,4,4,4], b'U'=>[17,17,17,17,17,17,14], b'V'=>[17,17,17,17,17,10,4], b'W'=>[17,17,17,21,21,27,17], b'X'=>[17,17,10,4,10,17,17], b'Y'=>[17,17,10,4,4,4,4], b'Z'=>[31,1,2,4,8,16,31], b'0'=>[14,17,19,21,25,17,14], b'1'=>[4,12,4,4,4,4,14], b'2'=>[14,17,1,2,4,8,31], b'3'=>[30,1,1,14,1,1,30], b'4'=>[2,6,10,18,31,2,2], b'5'=>[31,16,16,30,1,1,30], b'6'=>[14,16,16,30,17,17,14], b'7'=>[31,1,2,4,8,8,8], b'8'=>[14,17,17,14,17,17,14], b'9'=>[14,17,17,15,1,1,14], b'-'=>[0,0,0,31,0,0,0], b':'=>[0,4,0,0,4,0,0], b'.'=>[0,0,0,0,0,6,6], b'/'=>[1,2,4,8,16,0,0], _=>[0;7] }
}

fn put(comp: &mut EpdcCompositor<impl EpdcSink>, x: u32, y: u32, w: u32, h: u32, val: u8) { comp.fill_rect(Rect { x, y, w, h }, val); }
fn draw_text(comp: &mut EpdcCompositor<impl EpdcSink>, x: u32, y: u32, scale: u32, text: &str, color: u8) { let mut cx=x; for ch in text.bytes() { let g=glyph(ch.to_ascii_uppercase()); for (r,bits) in g.iter().enumerate() { for col in 0..5 { if bits & (1 << (4-col)) != 0 { put(comp,cx+col*scale,y+(r as u32)*scale,scale,scale,color); } } } cx += 6*scale; } }

impl AppState {
    pub fn render_all(&self, comp: &mut EpdcCompositor<impl EpdcSink>) { comp.clear(255); draw_text(comp,80,50,4,"VMINI UI",0); draw_text(comp,80,90,4,"PAGE",0); draw_text(comp,220,90,4,&self.page_num.to_string(),0); for (i,label) in BUTTONS.iter().enumerate() { let y=TOP+(i as u32)*(BUTTON_H+GAP); comp.draw_rect_border(Rect{x:LEFT,y,w:BUTTON_W,h:BUTTON_H},4,0); draw_text(comp,LEFT+32,y+58,4,label,0); } draw_text(comp,80,1220,4,"TAPS",0); draw_text(comp,180,1220,4,&self.tap_count.to_string(),0); if self.show_gradient { for x in 0..PANEL_WIDTH { let v=(((x * 61) >> 8).min(255)) as u8; put(comp,x,PANEL_HEIGHT-90,1,50,v); } } }
    pub fn handle_event(&mut self, ev: InputEvent, comp: &mut EpdcCompositor<impl EpdcSink>) -> io::Result<()> { match ev { InputEvent::Tap{x,y} => { for i in 0..5 { let r=Rect::new(LEFT,TOP+(i as u32)*(BUTTON_H+GAP),BUTTON_W,BUTTON_H); if r.contains(x,y) { match i { 0=>{self.tap_count+=1; self.render_all(comp); comp.commit(Some(Waveform::Du),false)?;}, 1=>{self.page_num+=1; self.render_all(comp); comp.commit(Some(Waveform::Du4),true)?;}, 2=>{self.show_gradient=true; self.render_all(comp); comp.commit(None,false)?;}, 3=>{self.render_all(comp); comp.commit(Some(Waveform::Gc16),true)?;}, _=>self.should_exit=true } break; } } }, InputEvent::Swipe{dx,..} => { if dx>0 {self.page_num+=1;} else if dx<0 && self.page_num>1 {self.page_num-=1;} self.render_all(comp); comp.commit(Some(Waveform::Du4),true)?; }, InputEvent::PowerKey => self.should_exit=true, _=>{} } Ok(()) }
}

fn main() -> io::Result<()> { let args: Vec<String>=env::args().collect(); if args.len()==3 && args[1]=="--sim" { let sink=SimEpdcSink::new(); let mut comp=EpdcCompositor::new(sink); let mut app=AppState::default(); app.render_all(&mut comp); for i in 0..5 { let ev=InputEvent::Tap{x:LEFT+10,y:TOP+(i as u32)*(BUTTON_H+GAP)+10}; app.handle_event(ev,&mut comp)?; if let Some((req,us))=comp.commit(None,false)? { println!("button {}: {:?}, {} us",i,req,us); app.last_commit_us=us; } } if let Some(p) = std::path::Path::new(&args[2]).parent() { if !p.as_os_str().is_empty() { let _ = std::fs::create_dir_all(p); } } save_pgm(std::path::Path::new(&args[2]), comp.shadow())?; return Ok(()); } #[cfg(target_os="linux")] { let sink=vmini_epdc::Fb0EpdcSink::open_default()?; let mut comp=EpdcCompositor::new(sink); let mut app=AppState::default(); app.render_all(&mut comp); let mut first_frame = None; for _ in 0..3 { match comp.commit(Some(Waveform::Gc16),true) { Ok(value) => { first_frame = Some(Ok(value)); break; } Err(err) => { std::thread::sleep(std::time::Duration::from_millis(50)); first_frame = Some(Err(err)); } } if first_frame.as_ref().is_some_and(|result| result.is_ok()) { break; } } if let Some(Err(err)) = first_frame { eprintln!("vmini-ui: initial GC16 commit failed after 3 attempts: {err}"); return Err(err); } let mut reader=vmini_input::EvdevReader::open_first_available()?; let mut decoder=vmini_input::TouchDecoder::new(reader.calibration()); while !app.should_exit { let raw = reader.read_event()?; for ev in decoder.feed(&raw) { app.handle_event(ev, &mut comp)?; } } return Ok(()); } #[cfg(not(target_os="linux"))] { println!("vmini-ui: use --sim <out.pgm> on this platform"); Ok(()) } }

#[cfg(test)] mod tests { use super::*; #[test] fn sim_buttons_and_exit(){ let mut c=EpdcCompositor::new(SimEpdcSink::new()); let mut a=AppState::default(); for i in 0..5 { a.handle_event(InputEvent::Tap{x:LEFT+1,y:TOP+(i as u32)*(BUTTON_H+GAP)+1},&mut c).unwrap(); } assert_eq!(a.tap_count,1); assert!(a.should_exit); } #[test] fn swipe_turns_page(){ let mut c=EpdcCompositor::new(SimEpdcSink::new()); let mut a=AppState::default(); a.handle_event(InputEvent::Swipe{dx:1,dy:0},&mut c).unwrap(); assert_eq!(a.page_num,2); a.handle_event(InputEvent::Swipe{dx:-1,dy:0},&mut c).unwrap(); assert_eq!(a.page_num,1); } }
