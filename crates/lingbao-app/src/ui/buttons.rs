// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::actions::*;
use super::*;
use protocol::{Action, MEDIA_USAGES, MOUSE_BUTTONS, OFFICE_KEYS};

impl Control {
    pub fn capture_binding(&mut self, event: &KeyDownEvent) -> bool {
        let stroke = &event.keystroke;
        if stroke.key == "escape" {
            self.button_editor.capture = false;
            return true;
        }
        if let Some(key) = key_usage(&stroke.key) {
            let m = stroke.modifiers;
            let modifier = u8::from(m.control) | u8::from(m.shift) << 1 | u8::from(m.alt) << 2 | u8::from(m.platform) << 3;
            self.draft.keys[self.selected_button] = Some(Action::Keyboard { modifier, key });
            self.button_editor.modifier = modifier;
            self.button_editor.capture = false;
            return true;
        }
        false
    }
    pub(super) fn buttons(&self, cx: &Context<Self>) -> Div {
        let i = self.selected_button;
        let current = self.draft.keys[i].unwrap_or(Action::Mouse(1));
        let group = self.button_editor.group.unwrap_or_else(|| group_for(current));
        column()
            .gap(px(PANEL_GAP))
            .child(
                row()
                    .justify_between()
                    .child(section(tr(BUTTON_TITLES[i])))
                    .when(self.draft.keys[i] != protocol::DEFAULT_KEYS[i], |r| {
                        r.child(button(cx, "reset-button", tr("Reset"), move |s, _, _| {
                            s.draft.keys[i] = protocol::DEFAULT_KEYS[i];
                            s.button_editor = Default::default();
                        }))
                    }),
            )
            .child(row().child(segment_track(cx).children(GROUPS.into_iter().map(|(g, name)| {
                segment(cx, name, tr(name), group == g, move |s, _, _| {
                    s.button_editor.group = Some(g);
                    s.button_editor.capture = false;
                    s.edit = None;
                })
            }))))
            .child(self.action_options(group, current, cx))
    }
    fn action_options(&self, group: Group, current: Action, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let assign = |name: &'static str, action: Action| {
            choice(
                cx,
                name,
                tr(name),
                current == action || matches!((current, action), (Action::Fire { .. }, Action::Fire { .. })),
                move |s, _, _| {
                    s.draft.keys[s.selected_button] = Some(action);
                    s.edit = None;
                },
            )
        };
        match group {
            Group::Mouse => column()
                .gap(px(16.))
                .child(
                    row()
                        .flex_wrap()
                        .children(MOUSE_BUTTONS.into_iter().zip(MOUSE).map(|(mask, name)| assign(name, Action::Mouse(mask)))),
                )
                .child(
                    row()
                        .flex_wrap()
                        .children(DPI.into_iter().map(|(n, name)| assign(name, Action::Dpi(n))))
                        .child(assign(FIRE, Action::Fire { ms: 50, count: 2 })),
                )
                .when_some(
                    if let Action::Fire { ms, count } = current { Some((ms, count)) } else { None },
                    |r, (ms, count)| {
                        r.child(
                            column()
                                .child(setting(
                                    p,
                                    tr("Clicks per press"),
                                    "",
                                    self.field(cx, "fire-count", tr("Clicks per press"), Edit::FireCount, count, tr("times")),
                                ))
                                .child(setting(
                                    p,
                                    tr("Delay between clicks"),
                                    "",
                                    self.field(cx, "fire-delay", tr("Delay between clicks"), Edit::FireInterval, ms, "ms"),
                                )),
                        )
                    },
                ),
            Group::Keyboard | Group::Shortcut => {
                let modifier = if let Action::Keyboard { modifier, .. } = current {
                    modifier
                } else {
                    self.button_editor.modifier
                };
                let capture = self.button_editor.capture;
                let mut pane = column()
                    .gap(px(16.))
                    .child(
                        // Works like a text field: click it, then press the keys to assign.
                        area(cx, "capture-key", tr("Press a key or key combination"), |s, w, cx| {
                            s.button_editor.capture = !s.button_editor.capture;
                            s.focus.focus(w, cx);
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(44.))
                        .px(px(14.))
                        .rounded(px(CONTROL_RADIUS))
                        .border_1()
                        .border_color(if capture { p.accent } else { p.edge })
                        .bg(p.field)
                        .hover(|s| s.border_color(if capture { p.accent } else { p.ink }))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(if capture {
                            tr("Waiting for a key").to_owned()
                        } else {
                            action_name(&self.draft, Some(current))
                        }))
                        .child(hint(p, if capture { tr("Esc to cancel") } else { tr("Click here to change it") })),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .children([(1, "Ctrl"), (2, "Shift"), (4, "Alt"), (8, "Win")].into_iter().map(|(mask, name)| {
                                choice(cx, name, name, modifier & mask != 0, move |s, _, _| {
                                    let next = modifier ^ mask;
                                    s.button_editor.modifier = next;
                                    let key = if let Some(Action::Keyboard { key, .. }) = s.draft.keys[s.selected_button] {
                                        key
                                    } else {
                                        0
                                    };
                                    if next != 0 || key != 0 {
                                        s.draft.keys[s.selected_button] = Some(Action::Keyboard { modifier: next, key });
                                    }
                                })
                            })),
                    )
                    .child(
                        row().flex_wrap().children(
                            [0x29, 0x2b, 0x46, 0x47, 0x48, 0x53]
                                .into_iter()
                                .map(|key| assign(key_name(key), Action::Keyboard { modifier, key })),
                        ),
                    );
                if group == Group::Shortcut {
                    pane = pane.child(line(p)).child(
                        row()
                            .flex_wrap()
                            .children(OFFICE_KEYS.into_iter().zip(OFFICE).map(|(key, name)| assign(name, Action::Office(key)))),
                    );
                }
                pane
            }
            Group::Media => column()
                .gap(px(16.))
                .child(
                    row()
                        .flex_wrap()
                        .children(MEDIA_USAGES.into_iter().zip(MEDIA).map(|(key, name)| assign(name, Action::Media(key)))),
                )
                .child(line(p))
                .child(
                    row()
                        .flex_wrap()
                        .children(SYSTEM.into_iter().map(|(key, name)| assign(name, Action::System(key)))),
                ),
            Group::Macro => {
                let slot = match current {
                    Action::Macro { slot, .. } | Action::Repeat { slot, .. } if slot != u8::MAX => Some(slot),
                    _ => None,
                };
                let mut pane = column().gap(px(20.)).child(
                    column()
                        .gap(px(8.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Run macro")))
                        .child(
                            row()
                                .flex_wrap()
                                .children(self.draft.sequences.iter().enumerate().filter(|(_, s)| !s.events.is_empty()).map(|(i, seq)| {
                                    choice(cx, ("macro-choice", i), short_name(&seq.name), slot == Some(i as u8), move |s, _, _| {
                                        s.draft.keys[s.selected_button] = Some(Action::Macro { slot: i as u8, mode: 0 })
                                    })
                                }))
                                .child(button(cx, "new-macro", tr("Record new macro"), |s, w, cx| s.record_new_macro(w, cx))),
                        ),
                );
                if let Some(slot) = slot {
                    pane = pane.child(self.play_modes(self.selected_button, slot, current, cx));
                } else if matches!(current, Action::Macro { .. } | Action::Repeat { .. }) {
                    pane = pane.child(hint(p, tr(MACRO_OLD)));
                }
                pane
            }
        }
    }
    /// Pick how a macro runs on one button. The last mode carries its own count.
    pub(super) fn play_modes(&self, target: usize, slot: u8, current: Action, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let now = play_mode(current);
        column()
            .child(div().font_weight(FontWeight::SEMIBOLD).mb(px(UNIT)).child(tr("Playback")))
            .children(MODES.into_iter().enumerate().map(|(i, (name, help))| {
                let selected = now == Some(i);
                let count = if let Action::Repeat { count, .. } = current { count } else { 2 };
                div()
                    .relative()
                    .child(
                        list_row(cx, ("play-mode", i), selected, move |s, _, _| {
                            s.draft.keys[target] = Some(if i == REPEAT_MODE {
                                Action::Repeat { slot, count }
                            } else {
                                Action::Macro { slot, mode: i as u8 }
                            });
                        })
                        .accessibility_label(tr(name))
                        .child(
                            row()
                                .w_full()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .size(px(16.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .border_color(if selected { p.accent } else { p.edge })
                                        .border(px(if selected { 5. } else { 1. })),
                                )
                                .child(column().flex_1().items_start().child(tr(name)).child(hint(p, tr(help)))),
                        ),
                    )
                    .when(selected && i == REPEAT_MODE, |r| {
                        r.child(div().absolute().right_0().top(px(11.)).child(self.field(
                            cx,
                            "repeat-count",
                            tr("Set count"),
                            Edit::Repeat(target),
                            count,
                            tr("times"),
                        )))
                    })
            }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offered_keys_match_protocol() {
        assert_eq!(
            keys().map(|(k, _)| k).collect::<Vec<_>>(),
            (0..=u8::MAX).filter(|k| protocol::known_key(*k)).collect::<Vec<_>>()
        );
        for action in Profile::default().keys {
            assert_ne!(action_name(&Profile::default(), action), UNKNOWN);
        }
    }
}
