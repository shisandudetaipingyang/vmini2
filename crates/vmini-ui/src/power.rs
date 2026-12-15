//! Power, frontlight, and Wi-Fi controls for the KPW4.
//!
//! The controller keeps a small software state mirror so the same API can be
//! exercised on QEMU and desktop systems.  Hardware operations are best effort
//! and are deliberately ignored when the corresponding device is unavailable.

use std::fs;
use std::process::Command;

/// Controls power-related features on a KPW4 or in simulation.
pub struct PowerController {
    dry_run: bool,
    frontlight: u8,
    wifi_enabled: bool,
    sleeping: bool,
}

impl PowerController {
    /// Creates a controller.  A dry-run controller performs no hardware I/O.
    pub fn new(dry_run: bool) -> Self {
        Self {
            dry_run,
            frontlight: 8,
            wifi_enabled: true,
            sleeping: false,
        }
    }

    /// Returns the current software frontlight level.
    pub fn frontlight(&self) -> u8 {
        self.frontlight
    }

    /// Sets the frontlight level, clamped to the KPW4 range of 0 through 24.
    pub fn set_frontlight(&mut self, level: u8) -> u8 {
        let level = level.min(24);
        self.frontlight = level;

        if !self.dry_run {
            let value = level.to_string();
            let kpw4_raw = ((u16::from(level) * 255 + 12) / 24).to_string();
            let wrote = fs::write("/sys/class/backlight/max77796-bl/brightness", kpw4_raw.as_bytes()).is_ok()
                || fs::write("/sys/devices/system/fl_tps6116x/fl_tps6116x0/fl_intensity", value.as_bytes()).is_ok();
            if !wrote {
                let _ = Command::new("lipc-set-prop")
                    .args(["com.lab126.powerd", "flIntensity", value.as_str()])
                    .status();
            }
        }

        level
    }

    /// Adjusts the frontlight level without overflowing at either boundary.
    pub fn adjust_frontlight(&mut self, delta: i8) -> u8 {
        let adjusted = i16::from(self.frontlight) + i16::from(delta);
        let clamped = adjusted.clamp(0, 24) as u8;
        self.set_frontlight(clamped)
    }

    /// Returns whether Wi-Fi is enabled according to the software state.
    pub fn wifi_enabled(&self) -> bool {
        self.wifi_enabled
    }

    /// Toggles Wi-Fi and returns its new state.
    pub fn toggle_wifi(&mut self) -> bool {
        self.wifi_enabled = !self.wifi_enabled;

        if !self.dry_run {
            let value = if self.wifi_enabled { "1" } else { "0" };
            let _ = Command::new("lipc-set-prop")
                .args(["com.lab126.cmd", "wirelessEnable", value])
                .status();
        }

        self.wifi_enabled
    }

    /// Reads the battery percentage, with a full-battery fallback.
    pub fn battery_percent(&self) -> u8 {
        if self.dry_run {
            return 88;
        }

        let paths = [
            "/sys/class/power_supply/max77796-battery/capacity",
            "/sys/class/power_supply/mc13892_bat/capacity",
        ];
        for path in paths {
            if let Ok(contents) = fs::read_to_string(path) {
                if let Ok(value) = contents.trim().parse::<u8>() {
                    return value.min(100);
                }
            }
        }
        100
    }

    /// Returns whether the controller is currently marked as sleeping.
    pub fn is_sleeping(&self) -> bool {
        self.sleeping
    }

    /// Marks the controller as sleeping.
    pub fn enter_sleep(&mut self) {
        self.sleeping = true;
    }

    /// Marks the controller as awake.
    pub fn wake(&mut self) {
        self.sleeping = false;
    }
}
