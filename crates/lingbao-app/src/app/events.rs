// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

impl Control {
    pub(super) fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.persist_macros();
        self.track_changes();
        if self.live.battery.is_none() && self.system_checked.is_none_or(|at| at.elapsed() >= SYSTEM_CHECK_INTERVAL) {
            self.read_system(cx);
        }
        if self.notice.as_ref().is_some_and(|(error, _)| !error) && self.notice_at.elapsed() >= Duration::from_secs(4) {
            self.notice = None;
            self.deleted_macro = None;
            cx.notify();
        }
        if self.recorder.active {
            cx.notify();
        }
        if self.recorder.active && !window.is_window_active() {
            self.stop_recording();
            cx.notify();
        }
        if self.instance.take_open() {
            platform::show(window)
        }
        if self.instance.take_quit() {
            self.quit();
        }
        if self.quitting && !self.busy {
            cx.quit();
            return;
        }
        let palette = Palette::new(self.settings.theme, window);
        if palette.dark != self.palette.dark {
            self.palette = palette;
            palette.install(window, cx);
            cx.notify()
        }
        while let Ok(event) = self.events.try_recv() {
            match event {
                DeviceEvent::Updated(snapshot) => {
                    let disconnected = self.live.battery.is_some() && snapshot.battery.is_none();
                    self.update_device(*snapshot);
                    if disconnected {
                        self.read_system(cx);
                    }
                }
                DeviceEvent::Applied(result) => {
                    self.busy = false;
                    match result {
                        Ok(()) => {
                            if let Some((written, uploaded)) = self.pending.take() {
                                self.base = written;
                                if !uploaded.is_empty() {
                                    self.library.uploaded = uploaded;
                                }
                                self.library.upload_pending = false;
                                if let Err(e) = self.library.save(&self.dir) {
                                    self.error(e);
                                } else {
                                    self.info(tr(SAVED));
                                }
                            }
                        }
                        Err(e) => {
                            let mut message = e.to_string();
                            if matches!(e, device::DeviceError::MacroUncertain(_)) {
                                self.library.uploaded.clear();
                            }
                            self.library.upload_pending = false;
                            if let Err(storage) = self.library.save(&self.dir) {
                                message = format!("{message} {storage}");
                                self.library_writable = false;
                            }
                            self.pending = None;
                            self.error(&message);
                            self.log(&message)
                        }
                    }
                }
                DeviceEvent::Restarted => {
                    self.busy = false;
                    self.history.interrupt();
                    self.live = Snapshot::default();
                    let msg = tr("The mouse connection was restarted. Check the connection.");
                    self.error(msg);
                    self.log(msg);
                }
            }
            self.refresh_tray();
            cx.notify();
        }
        let hz = self.meter.as_ref().and_then(|meter| meter.hz());
        if hz != self.tester.hz {
            self.tester.hz = hz;
            cx.notify()
        }
        while let Some(action) = self.tray.as_mut().and_then(|tray| tray.poll()) {
            use platform::Action;
            match action {
                Action::Open => platform::show(window),
                Action::Quit => self.quit(),
                Action::Error(msg) => self.error(msg),
                Action::Stage(i) => {
                    platform::show(window);
                    self.navigate(Page::Performance, window, cx);
                    if self.draft.config.stages.get(i).is_some_and(|s| s.enabled == Some(true)) {
                        self.selected_stage = i;
                        self.apply_stage(i);
                    }
                }
                Action::Profile(name) => {
                    platform::show(window);
                    self.profile_menu = false;
                    self.load_profile(&name);
                }
            }
            cx.notify();
        }
    }
}
