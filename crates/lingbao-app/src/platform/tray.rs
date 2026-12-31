// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::{Hook, Messages, hwnd, notify, show_window};
use lingbao_i18n::{tr, trf};
use raw_window_handle::HasWindowHandle;
use std::{
    cell::Cell,
    io,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{LPARAM, POINT, WPARAM},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub enum Action {
    Open,
    Quit,
    Stage(usize),
    Profile(String),
    Error(String),
}

enum Request {
    Open,
    Menu(POINT),
}

struct Events {
    shell_restart: u32,
    callback: u32,
    recreate: Cell<bool>,
    request: Cell<Option<Request>>,
}

impl Messages for Events {
    fn receive(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
        if message == self.shell_restart {
            self.recreate.set(true);
        } else if message == self.callback && (lparam as u32 >> 16) == notify::ICON_ID {
            // NOTIFYICON_VERSION_4 packs signed screen coordinates into WPARAM.
            match u32::from(lparam as u16) {
                NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => self.request.set(Some(Request::Open)),
                WM_CONTEXTMENU => self.request.set(Some(Request::Menu(POINT {
                    x: i32::from(wparam as i16),
                    y: i32::from((wparam >> 16) as i16),
                }))),
                _ => {}
            }
        }
    }
}

pub struct Tray {
    events: Hook<Events>,
    percent: Option<u8>,
    tooltip: String,
    stages: Vec<String>,
    profiles: Vec<String>,
    registered: bool,
}

const UNAVAILABLE: &str = "The tray icon is missing. Reopen the app once Windows Explorer is running.";

impl Tray {
    pub fn new(window: &impl HasWindowHandle) -> io::Result<Self> {
        let shell_restart = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let callback = unsafe { RegisterWindowMessageW(w!("LingBaoControl.Tray")) };
        if shell_restart == 0 || callback == 0 {
            return Err(io::Error::last_os_error());
        }
        let events = Hook::install(
            hwnd(window)?,
            Events {
                shell_restart,
                callback,
                recreate: Cell::default(),
                request: Cell::default(),
            },
        )?;
        let mut tray = Self {
            events,
            percent: None,
            tooltip: "LingBao Control".into(),
            stages: Vec::new(),
            profiles: Vec::new(),
            registered: false,
        };
        tray.refresh()?;
        Ok(tray)
    }

    pub fn update(&mut self, percent: Option<u8>, tooltip: &str, stages: &[String], profiles: &[String]) -> io::Result<()> {
        if self.stages != stages {
            stages.clone_into(&mut self.stages);
        }
        if self.profiles != profiles {
            profiles.clone_into(&mut self.profiles);
        }
        if self.registered && self.percent == percent && self.tooltip == tooltip {
            return Ok(());
        }
        self.percent = percent;
        tooltip.clone_into(&mut self.tooltip);
        self.refresh()
    }

    fn refresh(&mut self) -> io::Result<()> {
        let mut data = notify::icon(self.events.hwnd);
        data.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_MESSAGE;
        data.uCallbackMessage = self.events.state.callback;
        notify::text(&mut data.szTip, &self.tooltip);
        data.hIcon = create_icon(self.percent)?;
        unsafe {
            let modified = self.registered && Shell_NotifyIconW(NIM_MODIFY, &data) != 0;
            self.registered = modified || Shell_NotifyIconW(NIM_ADD, &data) != 0;
            DestroyIcon(data.hIcon);
            if self.registered && !modified {
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                if Shell_NotifyIconW(NIM_SETVERSION, &data) == 0 {
                    Shell_NotifyIconW(NIM_DELETE, &data);
                    self.registered = false;
                }
            }
        }
        if !self.registered {
            self.show();
            return Err(io::Error::other(tr(UNAVAILABLE)));
        }
        Ok(())
    }

    pub fn poll(&mut self) -> Option<Action> {
        if self.events.state.recreate.take()
            && let Err(error) = self.refresh()
        {
            return Some(Action::Error(error.to_string()));
        }
        match self.events.state.request.take()? {
            Request::Open => Some(Action::Open),
            Request::Menu(point) => self.menu(point).unwrap_or_else(|error| {
                self.show();
                Some(Action::Error(trf!("Could not open the tray menu. Try again. {}", error)))
            }),
        }
    }

    pub fn notify(&self, title: &str, message: &str) -> io::Result<()> {
        notify::send(self.events.hwnd, title, message)
    }

    pub fn show(&self) {
        show_window(self.events.hwnd);
    }

    pub fn hide(&self) -> bool {
        let mut data = notify::icon(self.events.hwnd);
        data.uFlags = NIF_TIP | NIF_SHOWTIP;
        notify::text(&mut data.szTip, &self.tooltip);
        // Never strand the window if Explorer exits while the user is closing it.
        unsafe {
            if !self.registered || Shell_NotifyIconW(NIM_MODIFY, &data) == 0 {
                return false;
            }
            ShowWindowAsync(self.events.hwnd, SW_HIDE) != 0
        }
    }

    fn menu(&self, mut point: POINT) -> io::Result<Option<Action>> {
        let menu = Menu::new()?;
        let mut actions = vec![Action::Open];
        menu.append(MF_STRING, actions.len(), tr("Open LingBao Control"))?;
        let stages = Menu::new()?;
        for (index, label) in self.stages.iter().enumerate() {
            if label.is_empty() {
                stages.append(MF_GRAYED, 0, &trf!("Stage {}", index + 1))?;
            } else {
                actions.push(Action::Stage(index));
                stages.append(MF_STRING, actions.len(), label)?;
            }
        }
        menu.submenu(tr("DPI stages"), stages, self.stages.iter().any(|s| !s.is_empty()))?;
        let profiles = Menu::new()?;
        for name in &self.profiles {
            actions.push(Action::Profile(name.clone()));
            profiles.append(MF_STRING, actions.len(), name)?;
        }
        menu.submenu(tr("Profiles"), profiles, !self.profiles.is_empty())?;
        menu.append(MF_SEPARATOR, 0, "")?;
        actions.push(Action::Quit);
        menu.append(MF_STRING, actions.len(), tr("Quit"))?;
        let window = self.events.hwnd;
        unsafe {
            if point.x == -1 && point.y == -1 {
                GetCursorPos(&mut point);
            }
            SetForegroundWindow(window);
            let choice = TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                point.x,
                point.y,
                0,
                window,
                null(),
            );
            // TrackPopupMenu requires a queued message to dismiss subsequent popups correctly.
            PostMessageW(window, WM_NULL, 0, 0);
            Shell_NotifyIconW(NIM_SETFOCUS, &notify::icon(window));
            Ok((choice as usize).checked_sub(1).and_then(|index| actions.into_iter().nth(index)))
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.registered {
            unsafe { Shell_NotifyIconW(NIM_DELETE, &notify::icon(self.events.hwnd)) };
        }
    }
}

struct Menu(HMENU);

impl Menu {
    fn new() -> io::Result<Self> {
        let handle = unsafe { CreatePopupMenu() };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(handle))
    }

    fn append(&self, flags: MENU_ITEM_FLAGS, id: usize, label: &str) -> io::Result<()> {
        let label: Vec<_> = label.replace('&', "&&").encode_utf16().chain([0]).collect();
        if unsafe { AppendMenuW(self.0, flags, id, label.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn submenu(&self, label: &str, child: Self, enabled: bool) -> io::Result<()> {
        let flags = MF_POPUP | if enabled { MF_ENABLED } else { MF_GRAYED };
        self.append(flags, child.0 as usize, label)?;
        std::mem::forget(child); // DestroyMenu on the parent now owns this subtree.
        Ok(())
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe { DestroyMenu(self.0) };
    }
}

const SIDE: usize = 64;
const AREA: usize = SIDE * SIDE;
const BGRA_BITS: u8 = 32;
const COBALT: u32 = 0xff2f5bea;
const MUTED: u32 = 0xff646b78;
const WHITE: u32 = 0xffffffff;

// Small grid digits stay legible when Explorer scales the icon to 16 logical pixels.
fn pixels(percent: Option<u8>) -> [u32; AREA] {
    const DIGITS: [[u8; 5]; 10] = [
        [0b111, 0b101, 0b101, 0b101, 0b111],
        [0b010, 0b110, 0b010, 0b010, 0b111],
        [0b111, 0b001, 0b111, 0b100, 0b111],
        [0b111, 0b001, 0b111, 0b001, 0b111],
        [0b101, 0b101, 0b111, 0b001, 0b001],
        [0b111, 0b100, 0b111, 0b001, 0b111],
        [0b111, 0b100, 0b111, 0b101, 0b111],
        [0b111, 0b001, 0b010, 0b010, 0b010],
        [0b111, 0b101, 0b111, 0b101, 0b111],
        [0b111, 0b101, 0b111, 0b001, 0b111],
    ];
    const RADIUS: usize = 14;
    const GAP: usize = 4;
    const HEIGHT: usize = 8;
    const COLUMNS: usize = 3;
    const DASH: [u8; 5] = [0, 0, 0b111, 0, 0];
    let value = percent.filter(|n| *n <= 100);
    let mut pixels = [0u32; AREA];
    let edge = |p: usize| RADIUS.saturating_sub(p.min(SIDE - p - 1));
    for (index, pixel) in pixels.iter_mut().enumerate() {
        if edge(index % SIDE).pow(2) + edge(index / SIDE).pow(2) <= RADIUS.pow(2) {
            *pixel = if value.is_some() { COBALT } else { MUTED };
        }
    }
    let number = value.map_or_else(|| "-".to_owned(), |n| n.to_string());
    let width = if number.len() == 3 { 5 } else { 8 };
    let advance = COLUMNS * width + GAP;
    let left = (SIDE + GAP - number.len() * advance) / 2;
    for (i, digit) in number.bytes().enumerate() {
        let glyph = DIGITS.get(digit.wrapping_sub(b'0') as usize).unwrap_or(&DASH);
        let top = (SIDE - glyph.len() * HEIGHT) / 2;
        for (row, bits) in glyph.iter().enumerate() {
            for column in 0..COLUMNS {
                if bits & (1 << (COLUMNS - 1 - column)) != 0 {
                    let x = left + i * advance + column * width;
                    let y = top + row * HEIGHT;
                    for line in y..y + HEIGHT {
                        let start = line * SIDE + x;
                        pixels[start..start + width].fill(WHITE);
                    }
                }
            }
        }
    }
    pixels
}

fn create_icon(percent: Option<u8>) -> io::Result<HICON> {
    let image = pixels(percent);
    let mut mask = [0u8; AREA / 8];
    for (index, &pixel) in image.iter().enumerate() {
        if pixel == 0 {
            mask[index / 8] |= 0x80 >> (index % 8);
        }
    }
    let icon = unsafe { CreateIcon(null_mut(), SIDE as i32, SIDE as i32, 1, BGRA_BITS, mask.as_ptr(), image.as_ptr().cast()) };
    if icon.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(icon)
}

#[test]
fn every_percent_has_a_distinct_icon_and_missing_is_not_zero() {
    let mut seen = std::collections::HashSet::new();
    for percent in 0..=100 {
        let icon = pixels(Some(percent));
        assert!(icon.contains(&WHITE));
        assert!(seen.insert(icon.to_vec()));
    }
    assert!(!seen.contains(&pixels(None)[..]));
    assert_eq!(pixels(Some(101))[..], pixels(None)[..]);
}
