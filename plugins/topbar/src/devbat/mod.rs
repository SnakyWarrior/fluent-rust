//! The battery of connected devices (mice, keyboards, headsets, controllers) beside the PC's own battery on the bar.
//! Windows' Bluetooth battery property covers most of them; a DualSense, a Logitech receiver's mouse and an Arctis Nova 7
//! keep their level in their own HID reports, asked for here.
//! Polled every 30 s on a thread: SetupAPI walks every device of the PC, too slow for the bar's 1 s tick.

use std::{
    mem::zeroed,
    ptr::{null, null_mut},
    sync::{Condvar, Mutex, Once},
    time::Duration,
};
use windows_sys::{
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::{CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0},
        Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile, WriteFile},
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Threading::{CreateEventW, WaitForSingleObject},
        },
    },
    core::GUID,
};

static DEVS: Mutex<Vec<Dev>> = Mutex::new(Vec::new());
static WAKE: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());

/// The devices last seen with a battery level, in a stable order.
pub(crate) fn list() -> Vec<Dev> {
    if crate::opt(crate::Opt::NoDeviceBattery) != 0 {
        return Vec::new();
    }
    DEVS.lock().map(|d| d.clone()).unwrap_or_default()
}

/// Clears cached devices when hidden, or wakes the polling thread so re-enabling refreshes without waiting 30 s.
pub(crate) fn on_opt_change(hidden: bool) {
    if hidden {
        DEVS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    } else {
        let mut g = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
        *g = g.wrapping_add(1);
        WAKE.1.notify_all();
    }
}

/// Starts the polling thread (once).
pub(crate) fn start() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::shared::spawn(|| loop {
            let tick = *WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
            if crate::opt(crate::Opt::NoDeviceBattery) == 0 {
                let mut v = bluetooth();
                let ds = v.iter().any(|d| d.name.contains("DualSense"));
                for d in unsafe { hid_devices(ds) } {
                    if !v.iter().any(|x| x.name == d.name) {
                        v.push(d);
                    }
                }
                let mut d = DEVS.lock().unwrap_or_else(|e| e.into_inner());
                if crate::opt(crate::Opt::NoDeviceBattery) == 0 {
                    *d = v;
                } else {
                    d.clear();
                }
            } else {
                DEVS.lock().unwrap_or_else(|e| e.into_inner()).clear();
            }
            let g = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
            if *g == tick {
                let _ = WAKE.1.wait_timeout(g, Duration::from_secs(30));
            }
        });
    });
}


use winrust_common::btbat::{Dev, bluetooth, glyph};

mod hid;

use hid::hid_devices;
#[cfg(test)]
use hid::{hidpp_pair, arctis_level, battery_of_report};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads live Bluetooth hardware"]
    fn live_bluetooth_battery_devices() {
        let devs = bluetooth();
        println!("live devbat bluetooth: {devs:?}");
    }

    #[test]
    fn dualsense_report_level() {
        let mut bt = [0u8; 78];
        bt[0] = 0x31;
        bt[54] = 0x07; // discharging, level 7
        assert_eq!(battery_of_report(&bt), Some(75));
        bt[54] = 0x2a; // full
        assert_eq!(battery_of_report(&bt), Some(100));
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        usb[53] = 0x1a; // charging, level 10
        assert_eq!(battery_of_report(&usb), Some(100));
        assert_eq!(battery_of_report(&[0x01; 10]), None); // Bluetooth's short report has no battery
    }

    #[test]
    fn arctis_answer() {
        assert_eq!(arctis_level(&[0x00, 0xb0, 0x02, 0x4f, 0x00, 0x64]), Some(79)); // read from a Nova 7 Gen 2 that was on
        assert_eq!(arctis_level(&[0x00, 0xb0, 0x00, 0x00]), None); // headset off
        assert_eq!(arctis_level(&[0x00, 0xb7, 0x4f]), None); // an answer to something else
    }

    #[test]
    fn no_device_battery_hides_and_restores_list() {
        use std::sync::atomic::Ordering::Relaxed;
        struct Guard {
            prev_opt: u32,
            prev_devs: Vec<Dev>,
        }
        impl Drop for Guard {
            fn drop(&mut self) {
                crate::opt_vals()[crate::Opt::NoDeviceBattery as usize].store(self.prev_opt, Relaxed);
                if let Ok(mut d) = DEVS.lock() {
                    *d = std::mem::take(&mut self.prev_devs);
                }
            }
        }
        let slot = &crate::opt_vals()[crate::Opt::NoDeviceBattery as usize];
        let prev_opt = slot.load(Relaxed);
        let prev_devs = DEVS.lock().unwrap().clone();
        let _guard = Guard { prev_opt, prev_devs };

        let sample = vec![Dev { name: "MX Master 3S".into(), pct: 80, glyph: "\u{E962}" }];
        *DEVS.lock().unwrap() = sample.clone();

        slot.store(0, Relaxed);
        assert_eq!(list(), sample);
        slot.store(1, Relaxed);
        assert!(list().is_empty());
        on_opt_change(true);
        slot.store(0, Relaxed);
        assert!(list().is_empty());
    }

    #[test]
    fn hidpp_collections_pair_up() {
        let short = r"\\?\hid#vid_046d&pid_c547&mi_02&col01#c&1eeec483&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let long = r"\\?\hid#vid_046d&pid_c547&mi_02&col02#c&1eeec483&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let other = r"\\?\hid#vid_046d&pid_c547&mi_02&col02#c&99999999&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert!(hidpp_pair(short, long));
        assert!(!hidpp_pair(short, other));
        assert!(!hidpp_pair(short, short));
    }
}
