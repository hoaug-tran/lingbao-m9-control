// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

impl Control {
    pub fn apply(&mut self) {
        if self.busy {
            return;
        }
        self.stop_recording();
        if self.live.config.is_none() || self.live.battery.is_none() {
            return self.error(tr(OFFLINE_DRAFT));
        }
        if !self.library_writable {
            return self.error(tr("Could not save the macro library. Check the data folder."));
        }
        self.persist_macros();
        if !self.library_writable {
            return;
        }
        let (change, uploaded) = match self.draft.write_plan() {
            Ok(plan) => plan,
            Err(e) => return self.error(e),
        };
        if !uploaded.is_empty() {
            let mut library = self.library.clone();
            library.upload_pending = true;
            if let Err(e) = library.save(&self.dir) {
                return self.error(e);
            }
            self.library = library;
        }
        self.pending = Some((self.draft.clone(), uploaded));
        if self.commands.send(DeviceCommand::Apply(change)).is_err() {
            self.pending = None;
            self.error(tr("Saving to the mouse has stopped. Reopen the app."))
        } else {
            self.busy = true;
            if self.notice.as_ref().is_none_or(|(error, _)| !*error) {
                self.notice = None;
            }
        }
    }
}
