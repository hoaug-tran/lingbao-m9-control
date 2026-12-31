// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

pub mod autostart;
mod instance;
mod notify;
mod rate;
mod system_info;
mod tray;
mod update;

pub use instance::Instance;
use lingbao_i18n::{tr, trf};
pub use rate::RateMeter;
pub use system_info::SystemInfo;
pub use tray::{Action, Tray};
pub use update::newer_version;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{ffi::OsString, io, os::windows::ffi::OsStringExt, path::PathBuf, rc::Rc};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Threading::CREATE_NO_WINDOW},
        UI::{
            Controls::Dialogs::*,
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

fn hwnd(window: &impl HasWindowHandle) -> io::Result<HWND> {
    match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(win)) => Ok(win.hwnd.get() as HWND),
        _ => Err(io::Error::other(tr("The window was not found."))),
    }
}

pub fn show(window: &impl HasWindowHandle) {
    if let Ok(handle) = hwnd(window) {
        show_window(handle);
    }
}

fn show_window(handle: HWND) {
    unsafe {
        let command = if IsIconic(handle) != 0 { SW_RESTORE } else { SW_SHOW };
        ShowWindow(handle, command);
        SetForegroundWindow(handle);
    }
}

/// GPUI loads one icon size and lets Windows stretch it. Give the taskbar and title exact sizes.
pub fn sharpen_icon(window: &impl HasWindowHandle) {
    const APP_ICON: usize = 1;
    let Ok(handle) = hwnd(window) else { return };
    unsafe {
        let dpi = GetDpiForWindow(handle);
        let module = GetModuleHandleW(std::ptr::null());
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let side = GetSystemMetricsForDpi(metric, dpi);
            let icon = LoadImageW(module, APP_ICON as *const u16, IMAGE_ICON, side, side, LR_SHARED);
            if !icon.is_null() {
                SendMessageW(handle, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}

pub fn animations_enabled() -> bool {
    let mut enabled = 0i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) != 0 && enabled != 0 }
}

pub fn profile_path(window: &impl HasWindowHandle, export: bool) -> io::Result<Option<PathBuf>> {
    const MAX_PATH_UNITS: usize = 32_768;
    let mut file = vec![0u16; MAX_PATH_UNITS];
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide(if export { tr("Export profile") } else { tr("Import profile") });
    let filter = wide(&format!("{}\0*.json\0", tr("LingBao profile (*.json)")));
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd(window)?,
        lpstrTitle: title.as_ptr(),
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: w!("json"),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_EXPLORER | if export { OFN_NOTESTFILECREATE } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    let accepted = unsafe {
        if export {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if accepted == 0 {
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(None),
            code => Err(io::Error::other(trf!("Could not open the file dialog ({}).", format!("0x{code:X}")))),
        };
    }
    let end = file.iter().position(|&c| c == 0).ok_or_else(|| io::Error::other(tr("The path is too long.")))?;
    let path = PathBuf::from(OsString::from_wide(&file[..end]));
    if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json")) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, tr("Choose a .json file.")));
    }
    if export && path.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            tr("The file already exists. Choose another name."),
        ));
    }
    Ok(Some(path))
}

trait Messages {
    fn receive(&self, message: u32, wparam: WPARAM, lparam: LPARAM);
}

// Both GPUI and the shell can re-enter the window procedure during a menu or a dialog.
// The subclass owns one strong reference until removal, even if the window closes first.
struct Hook<T: Messages> {
    hwnd: HWND,
    state: Rc<T>,
}

impl<T: Messages> Hook<T> {
    fn install(hwnd: HWND, state: T) -> io::Result<Self> {
        let state = Rc::new(state);
        let id = Rc::into_raw(state.clone()) as usize;
        if unsafe { SetWindowSubclass(hwnd, Some(Self::dispatch), id, 0) } == 0 {
            unsafe { Rc::decrement_strong_count(id as *const T) };
            return Err(io::Error::other(tr("Windows did not accept the window event hook.")));
        }
        Ok(Self { hwnd, state })
    }

    unsafe extern "system" fn dispatch(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, id: usize, _: usize) -> LRESULT {
        unsafe {
            if message == WM_NCDESTROY {
                Self::remove(hwnd, id);
            } else {
                Rc::increment_strong_count(id as *const T);
                Rc::from_raw(id as *const T).receive(message, wparam, lparam);
            }
            DefSubclassProc(hwnd, message, wparam, lparam)
        }
    }

    fn remove(hwnd: HWND, id: usize) {
        unsafe {
            if RemoveWindowSubclass(hwnd, Some(Self::dispatch), id) != 0 {
                Rc::decrement_strong_count(id as *const T);
            }
        }
    }
}

impl<T: Messages> Drop for Hook<T> {
    fn drop(&mut self) {
        Self::remove(self.hwnd, Rc::as_ptr(&self.state) as usize);
    }
}

pub fn open(target: &str, argument: Option<&str>) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    if target == "control.exe" {
        let mut command = std::process::Command::new(target);
        if let Some(argument) = argument {
            command.arg(argument);
        }
        command.creation_flags(CREATE_NO_WINDOW).spawn()?;
    } else {
        let wide: Vec<_> = target.encode_utf16().chain([0]).collect();
        let result = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                w!("open"),
                wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        const SHELL_EXECUTE_ERROR_MAX: isize = 32;
        if result as isize <= SHELL_EXECUTE_ERROR_MAX {
            return Err(io::Error::other(tr("Could not open the path.")));
        }
    }
    Ok(())
}
