// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::DeviceError;
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::{
    ffi::CString,
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
};

pub const VENDOR_ID: u16 = 0x320f;
pub const WIRED_PID: u16 = 0x2299;
pub const WIRELESS_PID: u16 = 0x22a0;
const VENDOR_PAGE: u16 = 0xff1c;
const CONFIG_INTERFACE: &str = "&mi_01&col04#";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkKind {
    Wired,
    Wireless,
}

impl LinkKind {
    pub fn pid(self) -> u16 {
        match self {
            Self::Wired => WIRED_PID,
            Self::Wireless => WIRELESS_PID,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub kind: LinkKind,
    pub(crate) path: CString,
}

pub fn discover() -> Result<Vec<Link>, DeviceError> {
    Ok(links(&HidApi::new()?))
}

pub(crate) fn links(api: &HidApi) -> Vec<Link> {
    let mut links: Vec<_> = api
        .device_list()
        .filter_map(|info| {
            let kind = match info.product_id() {
                WIRED_PID => LinkKind::Wired,
                WIRELESS_PID => LinkKind::Wireless,
                _ => return None,
            };
            if info.vendor_id() != VENDOR_ID
                || info.usage_page() != VENDOR_PAGE
                || !info.path().to_string_lossy().to_ascii_lowercase().contains(CONFIG_INTERFACE)
            {
                return None;
            }
            Some(Link {
                kind,
                path: info.path().to_owned(),
            })
        })
        .collect();
    links.sort_by_key(|link| link.kind == LinkKind::Wireless);
    links
}

/// Toolhelp exposes image names even for elevated processes, without opening them.
pub fn vendor_running() -> io::Result<bool> {
    // SAFETY: process snapshots ignore the PID. OwnedHandle closes the successful handle on every exit.
    let snapshot = unsafe {
        let raw = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        OwnedHandle::from_raw_handle(raw)
    };
    let mut process = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: valid snapshot and writable, size-initialized process structure throughout enumeration.
    let mut ok = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut process) };
    while ok != 0 {
        let name = process.szExeFile.split(|&c| c == 0).next().unwrap_or_default();
        if String::from_utf16_lossy(name).eq_ignore_ascii_case("LINGBAO.exe") {
            return Ok(true);
        }
        // SAFETY: same snapshot and structure as Process32FirstW.
        ok = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut process) };
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
        Ok(false)
    } else {
        Err(error)
    }
}
