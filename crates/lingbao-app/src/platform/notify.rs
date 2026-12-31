// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_i18n::tr;
use std::io;
use windows_sys::Win32::{Foundation::HWND, UI::Shell::*};

pub(super) const ICON_ID: u32 = 1;

pub(super) fn icon(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: ICON_ID,
        ..Default::default()
    }
}

pub(super) fn text(field: &mut [u16], text: &str) {
    // Reserve a terminator and never split a UTF-16 surrogate pair.
    let mut offset = 0;
    for ch in text.chars() {
        if ch == '\0' || offset + ch.len_utf16() >= field.len() {
            break;
        }
        offset += ch.encode_utf16(&mut field[offset..]).len();
    }
    field[offset] = 0;
}

pub(super) fn send(hwnd: HWND, title: &str, body: &str) -> io::Result<()> {
    let mut data = icon(hwnd);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
    text(&mut data.szInfoTitle, title);
    text(&mut data.szInfo, body);
    if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } == 0 {
        return Err(io::Error::other(tr("Windows did not accept the notification. Check the system tray.")));
    }
    Ok(())
}

#[test]
fn truncation_preserves_surrogate_pairs_and_terminator() {
    let mut field = [0; 4];
    text(&mut field, "Đủ🖱");
    assert_eq!(String::from_utf16(&field).unwrap(), "Đủ\0\0");
    text(&mut field, "A🖱B");
    assert_eq!(String::from_utf16(&field).unwrap(), "A🖱\0");
}
