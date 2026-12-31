// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

impl Control {
    pub(super) fn update_device(&mut self, snapshot: Snapshot) {
        if let Some(b) = snapshot.battery {
            let reading = Reading {
                at: now(),
                percent: b.percent,
                state: b.state,
                cell: self.settings.cell.clone(),
            };
            if self.live.battery.is_none() || self.live.kind != snapshot.kind {
                self.log(&format!(
                    "{LOG_LINKED} {}, {}%",
                    if snapshot.kind == Some(LinkKind::Wired) { "usb" } else { "2.4" },
                    self.history.charge_trust(&reading).percent(b.percent)
                ))
            }
            if self.history.push(reading.clone())
                && self.history_writable
                && let Err(e) = self.history.save(&self.dir)
            {
                self.error(e)
            }
            if let Some(alert) = self.alerts.evaluate_history(&self.history)
                && self.settings.notifications
                && !self.preview
            {
                let title = match alert {
                    core::Alert::Low => tr("Low battery, charge the mouse"),
                    core::Alert::Full => tr("Charge level reached"),
                };
                let body = format!("{}, {}%", reading.cell, reading.percent);
                if let Some(tray) = &self.tray
                    && let Err(e) = tray.notify(title, &body)
                {
                    self.error(trf!("{}. Could not send the notification. {}", title, e))
                } else {
                    self.info(format!("{title}, {body}"))
                }
            }
            self.last = Some(reading);
        } else {
            self.history.interrupt();
            if let Some(b) = self.live.battery {
                self.log(&format!(
                    "{LOG_LOST}, {}%, {}",
                    self.display_battery().map_or(b.percent, |b| b.percent),
                    self.settings.cell
                ))
            }
        }
        if let Some(config) = snapshot.config
            && !self.busy
        {
            let clean = !self.dirty() && !self.recorder.active && self.edit.is_none();
            let observed = Profile::from_mouse(config, snapshot.keys.unwrap_or([None; protocol::BUTTON_COUNT]), &self.library);
            if clean {
                self.selected_stage = config.active_stage.map_or(0, usize::from);
                self.draft = observed.clone();
                self.forget_changes();
            }
            self.base = observed;
            for seq in &mut self.base.sequences {
                if let Some(saved) = self.library.uploaded.iter().find(|s| s.name.eq_ignore_ascii_case(&seq.name)) {
                    seq.events.clone_from(&saved.events);
                }
            }
        }
        self.live = snapshot;
    }
}
