// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::strings::{OFFLINE_DRAFT, SAVING};
use crate::{app::Control, state::*};
use lingbao_device::DeviceCommand;
use lingbao_i18n::tr;

const MAX_UNDO: usize = 50;

impl Control {
    pub fn dirty(&self) -> bool {
        !self.draft.same_output(&self.base)
    }
    /// Called on every tick. A drag or a burst of clicks between two ticks counts as one step.
    pub fn track_changes(&mut self) {
        if self.dragging_stage.is_none() && !self.recorder.active && self.draft != self.seen {
            self.history_steps.push(std::mem::replace(&mut self.seen, self.draft.clone()));
            if self.history_steps.len() > MAX_UNDO {
                self.history_steps.remove(0);
            }
        }
    }
    pub fn forget_changes(&mut self) {
        self.history_steps.clear();
        self.seen = self.draft.clone();
    }
    pub fn undo(&mut self) {
        self.track_changes();
        if self.busy || self.recorder.active {
            return;
        }
        let Some(previous) = self.history_steps.pop() else { return };
        self.draft = previous.clone();
        self.seen = previous;
        self.edit = None;
        self.selected_block = None;
        self.recorder.selected = self.recorder.selected.min(self.draft.sequences.len().saturating_sub(1));
        self.persist_macros();
        self.refresh_tray();
    }
    pub fn persist_macros(&mut self) {
        if self.draft.sequences == self.library.sequences || !self.library_writable {
            return;
        }
        let mut next = self.library.clone();
        next.sequences.clone_from(&self.draft.sequences);
        match next.save(&self.dir) {
            Ok(()) => self.library = next,
            Err(e) => {
                self.error(e);
                self.library_writable = false;
            }
        }
    }
    pub fn apply_stage(&mut self, index: usize) {
        if self.busy {
            return self.error(tr(SAVING));
        }
        let Some(mut config) = self.live.config else {
            return self.error(tr(OFFLINE_DRAFT));
        };
        if config.stages.get(index).is_none_or(|s| s.enabled != Some(true)) {
            return self.error(tr("This DPI stage is off."));
        }
        config.active_stage = Some(index as u8);
        self.draft.config.active_stage = Some(index as u8);
        let keys = self.live.keys.unwrap_or([None; lingbao_protocol::BUTTON_COUNT]);
        let mut written = self.base.clone();
        written.config = config;
        if self
            .commands
            .send(DeviceCommand::Apply(lingbao_device::ConfigChange {
                config,
                keys,
                macros: Vec::new(),
            }))
            .is_err()
        {
            self.error(tr("Could not send the change. Reopen the app."));
        } else {
            self.pending = Some((written, Vec::new()));
            self.busy = true;
        }
    }
    pub fn undo_macro(&mut self) {
        let Some(deleted) = self.deleted_macro.take() else { return };
        match self.draft.restore_sequence(deleted) {
            Ok(i) => self.recorder.selected = i,
            Err(e) => return self.error(e),
        }
        self.persist_macros();
        if self.notice.as_ref().is_none_or(|(error, _)| !*error) {
            self.notice = None;
        }
    }
    pub fn revert(&mut self) {
        let mut library = self.library.clone();
        let mut restored = self.draft.clone();
        if let Err(e) = restored.revert_to(&self.base, &mut library, self.live.keys.unwrap_or([None; lingbao_protocol::BUTTON_COUNT])) {
            return self.error(e);
        }
        if let Err(e) = library.save(&self.dir) {
            return self.error(e);
        }
        self.library = library;
        self.draft = restored;
        self.forget_changes();
        self.edit = None;
        self.recorder = Recorder::default();
        self.button_editor = Default::default();
        self.refresh_tray();
    }
}
