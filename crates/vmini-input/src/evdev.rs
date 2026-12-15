#![cfg(target_os = "linux")]

use crate::{
    ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_X, ABS_Y, KEY_POWER, RawInputEvent, TouchCalibration,
};
use std::fs::File;
use std::io::{self, Read};
use std::mem::{size_of, MaybeUninit};
use std::os::fd::AsRawFd;

#[repr(C)]
struct PollFd { fd: i32, events: i16, revents: i16 }
const POLLIN: i16 = 1;

unsafe extern "C" {
    fn ioctl(fd: i32, req: core::ffi::c_ulong, ...) -> i32;
    fn poll(fds: *mut PollFd, nfds: core::ffi::c_ulong, timeout: i32) -> i32;
}

const EVIOCGBIT_ABS: core::ffi::c_ulong =
    ((2u32 << 30) | (8u32 << 16) | ((b'E' as u32) << 8) | (0x20 + 3))
        as core::ffi::c_ulong;
const EVIOCGBIT_KEY: core::ffi::c_ulong =
    ((2u32 << 30) | (32u32 << 16) | ((b'E' as u32) << 8) | (0x20 + 1))
        as core::ffi::c_ulong;

fn eviocgabs(code: u16) -> core::ffi::c_ulong {
    ((2u32 << 30)
        | (24u32 << 16)
        | ((b'E' as u32) << 8)
        | (0x40 + (code as u32))) as core::ffi::c_ulong
}

fn bit_is_set(bits: &[u8], code: u16) -> bool {
    let byte = (code / 8) as usize;
    if byte >= bits.len() { return false; }
    let mask = 1u8 << (code % 8);
    bits[byte] & mask != 0
}

fn read_abs_range(fd: i32, code: u16) -> Option<(i32, i32)> {
    let mut info = [0u8; 24];
    let result = unsafe { ioctl(fd, eviocgabs(code), info.as_mut_ptr()) };
    if result < 0 {
        return None;
    }

    let minimum = i32::from_ne_bytes([info[4], info[5], info[6], info[7]]);
    let maximum = i32::from_ne_bytes([info[8], info[9], info[10], info[11]]);
    Some((minimum, maximum))
}

fn has_power_key(fd: i32) -> bool {
    let mut bits = [0u8; 32];
    if unsafe { ioctl(fd, EVIOCGBIT_KEY, bits.as_mut_ptr()) } < 0 { return false; }
    bit_is_set(&bits, KEY_POWER)
}

fn probe_touch_calibration(fd: i32) -> Option<TouchCalibration> {
    let mut bits = [0u8; 8];
    let result = unsafe { ioctl(fd, EVIOCGBIT_ABS, bits.as_mut_ptr()) };
    if result < 0 {
        return None;
    }

    let has_mt_x = bit_is_set(&bits, ABS_MT_POSITION_X);
    let has_abs_x = bit_is_set(&bits, ABS_X);
    if !has_mt_x && !has_abs_x {
        return None;
    }

    let (x_code, y_code) = if has_mt_x {
        (ABS_MT_POSITION_X, ABS_MT_POSITION_Y)
    } else {
        (ABS_X, ABS_Y)
    };
    let (min_x, max_x) = read_abs_range(fd, x_code)?;
    let (min_y, max_y) = read_abs_range(fd, y_code)?;
    eprintln!("[vmini-input] abs range x={}..{} y={}..{}", min_x, max_x, min_y, max_y);
    Some(TouchCalibration::from_abs_range(min_x, max_x, min_y, max_y))
}

pub struct EvdevReader {
    files: Vec<File>,
    calibration: TouchCalibration,
}

impl EvdevReader {
    pub fn open_path(path: &str) -> io::Result<Self> {
        let file = File::open(path)?;
        let calibration = probe_touch_calibration(file.as_raw_fd())
            .unwrap_or_else(TouchCalibration::kpw4_default);
        Ok(Self { files: vec![file], calibration })
    }

    pub fn open_first_available() -> io::Result<Self> {
        let mut files = Vec::new();
        let mut calibration = None;
        for index in 0..=7 {
            let path = format!("/dev/input/event{index}");
            let file = match File::open(&path) {
                Ok(file) => file,
                Err(_) => continue,
            };
            let fd = file.as_raw_fd();
            if calibration.is_none() {
                if let Some(cal) = probe_touch_calibration(fd) {
                    eprintln!("[vmini-input] touch device: {path}");
                    calibration = Some(cal);
                    files.push(file);
                    continue;
                }
            }
            if has_power_key(fd) {
                eprintln!("[vmini-input] power key device: {path}");
                files.push(file);
            }
        }
        if let Some(calibration) = calibration {
            return Ok(Self { files, calibration });
        }

        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no touch-capable evdev device found",
        ))
    }

    pub fn calibration(&self) -> TouchCalibration {
        self.calibration
    }

    pub fn read_event_timeout(&mut self, timeout_ms: i32) -> io::Result<Option<RawInputEvent>> {
        let mut pfds: Vec<PollFd> = self.files.iter().map(|f| PollFd { fd: f.as_raw_fd(), events: POLLIN, revents: 0 }).collect();
        loop {
            let rc = unsafe { poll(pfds.as_mut_ptr(), pfds.len() as core::ffi::c_ulong, timeout_ms) };
            if rc < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted { continue; }
                return Err(err);
            }
            if rc == 0 { return Ok(None); }
            for (idx, pfd) in pfds.iter().enumerate() {
                if (pfd.revents & POLLIN) != 0 {
                    let mut bytes = [0u8; size_of::<RawInputEvent>()];
                    self.files[idx].read_exact(&mut bytes)?;
                    let mut event = MaybeUninit::<RawInputEvent>::uninit();
                    unsafe {
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), event.as_mut_ptr().cast::<u8>(), bytes.len());
                        return Ok(Some(event.assume_init()));
                    }
                }
            }
            return Ok(None);
        }
    }

    pub fn read_event(&mut self) -> io::Result<RawInputEvent> {
        loop {
            if let Some(ev) = self.read_event_timeout(-1)? {
                return Ok(ev);
            }
        }
    }
}
