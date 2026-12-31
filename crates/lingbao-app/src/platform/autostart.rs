// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_i18n::tr;
use std::{env, io, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::*,
    },
    core::{PCWSTR, w},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("LingBaoControl");
// The Run key accepts command lines of up to 260 characters.
const MAX_COMMAND: usize = 260;

fn command(path: &Path) -> io::Result<Vec<u16>> {
    let mut value = vec![b'"' as u16];
    value.extend(path.as_os_str().encode_wide());
    value.extend("\" --tray\0".encode_utf16());
    if value.len() > MAX_COMMAND + 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            tr("The path is too long. Move the app to a folder with a shorter path."),
        ));
    }
    Ok(value)
}

pub fn enabled() -> io::Result<bool> {
    let mut value = [0u16; MAX_COMMAND + 1];
    let mut bytes = size_of_val(&value) as u32;
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, null_mut(), value.as_mut_ptr().cast(), &mut bytes) };
    match status {
        ERROR_SUCCESS => Ok(value[..bytes as usize / size_of::<u16>()] == command(&env::current_exe()?)?),
        ERROR_FILE_NOT_FOUND => Ok(false),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

/// Only call after an explicit Settings toggle. Never reconcile the registry on startup.
pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let status = if enabled {
        let value = command(&env::current_exe()?)?;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                value.as_ptr().cast(),
                size_of_val(value.as_slice()) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) }
    };
    match status {
        ERROR_SUCCESS => Ok(()),
        ERROR_FILE_NOT_FOUND if !enabled => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

#[test]
fn startup_quotes_unicode_paths_and_rejects_too_long_commands() {
    let path = Path::new(r"C:\Thư mục\LingBao Control.exe");
    let units = command(path).unwrap();
    assert_eq!(String::from_utf16(&units).unwrap(), "\"C:\\Thư mục\\LingBao Control.exe\" --tray\0");
    assert!(command(Path::new(&"a".repeat(MAX_COMMAND))).is_err());
}
