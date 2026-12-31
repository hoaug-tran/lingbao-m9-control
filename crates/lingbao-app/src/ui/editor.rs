// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

impl Control {
    pub fn start_edit(&mut self, edit: Edit, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_edit(cx);
        self.edit = Some(edit);
        self.value.update(cx, |input, cx| {
            input.set_value(value.to_owned(), window, cx);
            input.focus(window, cx);
        });
        // The box takes part in key dispatch only after it has been drawn once.
        window.on_next_frame(|window, _| {
            window.on_next_frame(|window, cx| window.dispatch_action(Box::new(gpui_component::input::SelectAll), cx));
        });
    }

    pub(super) fn save_edit(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        use protocol::Action;
        let Some(edit) = self.edit else { return Ok(()) };
        let input = self.value.read(cx).value();
        let text = input.trim();
        let color = || parse_color(text).ok_or(tr("Enter a color code with 6 characters 0-9 or A-F, such as #2F5BEA."));
        let byte = || text.parse::<u8>().ok().filter(|v| *v != 0).ok_or(tr("Enter a whole number from 1 to 255."));
        let key = &mut self.draft.keys[self.selected_button];
        match edit {
            Edit::Dpi(i) => {
                let dpi = text.parse::<u32>().map_err(|_| tr("Enter a DPI from 100 to 26000."))?;
                self.set_dpi(i, dpi.min(u32::from(protocol::DPI_MAX)) as u16);
            }
            Edit::StageColor(i) => self.draft.config.stages[i].rgb = color()?,
            Edit::FireInterval | Edit::FireCount => match (edit, key) {
                (Edit::FireInterval, Some(Action::Fire { ms, .. })) => *ms = byte()?,
                (Edit::FireCount, Some(Action::Fire { count, .. })) => *count = byte()?,
                _ => return Err(tr("Select the button again.").into()),
            },
            Edit::Repeat(i) => {
                if let Some(Action::Repeat { count, .. }) = &mut self.draft.keys[i] {
                    *count = byte()?;
                }
            }
            Edit::BlockPress(i) | Edit::BlockHold(i) => {
                let value = text.parse::<u32>().map_err(|_| tr("Enter a time in ms."))?;
                let events = &mut self.draft.sequences[self.recorder.selected].events;
                let block = timeline::blocks(events)
                    .into_iter()
                    .find(|b| b.index == i)
                    .ok_or(tr("Select the step again."))?;
                let (start, hold) = if matches!(edit, Edit::BlockPress(_)) {
                    (value, block.end - block.start)
                } else {
                    (block.start, value)
                };
                timeline::edit_block(events, i, start, hold)?;
                self.selected_block = None;
            }
            Edit::Low | Edit::Full => {
                let mut next = self.settings.clone();
                if edit == Edit::Low {
                    next.low = byte()?
                } else {
                    next.full = byte()?
                }
                if next.full > 100 || next.low.saturating_add(5) >= next.full {
                    return Err(tr("The two levels must be at least 6% apart, between 1 and 100%.").into());
                }
                self.save_settings(next)?;
            }
        }
        self.edit = None;
        self.persist_macros();
        if self.notice.as_ref().is_none_or(|(error, _)| !error) {
            self.notice = None;
        }
        Ok(())
    }

    /// Keep a valid value when the box loses focus. Report and drop an invalid one.
    pub fn finish_edit(&mut self, cx: &mut Context<Self>) {
        if self.edit.is_some() {
            if let Err(e) = self.save_edit(cx) {
                self.error(e);
            }
            self.edit = None;
            cx.notify();
        }
    }
}
