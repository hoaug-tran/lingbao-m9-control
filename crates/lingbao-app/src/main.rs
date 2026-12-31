// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

#![windows_subsystem = "windows"]

mod about;
mod app;
mod launch;
mod persistence;
mod platform;
mod state;
mod strings;
mod theme;
mod ui;

use gpui::{App, AppContext, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_component::Root;
use launch::Launch;
use lingbao_i18n::trf;
use std::{env, path::PathBuf};
use strings::APP_TITLE;
use theme::*;

fn fatal(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let text: Vec<_> = message.encode_utf16().chain([0]).collect();
    let title: Vec<_> = APP_TITLE.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR);
    }
}

/// A windowed app has no console, so a crash would otherwise leave no trace.
fn record_crashes(dir: PathBuf) {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let saved = lingbao_core::save_crash(&dir, &format!("{APP_TITLE} {}\n{info}\n{backtrace}\n", about::VERSION));
        default(info);
        // The device worker restarts after a crash. Only the main thread takes the app down.
        if std::thread::current().name() == Some("main") {
            let place = saved.map_or_else(|e| e.to_string(), |path| path.display().to_string());
            fatal(&trf!("The app stopped because of an error. Details: {}", place));
        }
    }));
}

fn main() {
    let launch = match Launch::parse(env::args_os().skip(1)) {
        Ok(launch) => launch,
        Err(e) => return fatal(&e),
    };
    if launch.quit {
        return platform::Instance::quit_running();
    }
    record_crashes(launch.dir.clone());
    let guard = match platform::Instance::acquire(launch.preview.is_some()) {
        Ok(Some(guard)) => guard,
        Ok(None) => return,
        Err(e) => return fatal(&trf!("Could not check for a running copy. {}", e)),
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
            let opening = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
                    titlebar: Some(TitlebarOptions {
                        title: Some(APP_TITLE.into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_decorations: Some(gpui::WindowDecorations::Client),
                    ..Default::default()
                },
                move |window, cx| {
                    let control = cx.new(|cx| app::Control::new(launch, guard, window, cx));
                    cx.new(|cx| Root::new(control, window, cx))
                },
            );
            cx.spawn(async move |cx| {
                if let Err(e) = opening.await {
                    fatal(&trf!("Could not open the window. Check your graphics driver. {}", e));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}
