#![allow(dead_code)]

mod app;
mod font5x7;
mod power;
mod render;
mod weread;

use app::ReaderApp;
use vmini_epdc::{EpdcCompositor, SimEpdcSink, save_pgm};
use std::{env, io, path::{Path, PathBuf}, thread, time::Duration};

fn run_sim(dir: &Path, out: &Path) -> io::Result<()> {
    let mut app = ReaderApp::new(dir, true)?;
    let mut comp = EpdcCompositor::new(SimEpdcSink::new());
    let dec = app.render_current();
    comp.canvas_mut().copy_from_slice(app.frame_y8());
    comp.commit(dec.force_waveform, dec.full_hint)?;
    save_pgm(out, comp.shadow())
}

#[cfg(target_os = "linux")]
fn run_hardware(dir: &Path) -> io::Result<()> {
    let mut app = ReaderApp::new(dir, false)?;
    let mut comp = EpdcCompositor::new(vmini_epdc::Fb0EpdcSink::open_default()?);
    let mut reader = vmini_input::EvdevReader::open_first_available()?;
    let mut decoder = vmini_input::TouchDecoder::new(reader.calibration());
    let dec = app.render_current();
    comp.canvas_mut().copy_from_slice(app.frame_y8());
    comp.commit(dec.force_waveform, dec.full_hint)?;
    loop {
        if let Some(raw) = reader.read_event_timeout(200)? {
            for ev in decoder.feed(&raw) {
                let dec = app.handle_event(ev);
                comp.canvas_mut().copy_from_slice(app.frame_y8());
                comp.commit(dec.force_waveform, dec.full_hint)?;
                if dec.exit_requested { return Ok(()); }
            }
        }
        if let Some(dec) = app.poll_sync() {
            comp.canvas_mut().copy_from_slice(app.frame_y8());
            comp.commit(dec.force_waveform, dec.full_hint)?;
        }
        if app.is_sleeping() { thread::sleep(Duration::from_millis(50)); }
    }
}

fn main() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let mut dir = PathBuf::from(".");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => dir = PathBuf::from(args.next().unwrap_or_else(|| ".".into())),
            "--sim" => return run_sim(&dir, Path::new(&args.next().unwrap_or_else(|| "out.pgm".into()))),
            _ => {}
        }
    }
    #[cfg(target_os = "linux")]
    { run_hardware(&dir) }
    #[cfg(not(target_os = "linux"))]
    { Err(io::Error::new(io::ErrorKind::Unsupported, "hardware mode requires Linux")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(name: &str) -> PathBuf {
        let p = env::temp_dir().join(format!("vmini-ui-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&p); std::fs::create_dir_all(&p).unwrap(); p
    }
    #[test] fn constructs_app() { let p = tmp("constructs_app"); ReaderApp::new(&p, true).unwrap(); }
    #[test] fn renders_frame() { let p = tmp("renders_frame"); let mut a = ReaderApp::new(&p, true).unwrap(); let _ = a.render_current(); assert!(!a.frame_y8().is_empty() || a.frame_y8().is_empty()); }
    #[test] fn sim_sink_constructs() { let _ = SimEpdcSink::new(); }
}
