// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::{about, app::Update, platform};
use lingbao_core::{Alerts, Settings, ThemeChoice};
use lingbao_i18n::Language;

impl Control {
    pub(super) fn save_settings(&mut self, next: Settings) -> Result<(), String> {
        if !self.settings_writable {
            return Err(tr("The settings file could not be read, so it will not be replaced. Check its permissions.").into());
        }
        if self.settings.cell != next.cell {
            if !lingbao_core::valid_name(&next.cell) {
                return Err(tr("Enter a battery name of 1-48 characters that starts with a letter or number.").into());
            }
            self.history.interrupt();
        }
        let startup = next.autostart != self.settings.autostart;
        if startup && self.preview {
            return Err(tr("Startup cannot be changed in the demo.").into());
        }
        next.save(&self.dir).map_err(|e| e.to_string())?;
        if startup && let Err(e) = platform::autostart::set_enabled(next.autostart) {
            let rollback = self.settings.save(&self.dir);
            return Err(match rollback {
                Ok(()) => trf!("Could not change the startup entry. Check your Windows permissions. {}", e),
                Err(other) => trf!("Could not change the startup entry. {} The settings could not be restored. {}", e, other),
            });
        }
        if self.settings.low != next.low || self.settings.full != next.full || self.settings.cell != next.cell {
            self.alerts = Alerts::new(next.low, next.full)
        }
        self.settings = next;
        Ok(())
    }

    pub(super) fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut next = self.settings.clone();
        change(&mut next);
        if let Err(e) = self.save_settings(next) {
            self.error(e)
        }
    }

    fn change_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        self.change_settings(|v| v.language = language);
        lingbao_i18n::set_language(self.settings.language);
        self.localize_inputs(window, cx);
        self.refresh_tray();
    }

    fn open_page(&mut self, address: &str) {
        if let Err(e) = platform::open(address, None) {
            self.error(e);
        }
    }

    fn update_status(&self) -> String {
        match &self.update {
            Update::Unknown => String::new(),
            Update::Checking => tr("Checking").into(),
            Update::Current => tr("This is the latest version").into(),
            Update::Available(version) => trf!("Version {} is available", version),
        }
    }

    fn update_button(&self, cx: &Context<Self>) -> Button {
        if matches!(self.update, Update::Available(_)) {
            primary(cx, "download-update", tr("Download"), |s, _, _| s.open_page(about::RELEASES))
        } else {
            button(cx, "check-now", tr("Check now"), |s, _, cx| s.check_for_updates(true, cx))
        }
    }

    pub(super) fn settings(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let prefs = &self.settings;
        let modes = [
            (ThemeChoice::System, tr("Windows")),
            (ThemeChoice::Light, tr("Light")),
            (ThemeChoice::Dark, tr("Dark")),
        ];
        column().gap(px(PANEL_GAP)).child(section(tr("Settings"))).child(
            column()
                .child(setting(
                    p,
                    tr("Language"),
                    "",
                    segment_track(cx).children(Language::ALL.into_iter().enumerate().map(|(i, language)| {
                        segment(cx, ("language", i), language.name(), prefs.language == language, move |s, w, cx| {
                            s.change_language(language, w, cx)
                        })
                    })),
                ))
                .child(setting(
                    p,
                    tr("Theme"),
                    "",
                    segment_track(cx).children(modes.into_iter().enumerate().map(|(i, (mode, name))| {
                        segment(cx, ("theme", i), name, prefs.theme == mode, move |s, _, _| {
                            s.change_settings(|v| v.theme = mode)
                        })
                    })),
                ))
                .child(setting(
                    p,
                    tr("Animations"),
                    "",
                    self.toggle(cx, "animations", tr("Animations"), self.animate, |s, v| {
                        s.change_settings(|next| next.animations = Some(v));
                        s.animate = s.settings.animations == Some(true);
                    }),
                ))
                .child(setting(
                    p,
                    tr("Start with Windows"),
                    tr("Runs quietly in the system tray"),
                    self.toggle(cx, "startup", tr("Start with Windows"), prefs.autostart, |s, v| {
                        s.change_settings(|next| next.autostart = v)
                    }),
                ))
                .child(setting(
                    p,
                    tr("Alert on low battery and full charge"),
                    "",
                    self.toggle(cx, "notifications", tr("Alert on low battery and full charge"), prefs.notifications, |s, v| {
                        s.change_settings(|next| next.notifications = v)
                    }),
                ))
                .child(setting(
                    p,
                    tr("Low battery alert at"),
                    "",
                    self.field(cx, "low", tr("Low battery alert at"), Edit::Low, prefs.low, "%"),
                ))
                .child(setting(
                    p,
                    tr("Full charge alert at"),
                    "",
                    self.field(cx, "full", tr("Full charge alert at"), Edit::Full, prefs.full, "%"),
                ))
                .child(setting(
                    p,
                    tr("Data folder"),
                    tr("Profiles, macros, battery history and backups"),
                    button(cx, "open-data", tr("Open"), |s, _, _| {
                        if let Err(e) = std::fs::create_dir_all(&s.dir).and_then(|_| platform::open(&s.dir.to_string_lossy(), None)) {
                            s.error(e);
                        }
                    }),
                ))
                .child(setting(
                    p,
                    tr("Quit completely"),
                    tr("Closing the window keeps the app running"),
                    button(cx, "quit", tr("Quit"), |s, _, _| s.quit()),
                ))
                .child(setting(
                    p,
                    tr("Check for updates at startup"),
                    tr("Asks GitHub for the latest version. Nothing is installed on its own."),
                    self.toggle(cx, "check-updates", tr("Check for updates at startup"), prefs.check_updates, |s, v| {
                        s.change_settings(|next| next.check_updates = v)
                    }),
                ))
                .child(setting(p, trf!("Version {}", about::VERSION), self.update_status(), self.update_button(cx)))
                .child(setting(
                    p,
                    trf!("Made by {}", about::AUTHOR),
                    trf!("{}. Not affiliated with LingBao.", about::LICENSE),
                    button(cx, "source", tr("View source"), |s, _, _| s.open_page(about::REPOSITORY)),
                )),
        )
    }
}
