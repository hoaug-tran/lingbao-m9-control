// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::{Hook, Messages, hwnd};
use lingbao_device::{VENDOR_ID, WIRED_PID, WIRELESS_PID};
use raw_window_handle::HasWindowHandle;
use std::{
    cell::{Cell, RefCell},
    io,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, WPARAM},
    UI::{
        Input::*,
        WindowsAndMessaging::{WM_INPUT, WM_INPUT_DEVICE_CHANGE, WM_KILLFOCUS},
    },
};

/// Foreground mouse reports received by Windows, not the configured USB polling rate.
pub struct RateMeter(Hook<Counter>);

impl RateMeter {
    pub fn new(window: &impl HasWindowHandle) -> io::Result<Self> {
        let window = hwnd(window)?;
        let hook = Hook::install(window, Counter::default())?;
        register(window, RIDEV_DEVNOTIFY)?;
        Ok(Self(hook))
    }

    pub fn hz(&self) -> Option<u32> {
        self.0.state.sample.borrow().hz(Instant::now())
    }
}

fn register(target: HWND, flags: RAWINPUTDEVICE_FLAGS) -> io::Result<()> {
    // HID Usage Tables: Generic Desktop, Mouse. Keep legacy cursor input enabled.
    const GENERIC_DESKTOP: u16 = 1;
    const MOUSE: u16 = 2;
    let device = RAWINPUTDEVICE {
        usUsagePage: GENERIC_DESKTOP,
        usUsage: MOUSE,
        dwFlags: flags,
        hwndTarget: target,
    };
    if unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl Drop for RateMeter {
    fn drop(&mut self) {
        let _ = register(null_mut(), RIDEV_REMOVE);
    }
}

#[derive(Default)]
struct Counter {
    cached: Cell<Option<(HANDLE, bool)>>,
    active: Cell<HANDLE>,
    sample: RefCell<Sample>,
}

impl Messages for Counter {
    fn receive(&self, message: u32, _: WPARAM, lparam: LPARAM) {
        match message {
            WM_INPUT_DEVICE_CHANGE | WM_KILLFOCUS => {
                self.cached.set(None);
                self.sample.replace(Sample::default());
            }
            WM_INPUT => {
                // Only read the header. No cursor coordinates or button content are stored.
                let mut header = RAWINPUTHEADER::default();
                let mut bytes = size_of::<RAWINPUTHEADER>() as u32;
                let read = unsafe {
                    GetRawInputData(
                        lparam as HRAWINPUT,
                        RID_HEADER,
                        (&raw mut header).cast(),
                        &mut bytes,
                        size_of::<RAWINPUTHEADER>() as u32,
                    )
                };
                let device = header.hDevice;
                if read != size_of::<RAWINPUTHEADER>() as u32 || header.dwType != RIM_TYPEMOUSE || device.is_null() {
                    return;
                }
                if self.cached.get().is_none_or(|(last, _)| last != device) {
                    self.cached.set(Some((device, matches_mouse(device))));
                }
                if self.cached.get() == Some((device, true)) {
                    let mut sample = self.sample.borrow_mut();
                    if self.active.replace(device) != device {
                        *sample = Sample::default();
                    }
                    sample.record(Instant::now());
                }
            }
            _ => {}
        }
    }
}

fn matches_mouse(device: HANDLE) -> bool {
    const MAX_DEVICE_PATH: usize = 1024;
    let mut name = [0u16; MAX_DEVICE_PATH];
    let mut units = name.len() as u32;
    let copied = unsafe { GetRawInputDeviceInfoW(device, RIDI_DEVICENAME, name.as_mut_ptr().cast(), &mut units) };
    name.get(..copied as usize).is_some_and(|path| supported(&String::from_utf16_lossy(path)))
}

fn supported(path: &str) -> bool {
    let Some(id) = path.split('#').nth(1) else {
        return false;
    };
    let mut fields = id.split('&');
    let (Some(vid), Some(pid)) = (fields.next(), fields.next()) else {
        return false;
    };
    vid.eq_ignore_ascii_case(&format!("VID_{VENDOR_ID:04X}"))
        && [WIRED_PID, WIRELESS_PID]
            .iter()
            .any(|expected| pid.eq_ignore_ascii_case(&format!("PID_{expected:04X}")))
}

const SAMPLE_WINDOW: Duration = Duration::from_millis(500);
const IDLE_GAP: Duration = Duration::from_millis(125);

#[derive(Default)]
struct Sample {
    start: Option<Instant>,
    last: Option<Instant>,
    intervals: u32,
    result: Option<u32>,
}

impl Sample {
    fn record(&mut self, now: Instant) {
        if self.last.is_none_or(|last| now.duration_since(last) > IDLE_GAP) {
            *self = Self {
                start: Some(now),
                last: Some(now),
                ..Self::default()
            };
            return;
        }
        self.last = Some(now);
        self.intervals = self.intervals.saturating_add(1);
        let elapsed = now.duration_since(*self.start.get_or_insert(now));
        if elapsed >= SAMPLE_WINDOW {
            self.result = Some((f64::from(self.intervals) / elapsed.as_secs_f64()).round() as u32);
            self.start = Some(now);
            self.intervals = 0;
        }
    }

    fn hz(&self, now: Instant) -> Option<u32> {
        self.result.filter(|_| self.last.is_some_and(|last| now.duration_since(last) <= SAMPLE_WINDOW))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_unrelated_and_lookalike_devices() {
        assert!(supported(r"\\?\HID#VID_320F&PID_22A0&MI_00#7"));
        assert!(supported(r"\\?\hid#vid_320f&pid_2299#7"));
        assert!(!supported(r"\\?\HID#VID_320F&PID_22990#7"));
        assert!(!supported(r"\\?\HID#VID_1209&PID_22A0#7"));
    }

    #[test]
    fn measures_intervals_and_discards_idle_time() {
        let start = Instant::now();
        let mut sample = Sample::default();
        for ms in 0..=500 {
            sample.record(start + Duration::from_millis(ms));
        }
        assert_eq!(sample.hz(start + SAMPLE_WINDOW), Some(1000));
        let resumed = start + Duration::from_secs(10);
        assert_eq!(sample.hz(resumed), None);
        sample.record(resumed);
        assert_eq!(sample.hz(resumed), None);
    }
}
