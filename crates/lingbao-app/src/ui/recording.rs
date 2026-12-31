// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use actions::{keys, mouse_name, short_name};
#[cfg(test)]
use protocol::Action;
use protocol::{KEY_MODIFIERS, MACRO_HORIZONTAL, MACRO_KEYBOARD, MACRO_MODIFIER, MACRO_MOUSE, MACRO_VERTICAL, MAX_EVENTS, MOUSE_BUTTONS, MacroEvent};
use std::time::Instant;

const MOUSE_INPUTS: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Navigate(NavigationDirection::Back),
    MouseButton::Navigate(NavigationDirection::Forward),
];
const LIMIT: &str = "The macro is full. Delete some steps before recording more.";
const PAIR: usize = 2;

use actions::key_usage;

fn event_name(event: MacroEvent) -> String {
    let kind = match event.kind {
        MACRO_MOUSE => mouse_name(event.button).to_owned(),
        MACRO_KEYBOARD => keys().find(|(code, _)| *code == event.button).map_or(tr(UNKNOWN), |(_, name)| name).to_owned(),
        MACRO_MODIFIER => {
            let index = event.button.trailing_zeros() as usize;
            let side = if index < 4 { tr("Left {}") } else { tr("Right {}") };
            lingbao_i18n::fill(side, &[&MODIFIERS[index % 4]])
        }
        MACRO_HORIZONTAL | MACRO_VERTICAL => {
            let direction = match (event.kind, event.down) {
                (MACRO_HORIZONTAL, true) => tr("Move left, {}"),
                (MACRO_HORIZONTAL, false) => tr("Move right, {}"),
                (_, true) => tr("Move up, {}"),
                (_, false) => tr("Move down, {}"),
            };
            return lingbao_i18n::fill(direction, &[&event.button]);
        }
        _ => return tr(UNKNOWN).into(),
    };
    if event.down { trf!("Press {}", kind) } else { trf!("Release {}", kind) }
}

fn same_key(a: MacroEvent, b: MacroEvent) -> bool {
    a.kind == b.kind && a.button == b.button
}

#[cfg(test)]
use super::timeline::remove_event;

impl Recorder {
    fn push(&mut self, events: &mut Vec<MacroEvent>, event: MacroEvent, now: Instant) -> Result<(), &'static str> {
        if !self.active {
            return Ok(());
        }
        let held = self.held.iter().position(|&e| same_key(e, event));
        match (event.down, held) {
            // Reserve room for every release, including when focus is lost.
            (true, None) if events.len() + self.held.len() + PAIR > MAX_EVENTS => {
                return Err(LIMIT);
            }
            (true, None) => self.held.push(event),
            (false, Some(i)) => {
                self.held.remove(i);
            }
            _ => return Ok(()),
        }
        self.append(events, event, now);
        Ok(())
    }

    fn append(&mut self, events: &mut Vec<MacroEvent>, event: MacroEvent, now: Instant) {
        if let Some(last) = self.last
            && let Some(previous) = events.last_mut()
        {
            previous.delay_ms = u16::try_from(now.saturating_duration_since(last).as_millis()).unwrap_or(u16::MAX);
        }
        events.push(event);
        self.last = Some(now);
    }

    fn finish(&mut self, events: &mut Vec<MacroEvent>, now: Instant) {
        while let Some(held) = self.held.pop() {
            self.append(events, MacroEvent { down: false, ..held }, now);
        }
        self.active = false;
        self.last = None;
    }
}

impl Control {
    pub fn stop_recording(&mut self) {
        if !self.recorder.active {
            return;
        }
        if let Some(seq) = self.draft.sequences.get_mut(self.recorder.selected) {
            self.recorder.finish(&mut seq.events, Instant::now());
        } else {
            self.recorder = Recorder::default();
        }
        self.persist_macros();
    }

    fn record_event(&mut self, kind: u8, button: u8, down: bool, cx: &mut Context<Self>) {
        if !self.recorder.active {
            return;
        }
        let event = MacroEvent {
            kind,
            button,
            down,
            delay_ms: 0,
        };
        if let Some(seq) = self.draft.sequences.get_mut(self.recorder.selected)
            && (self.recorder.push(&mut seq.events, event, Instant::now()).is_err() || seq.events.len() == MAX_EVENTS)
        {
            self.stop_recording();
            self.error(tr(LIMIT));
        }
        self.persist_macros();
        cx.notify();
    }

    fn record_key(&mut self, key: &str, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.recorder.active || !self.record_focus.is_focused(window) {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        if key == "escape" {
            self.stop_recording();
            self.focus.focus(window, cx);
            cx.notify();
        } else if let Some(code) = key_usage(key) {
            self.record_event(MACRO_KEYBOARD, code, down, cx);
        } else if down {
            self.error(tr("Skipped a key that is not supported. Use letters, digits, Enter, Space or F1-F12."));
            cx.notify();
        }
    }

    pub(super) fn recording_pad(&self, seq: &Sequence, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let latest = seq.events.last().copied().map(event_name).unwrap_or_else(|| tr("Nothing recorded yet").into());
        let mut pad = column()
            .gap(px(UNIT))
            .items_center()
            .justify_center()
            .rounded(px(CONTROL_RADIUS))
            .border_1()
            .border_color(p.accent)
            .bg(p.field)
            .h(px(UNIT * 20.))
            .track_focus(&self.record_focus)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(latest))
            .child(hint(p, tr("Type or click inside this box")))
            .child(hint(p, format!("{} / {MAX_EVENTS}", seq.events.len())).font_family(NUMERAL))
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.is_held {
                    w.prevent_default();
                    cx.stop_propagation();
                } else {
                    s.record_key(&e.keystroke.key, true, w, cx);
                }
            }))
            .capture_key_up(cx.listener(|s, e: &KeyUpEvent, w, cx| s.record_key(&e.keystroke.key, false, w, cx)))
            .on_modifiers_changed(cx.listener(|s, e: &ModifiersChangedEvent, w, cx| {
                if !s.record_focus.is_focused(w) {
                    return;
                }
                let m = e.modifiers;
                for (mask, down) in KEY_MODIFIERS[1..].iter().zip([m.control, m.shift, m.alt, m.platform]) {
                    s.record_event(MACRO_MODIFIER, *mask, down, cx);
                }
            }))
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                s.stop_recording();
                cx.notify();
            }));
        for (mouse, mask) in MOUSE_INPUTS.into_iter().zip(MOUSE_BUTTONS) {
            pad = pad
                .on_mouse_down(mouse, cx.listener(move |s, _, _, cx| s.record_event(MACRO_MOUSE, mask, true, cx)))
                .on_mouse_up(mouse, cx.listener(move |s, _, _, cx| s.record_event(MACRO_MOUSE, mask, false, cx)))
                .on_mouse_up_out(mouse, cx.listener(move |s, _, _, cx| s.record_event(MACRO_MOUSE, mask, false, cx)));
        }
        let header = row()
            .justify_between()
            .child(section(trf!(
                "Recording {}, {} s",
                short_name(&seq.name),
                self.recorder.started.map_or(0, |t| t.elapsed().as_secs())
            )))
            .child(primary(cx, "stop-recording", tr("Stop"), |s, w, cx| {
                s.stop_recording();
                s.focus.focus(w, cx);
            }));
        let instructions = tr("Press Esc or click outside to stop. Do not type passwords here. Windows shortcuts still work.");
        column().gap(px(PANEL_GAP)).child(header).child(pad).child(hint(p, instructions))
    }
}
#[cfg(test)]
mod tests {
    use super::{
        Action, Instant, LIMIT, MACRO_KEYBOARD, MACRO_MOUSE, MAX_EVENTS, MOUSE_BUTTONS, MacroEvent, PAIR, Profile, Recorder, Sequence, key_usage, protocol,
        remove_event,
    };
    use std::time::Duration;

    const KEY: MacroEvent = MacroEvent {
        kind: MACRO_KEYBOARD,
        button: 0x04,
        down: true,
        delay_ms: 0,
    };
    const CLICK: MacroEvent = MacroEvent {
        kind: MACRO_MOUSE,
        button: MOUSE_BUTTONS[0],
        ..KEY
    };

    #[test]
    fn focused_recording_pairs_held_keys_and_times_previous_events() {
        let mut recorder = Recorder::default();
        let mut events = vec![];
        let now = Instant::now();
        recorder.push(&mut events, KEY, now).unwrap();
        assert!(events.is_empty());
        recorder.active = true;
        for _ in 0..2 {
            recorder.push(&mut events, KEY, now).unwrap();
        }
        recorder.push(&mut events, CLICK, now + Duration::from_millis(29)).unwrap();
        recorder.finish(&mut events, now + Duration::from_secs(70));
        assert_eq!(
            events,
            [
                MacroEvent { delay_ms: 29, ..KEY },
                MacroEvent { delay_ms: u16::MAX, ..CLICK },
                MacroEvent { down: false, ..CLICK },
                MacroEvent { down: false, ..KEY }
            ]
        );
        assert!(!recorder.active);
        assert!(recorder.held.is_empty());
        remove_event(&mut events, 3).unwrap();
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.kind == MACRO_MOUSE));
        assert_eq!(key_usage("a"), Some(KEY.button));
        assert_eq!(key_usage("F12"), Some(0x45));
        assert_eq!(key_usage("F13"), None);
    }

    #[test]
    fn limit_reserves_release_even_if_next_press_is_rejected() {
        let mut recorder = Recorder {
            active: true,
            ..Recorder::default()
        };
        let mut events = vec![KEY; MAX_EVENTS - PAIR];
        let now = Instant::now();
        recorder.push(&mut events, CLICK, now).unwrap();
        assert_eq!(recorder.push(&mut events, KEY, now), Err(LIMIT));
        recorder.finish(&mut events, now);
        assert_eq!(events.len(), MAX_EVENTS);
        assert_eq!(events.last(), Some(&MacroEvent { down: false, ..CLICK }));
    }

    #[test]
    fn deleting_sequence_resets_its_keys_and_preserves_shared_references() {
        let mut profile = Profile {
            sequences: ["A", "B", "C"]
                .map(|name| Sequence {
                    name: name.into(),
                    events: vec![KEY, MacroEvent { down: false, ..KEY }],
                })
                .to_vec(),
            ..Profile::default()
        };
        profile.keys[1] = Some(Action::Macro { slot: 1, mode: 2 });
        profile.keys[2] = Some(Action::Repeat { slot: 2, count: 5 });
        profile.keys[3] = Some(Action::Macro { slot: 2, mode: 3 });
        profile.remove_sequence(1);
        assert_eq!(profile.keys[1], protocol::DEFAULT_KEYS[1]);
        assert_eq!(profile.keys[2], Some(Action::Repeat { slot: 1, count: 5 }));
        assert_eq!(profile.keys[3], Some(Action::Macro { slot: 1, mode: 3 }));
        assert_eq!(profile.sequences[1].name, "C");
        profile.validate().unwrap();
    }
}
