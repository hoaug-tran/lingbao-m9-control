// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

mod device_events;
mod events;
mod saving;
mod startup;
use crate::{launch::Launch, platform, state::*, strings::*, theme::*};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use lingbao_core::{self as core, Alerts, History, ProfileStore, Reading, Settings};
use lingbao_device::{self as device, DeviceCommand, DeviceEvent, LinkKind, Snapshot};
use lingbao_i18n::{tr, trf};
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender},
    time::Duration,
};

const UPDATE_INTERVAL: Duration = Duration::from_millis(150);
const MAX_LOG_ROWS: usize = 100;
const SYSTEM_CHECK_INTERVAL: Duration = Duration::from_secs(10);
const MAX_INPUT_BYTES: usize = 192;

/// What is known about newer releases.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    #[default]
    Unknown,
    Checking,
    Current,
    Available(String),
}

pub struct Control {
    pub page: Page,
    /// The page the header marker slides from.
    pub tab_from: Page,
    pub palette: Palette,
    pub animate: bool,
    pub motion: crate::ui::Motion,
    pub focus: FocusHandle,
    pub record_focus: FocusHandle,
    pub scroll: ScrollHandle,
    pub notice: Option<(bool, String)>,
    pub dir: PathBuf,
    pub settings: Settings,
    pub history: History,
    pub recent: Vec<String>,
    pub alerts: Alerts,
    pub live: Snapshot,
    pub last: Option<Reading>,
    pub preview: bool,
    pub busy: bool,
    pub pending: Option<(Profile, Vec<Sequence>)>,
    pub library: core::MacroLibrary,
    pub library_writable: bool,
    pub notice_at: std::time::Instant,
    pub profile_menu: bool,
    pub pending_profile: Option<String>,
    pub selected_stage: usize,
    pub dragging_stage: Option<usize>,
    pub renaming_macro: bool,
    pub selected_block: Option<usize>,
    pub deleted_macro: Option<DeletedMacro>,
    pub chart_hover: Option<(f32, f32)>,
    pub show_drops: bool,
    pub week: bool,
    pub cell_panel: bool,
    pub cell_edit: Option<bool>,
    pub cell_name: Entity<InputState>,
    pub draft: Profile,
    pub base: Profile,
    /// Draft as of the last undo step.
    pub seen: Profile,
    pub history_steps: Vec<Profile>,
    pub loaded: Option<String>,
    pub store: ProfileStore,
    pub profiles: Vec<String>,
    pub profile_name: Entity<InputState>,
    pub macro_name: Entity<InputState>,
    pub recorder: Recorder,
    pub selected_button: usize,
    pub hover_button: Option<usize>,
    pub button_editor: crate::ui::ButtonEditor,
    pub edit: Option<Edit>,
    pub value: Entity<InputState>,
    pub meter: Option<platform::RateMeter>,
    pub tester: Tester,
    pub system: Option<platform::SystemInfo>,
    pub tray: Option<platform::Tray>,
    system_pending: bool,
    system_checked: Option<std::time::Instant>,
    hung_notified: bool,
    quitting: bool,
    pub update: Update,
    instance: platform::Instance,
    pub(crate) commands: Sender<DeviceCommand>,
    events: Receiver<DeviceEvent>,
    history_writable: bool,
    pub settings_writable: bool,
}

impl Control {
    pub fn error(&mut self, msg: impl ToString) {
        self.notice = Some((true, msg.to_string()))
    }
    pub fn info(&mut self, msg: impl Into<String>) {
        if self.notice.as_ref().is_some_and(|(error, _)| *error) {
            return;
        }
        self.notice_at = std::time::Instant::now();
        self.notice = Some((false, msg.into()))
    }
    pub fn log(&mut self, msg: &str) {
        let at = now();
        self.recent.insert(0, format!("{at}\t{msg}"));
        self.recent.truncate(MAX_LOG_ROWS);
        if let Err(e) = core::log_event(&self.dir, at, msg) {
            self.error(e)
        }
    }

    /// Waits for a running save to finish, so the mouse is never left half written.
    pub fn quit(&mut self) {
        self.quitting = true;
    }

    /// `asked` is false for the quiet check at startup.
    pub fn check_for_updates(&mut self, asked: bool, cx: &mut Context<Self>) {
        if self.update == Update::Checking {
            return;
        }
        self.update = Update::Checking;
        let check = cx.background_executor().spawn(async { platform::newer_version() });
        cx.spawn(async move |weak, cx| {
            let result = check.await;
            let _ = weak.update(cx, |this, cx| {
                this.update = match result {
                    Ok(Some(version)) => {
                        if !asked && let Some(tray) = &this.tray {
                            // A missed notification is fine: Settings shows the same news.
                            let _ = tray.notify(&trf!("Version {} is available", version), tr("Open Settings to download it."));
                        }
                        Update::Available(version)
                    }
                    Ok(None) => Update::Current,
                    Err(e) => {
                        if asked {
                            this.error(trf!("Could not check for updates. Check your connection. {}", e));
                        }
                        Update::Unknown
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_recording();
        self.finish_edit(cx);
        self.cell_edit = None;
        self.renaming_macro = false;
        self.focus.focus(window, cx);
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.tab_from = self.page;
        self.page = page;
        self.meter = None;
        if page == Page::Diagnostics {
            self.read_system(cx);
            if !self.preview {
                match platform::RateMeter::new(window) {
                    Ok(meter) => self.meter = Some(meter),
                    Err(e) => self.error(trf!("Could not measure the rate. Open the Checks page again. {}", e)),
                }
            }
        }
        cx.notify();
    }

    pub fn read_system(&mut self, cx: &mut Context<Self>) {
        if self.preview || self.system_pending {
            return;
        }
        self.system_pending = true;
        let read = cx.background_executor().spawn(async { platform::SystemInfo::read() });
        cx.spawn(async move |weak, cx| {
            let result = read.await;
            let _ = weak.update(cx, |this, cx| {
                this.system_pending = false;
                this.system_checked = Some(std::time::Instant::now());
                if let Some(hung) = result.hung
                    && !this.hung_notified
                    && this.live.battery.is_none()
                {
                    this.hung_notified = true;
                    if let Some(tray) = &this.tray
                        && let Err(e) = tray.notify(hung.title(), hung.advice())
                    {
                        this.error(e);
                    }
                }
                this.system = Some(result);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_tray(&mut self) {
        let displayed = self.display_battery();
        if let Some(tray) = self.tray.as_mut() {
            let stages: Vec<_> = self
                .draft
                .config
                .stages
                .iter()
                .enumerate()
                .map(|(i, s)| match (s.enabled, s.x) {
                    (Some(true), Some(x)) => trf!("Stage {}, {} DPI", i + 1, x),
                    _ => String::new(),
                })
                .collect();
            let battery = displayed;
            let label = battery
                .map(|b| format!("{}%, {}", b.percent, charge(b.state)))
                .unwrap_or_else(|| tr(DISCONNECTED).into());
            let mode = if self.preview { tr(PREVIEW) } else { "M9 Pro Max" };
            if let Err(e) = tray.update(battery.map(|b| b.percent), &format!("{mode}, {label}"), &stages, &self.profiles) {
                self.error(trf!("Check the Windows system tray. {}", e))
            }
        }
    }

    pub fn display_battery(&self) -> Option<protocol::BatteryStatus> {
        self.live.battery.map(|mut battery| {
            if let Some(reading) = self.last.as_ref().filter(|r| r.cell == self.settings.cell) {
                battery.percent = self.history.charge_trust(reading).percent(battery.percent);
            }
            battery
        })
    }

    pub fn link_name(&self) -> &'static str {
        match (self.live.kind, self.live.battery) {
            (Some(LinkKind::Wired), Some(_)) => tr("USB cable"),
            (Some(LinkKind::Wireless), Some(_)) => tr("2.4 GHz"),
            _ => tr(DISCONNECTED),
        }
    }

    pub fn localize_inputs(&self, window: &mut Window, cx: &mut Context<Self>) {
        for (input, text) in [
            (&self.cell_name, "Battery name"),
            (&self.profile_name, "New profile name"),
            (&self.macro_name, "Macro name"),
        ] {
            input.update(cx, |input, cx| input.set_placeholder(tr(text), window, cx));
        }
    }

    pub fn refresh(&mut self) {
        if self.commands.send(DeviceCommand::Refresh).is_err() {
            self.error(tr("Reading the mouse has stopped. Reopen the app."))
        }
    }
}
use lingbao_protocol as protocol;

impl Drop for Control {
    fn drop(&mut self) {
        self.stop_recording();
        self.persist_macros();
        let _ = self.commands.send(DeviceCommand::Shutdown);
    }
}
