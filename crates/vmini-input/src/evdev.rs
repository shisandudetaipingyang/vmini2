#![cfg(target_os = "linux")]

use crate::{
    ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_X, ABS_Y, RawInputEvent, TouchCalibration,
};
use std::fs::File;
use std::io::{self, Read};
use std::mem::{size_of, MaybeUninit};
use std::os::fd::AsRawFd;

unsafe extern "C" {
    fn ioctl(fd: i32, req: core::ffi::c_ulong, ...) -> i32;
}

const EVIOCGBIT_ABS: core::ffi::c_ulong =
    ((2u32 << 30) | (8u32 << 16) | ((b'E' as u32) << 8) | (0x20 + 3))
        as core::ffi::c_ulong;

fn eviocgabs(code: u16) -> core::ffi::c_ulong {
    ((2u32 << 30)
        | (24u32 << 16)
        | ((b'E' as u32) << 8)
        | (0x40 + (code as u32))) as core::ffi::c_ulong
}

fn bit_is_set(bits: &[u8; 8], code: u16) -> bool {
    let byte = (code / 8) as usize;
    let mask = 1u8 << (code % 8);
    bits[byte] & mask != 0
}

fn read_abs_max(fd: i32, code: u16) -> Option<i32> {
    let mut info = [0u8; 24];
    let result = unsafe { ioctl(fd, eviocgabs(code), info.as_mut_ptr()) };
    if result < 0 {
        return None;
    }

    let maximum = i32::from_ne_bytes([info[8], info[9], info[10], info[11]]);
    Some(maximum)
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
    let max_x = read_abs_max(fd, x_code)?;
    let max_y = read_abs_max(fd, y_code)?;
    Some(TouchCalibration::from_abs_max(max_x, max_y))
}

pub struct EvdevReader {
    file: File,
    calibration: TouchCalibration,
}

impl EvdevReader {
    pub fn open_path(path: &str) -> io::Result<Self> {
        let file = File::open(path)?;
        let calibration = probe_touch_calibration(file.as_raw_fd())
            .unwrap_or_else(TouchCalibration::kpw4_default);
        Ok(Self { file, calibration })
    }

    pub fn open_first_available() -> io::Result<Self> {
        for index in 0..=7 {
            let path = format!("/dev/input/event{index}");
            let file = match File::open(&path) {
                Ok(file) => file,
                Err(_) => continue,
            };
            if let Some(calibration) = probe_touch_calibration(file.as_raw_fd()) {
                return Ok(Self { file, calibration });
            }
        }

        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no touch-capable evdev device found",
        ))
    }

    pub fn calibration(&self) -> TouchCalibration {
        self.calibration
    }

    pub fn read_event(&mut self) -> io::Result<RawInputEvent> {
        let mut bytes = vec![0u8; size_of::<RawInputEvent>()];
        self.file.read_exact(&mut bytes)?;
        let mut event = MaybeUninit::<RawInputEvent>::uninit();
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                event.as_mut_ptr().cast::<u8>(),
                bytes.len(),
            );
            Ok(event.assume_init())
        }
    }
}
