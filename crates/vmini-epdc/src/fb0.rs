#![cfg(target_os = "linux")]

use core::ffi::{c_char, c_ulong, c_void};
use std::ffi::CString;
use std::io::{Error, ErrorKind, Result};
use std::ptr;
use std::time::Instant;

use crate::{EpdcSink, RefreshRequest, PANEL_HEIGHT, PANEL_WIDTH};

const O_RDWR: i32 = 2;
const PROT_WRITE: i32 = 2;
const MAP_SHARED: i32 = 1;
use crate::mxcfb::{
    MxcfbAltBufferData, MxcfbMarkerData, MxcfbRect, MxcfbUpdateData, TEMP_USE_AMBIENT,
    UPDATE_MODE_FULL, UPDATE_MODE_PARTIAL, waveform_to_mxc,
};
const FBIOGET_FSCREENINFO: c_ulong = crate::mxcfb::FBIOGET_FSCREENINFO as c_ulong;
const FBIOGET_VSCREENINFO: c_ulong = crate::mxcfb::FBIOGET_VSCREENINFO as c_ulong;
const MXCFB_SEND_UPDATE: c_ulong = crate::mxcfb::MXCFB_SEND_UPDATE as c_ulong;
const MXCFB_WAIT_FOR_UPDATE_COMPLETE: c_ulong = crate::mxcfb::MXCFB_WAIT_FOR_UPDATE_COMPLETE as c_ulong;

unsafe extern "C" {
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn ioctl(fd: i32, req: c_ulong, ...) -> i32;
    fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, off: isize) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> i32;
}

pub struct Fb0EpdcSink {
    fd: i32,
    fb0: *mut u8,
    map_len: usize,
    stride: usize,
}

impl Fb0EpdcSink {
    pub fn open_default() -> Result<Self> {
        let path = CString::new("/dev/fb0").unwrap();
        let fd = unsafe { open(path.as_ptr(), O_RDWR) };
        if fd < 0 { return Err(Error::last_os_error()); }
        let mut fix = [0u8; 68];
        let mut var = [0u8; 160];
        let fail = |msg: &str| { Error::new(ErrorKind::InvalidData, msg) };
        if unsafe { ioctl(fd, FBIOGET_FSCREENINFO, fix.as_mut_ptr()) } < 0 {
            unsafe { close(fd) }; return Err(Error::last_os_error());
        }
        if unsafe { ioctl(fd, FBIOGET_VSCREENINFO, var.as_mut_ptr()) } < 0 {
            unsafe { close(fd) }; return Err(Error::last_os_error());
        }
        let read = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let smem_len = read(&fix, 20);
        let stride = read(&fix, 44) as usize;
        let xres = read(&var, 0); let yres = read(&var, 4);
        let xres_virtual = read(&var, 8); let yres_virtual = read(&var, 12);
        let bpp = read(&var, 24);
        if bpp != 8 || xres < PANEL_WIDTH || yres < PANEL_HEIGHT ||
            xres_virtual < PANEL_WIDTH || yres_virtual < PANEL_HEIGHT ||
            stride < PANEL_WIDTH as usize {
            unsafe { close(fd) }; return Err(fail("invalid framebuffer geometry"));
        }
        let required_len = match stride.checked_mul(PANEL_HEIGHT as usize) {
            Some(v) if (smem_len as usize) >= v => v,
            _ => { unsafe { close(fd) }; return Err(fail("invalid framebuffer size")); }
        };
        let ptr = unsafe { mmap(ptr::null_mut(), required_len, PROT_WRITE, MAP_SHARED, fd, 0) };
        if ptr as isize == -1 { unsafe { close(fd) }; return Err(Error::last_os_error()); }
        Ok(Self { fd, fb0: ptr as *mut u8, map_len: required_len, stride })
    }
}

impl EpdcSink for Fb0EpdcSink {
    fn present_rect(&mut self, shadow_y8: &[u8], stride: usize, req: &RefreshRequest) -> Result<u32> {
        if req.region.is_empty() { return Ok(0); }
        let r = req.region.clamp_to_panel();
        if r.is_empty() { return Ok(0); }
        let shadow_len = stride.checked_mul(PANEL_HEIGHT as usize).ok_or_else(|| Error::new(ErrorKind::InvalidInput, "stride overflow"))?;
        let x_end = r.x.checked_add(r.w).ok_or_else(|| Error::new(ErrorKind::InvalidInput, "region overflow"))?;
        let y_end = r.y.checked_add(r.h).ok_or_else(|| Error::new(ErrorKind::InvalidInput, "region overflow"))?;
        if shadow_y8.len() < shadow_len || x_end > stride as u32 || x_end > self.stride as u32 || y_end > PANEL_HEIGHT { return Err(Error::new(ErrorKind::InvalidInput, "invalid region")); }
        let started = Instant::now();
        for row in 0..r.h as usize {
            unsafe { ptr::copy_nonoverlapping(shadow_y8.as_ptr().add((r.y as usize + row) * stride + r.x as usize), self.fb0.add((r.y as usize + row) * self.stride + r.x as usize), r.w as usize); }
        }
        static NEXT_MARKER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let m = loop {
            let m = NEXT_MARKER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if m != 0 { break m; }
        };
        let mut upd = MxcfbUpdateData {
            update_region: MxcfbRect { top: r.y, left: r.x, width: r.w, height: r.h },
            waveform_mode: waveform_to_mxc(req.waveform),
            update_mode: if req.full_update { UPDATE_MODE_FULL } else { UPDATE_MODE_PARTIAL },
            update_marker: m,
            temp: TEMP_USE_AMBIENT,
            flags: 0,
            dither_mode: 0,
            quant_bit: 0,
            alt_buffer_data: MxcfbAltBufferData::default(),
        };
        if unsafe { ioctl(self.fd, MXCFB_SEND_UPDATE, &mut upd) } < 0 { return Err(Error::last_os_error()); }
        if req.full_update {
            let mut marker = MxcfbMarkerData { update_marker: m, collision_test: 0 };
            if unsafe { ioctl(self.fd, MXCFB_WAIT_FOR_UPDATE_COMPLETE, &mut marker) } < 0 {
                const WAIT_V1: c_ulong = ((1u32 << 30) | (4u32 << 16) | ((b'F' as u32) << 8) | 0x2F) as c_ulong;
                let mut m_v1: u32 = m;
                let _ = unsafe { ioctl(self.fd, WAIT_V1, &mut m_v1) };
            }
        }
        Ok(started.elapsed().as_micros().min(u32::MAX as u128) as u32)
    }
}

impl Drop for Fb0EpdcSink { fn drop(&mut self) { unsafe { munmap(self.fb0 as *mut c_void, self.map_len); close(self.fd); } } }
