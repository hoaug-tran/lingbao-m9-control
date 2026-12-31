// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::strings::APP_TITLE;
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null,
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject},
        UI::WindowsAndMessaging::{AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId},
    },
    core::{PCWSTR, w},
};

const OPEN: PCWSTR = w!("Local\\LingBaoControl.Open");
const QUIT: PCWSTR = w!("Local\\LingBaoControl.Quit");
/// GPUI 0.3 registers this window class.
const WINDOW_CLASS: PCWSTR = w!("Zed::Window");
const QUIT_WAIT: Duration = Duration::from_secs(10);
const QUIT_POLL: Duration = Duration::from_millis(50);

/// Keeps a single copy running and receives requests from later launches.
pub struct Instance {
    open: OwnedHandle,
    quit: OwnedHandle,
}

/// Returns the auto-reset event and whether it was there already.
fn event(name: PCWSTR) -> io::Result<(OwnedHandle, bool)> {
    unsafe {
        let handle = CreateEventW(null(), 0, 0, name);
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        Ok((OwnedHandle::from_raw_handle(handle), existing))
    }
}

fn existing_event(name: PCWSTR) -> Option<OwnedHandle> {
    let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name) };
    (!handle.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn take(event: &OwnedHandle) -> bool {
    unsafe { WaitForSingleObject(event.as_raw_handle(), 0) == WAIT_OBJECT_0 }
}

impl Instance {
    pub fn acquire(preview: bool) -> io::Result<Option<Self>> {
        let name = |name| if preview { null() } else { name };
        // Creation is atomic. The event also queues a launch during startup.
        let (open, existing) = event(name(OPEN))?;
        if !existing {
            let (quit, _) = event(name(QUIT))?;
            return Ok(Some(Self { open, quit }));
        }
        let title: Vec<_> = APP_TITLE.encode_utf16().chain([0]).collect();
        unsafe {
            // Only the launching process may grant focus.
            let window = FindWindowW(WINDOW_CLASS, title.as_ptr());
            let mut pid = 0;
            if !window.is_null() && GetWindowThreadProcessId(window, &mut pid) != 0 {
                AllowSetForegroundWindow(pid);
            }
            if SetEvent(open.as_raw_handle()) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(None)
    }

    /// Asks the running copy to quit and waits until it is gone.
    pub fn quit_running() {
        let Some(quit) = existing_event(QUIT) else { return };
        unsafe { SetEvent(quit.as_raw_handle()) };
        drop(quit);
        let start = Instant::now();
        while start.elapsed() < QUIT_WAIT && existing_event(OPEN).is_some() {
            thread::sleep(QUIT_POLL);
        }
    }

    pub fn take_open(&self) -> bool {
        take(&self.open)
    }

    pub fn take_quit(&self) -> bool {
        take(&self.quit)
    }
}
