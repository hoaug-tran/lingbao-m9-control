// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use protocol::Action;
use std::time::Instant;
const COPY_NAME_CHARS: usize = 40;

impl Control {
    fn select_sequence(&mut self, index: usize) {
        self.stop_recording();
        self.recorder.selected = index;
        self.selected_block = None;
        self.edit = None;
        self.renaming_macro = false;
    }
    fn create_sequence(&mut self) {
        if self.draft.sequences.len() >= MAX_SEQUENCES {
            return self.error(tr(LIBRARY_FULL));
        }
        let mut number = 1;
        while self.draft.sequences.iter().any(|s| s.name == format!("Macro {number}")) {
            number += 1;
        }
        self.draft.sequences.push(Sequence {
            name: format!("Macro {number}"),
            events: Vec::new(),
        });
        self.select_sequence(self.draft.sequences.len() - 1);
    }
    pub(super) fn record_new_macro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft.sequences.len() >= MAX_SEQUENCES {
            return self.error(tr(LIBRARY_FULL));
        }
        self.navigate(Page::Macros, window, cx);
        self.create_sequence();
        self.recorder.active = true;
        self.recorder.started = Some(Instant::now());
        self.record_focus.focus(window, cx);
    }
    pub(super) fn rename_macro(&mut self, cx: &Context<Self>) {
        let index = self.recorder.selected;
        let name = self.macro_name.read(cx).value().trim().to_owned();
        if !lingbao_core::valid_name(&name) {
            return self.error(lingbao_core::StoreError::Name);
        }
        if self
            .draft
            .sequences
            .iter()
            .enumerate()
            .any(|(i, v)| i != index && v.name.eq_ignore_ascii_case(&name))
        {
            return self.error(tr("That macro name is taken."));
        }
        let old = self.draft.sequences[index].name.clone();
        for uploaded in &mut self.library.uploaded {
            if uploaded.name.eq_ignore_ascii_case(&old) {
                uploaded.name = name.clone();
            }
        }
        self.draft.sequences[index].name = name;
        self.renaming_macro = false;
        self.persist_macros();
    }
    fn duplicate_macro(&mut self, index: usize) {
        if self.draft.sequences.len() >= MAX_SEQUENCES {
            return self.error(tr(LIBRARY_FULL));
        }
        let mut copy = self.draft.sequences[index].clone();
        let base = copy.name.chars().take(COPY_NAME_CHARS).collect::<String>();
        let mut suffix = 2;
        loop {
            copy.name = format!("{base} ({suffix})");
            if !self.draft.sequences.iter().any(|s| s.name.eq_ignore_ascii_case(&copy.name)) {
                break;
            }
            suffix += 1;
        }
        self.draft.sequences.push(copy);
        self.select_sequence(self.draft.sequences.len() - 1);
    }
    pub(super) fn macro_list(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let mut list = column()
            .py(px(PANEL_Y))
            .px(px(24.))
            .gap(px(4.))
            .child(
                row()
                    .mb(px(12.))
                    .justify_between()
                    .child(section("Macro"))
                    .child(button(cx, "create-macro", tr("New"), |s, _, _| s.create_sequence())),
            );
        for (i, seq) in self.draft.sequences.iter().enumerate() {
            let used = self
                .draft
                .keys
                .iter()
                .enumerate()
                .filter_map(|(j, k)| match k {
                    Some(Action::Macro { slot, .. } | Action::Repeat { slot, .. }) if usize::from(*slot) == i => Some(tr(BUTTONS[j])),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let usage = if used.is_empty() { tr("Not assigned").into() } else { used.join(", ") };
            list = list.child(
                list_row(cx, ("sequence", i), i == self.recorder.selected, move |s, _, _| s.select_sequence(i))
                    .accessibility_label(seq.name.clone())
                    .child(
                        column()
                            .w_full()
                            .min_w_0()
                            .items_start()
                            .child(div().max_w_full().truncate().font_weight(FontWeight::SEMIBOLD).child(seq.name.clone()))
                            .child(hint(p, usage)),
                    ),
            );
        }
        div().size_full().child(list.id("macro-library").size_full().min_h_0().overflow_y_scroll())
    }
    pub(super) fn macros(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let index = self.recorder.selected;
        let Some(seq) = self.draft.sequences.get(index) else {
            return column()
                .gap(px(16.))
                .child(section(tr("Record your first macro")))
                .child(hint(p, tr("Press Record, then type or click as usual. Esc stops.")))
                .child(row().child(primary(cx, "first-macro", tr("Record"), |s, w, cx| s.record_new_macro(w, cx))));
        };
        if self.recorder.active {
            return self.recording_pad(seq, cx);
        }
        let heading = if self.renaming_macro {
            row()
                .child(text_field(cx, &self.macro_name))
                .child(primary(cx, "rename-macro", tr("Done"), |s, _, cx| s.rename_macro(cx)))
                .child(quiet(cx, "cancel-rename", tr("Cancel"), |s, _, _| s.renaming_macro = false))
        } else {
            row()
                .child(section(seq.name.clone()).flex_1().min_w_0().truncate())
                .child(quiet(cx, "rename-macro-open", tr("Rename"), move |s, w, cx| {
                    s.renaming_macro = true;
                    s.macro_name.update(cx, |input, cx| {
                        input.set_value(s.draft.sequences[index].name.clone(), w, cx);
                        input.focus(w, cx)
                    });
                }))
                .child(quiet(cx, "duplicate-macro", tr("Duplicate"), move |s, _, _| s.duplicate_macro(index)))
                .child(quiet(cx, "delete-macro", tr("Delete"), move |s, _, _| {
                    s.deleted_macro = Some(s.draft.remove_sequence(index));
                    s.recorder.selected = index.min(s.draft.sequences.len().saturating_sub(1));
                    s.selected_block = None;
                    s.info(tr("Macro deleted"));
                }))
                .child(primary(
                    cx,
                    "record",
                    if seq.events.is_empty() { tr("Record") } else { tr("Record more") },
                    move |s, w, cx| {
                        s.select_sequence(index);
                        s.recorder.active = true;
                        s.recorder.started = Some(Instant::now());
                        s.record_focus.focus(w, cx);
                    },
                ))
        };
        let mut pane = column()
            .gap(px(PANEL_GAP))
            .child(heading.min_h(px(CONTROL_HEIGHT)))
            .child(self.macro_timeline(seq, cx));
        if let Some(block) = self
            .selected_block
            .and_then(|i| timeline::blocks(&seq.events).into_iter().find(|b| b.index == i))
        {
            let name = timeline::lane_name(block.kind, block.button);
            pane = pane.child(
                row()
                    .gap(px(12.))
                    .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(hint(p, tr("Press at")))
                    .child(self.field(cx, "block-press", tr("Press at"), Edit::BlockPress(block.index), block.start, "ms"))
                    .when(block.release.is_some(), |r| {
                        r.child(hint(p, tr("Hold"))).child(self.field(
                            cx,
                            "block-hold",
                            tr("Hold"),
                            Edit::BlockHold(block.index),
                            block.end - block.start,
                            "ms",
                        ))
                    })
                    .child(button(cx, "delete-block", tr("Delete"), move |s, _, _| {
                        if let Err(e) = timeline::remove_event(&mut s.draft.sequences[index].events, block.index) {
                            s.error(e);
                        }
                        s.selected_block = None;
                    })),
            );
        }
        let runs = |key: Option<Action>| matches!(key, Some(Action::Macro { slot, .. } | Action::Repeat { slot, .. }) if usize::from(slot) == index);
        pane = pane.child(
            column()
                .gap(px(UNIT))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Assign to button")))
                .child(row().flex_wrap().children(BUTTONS.into_iter().enumerate().map(|(i, name)| {
                    let assigned = runs(self.draft.keys[i]);
                    choice(cx, ("assign", i), tr(name), assigned, move |s, _, _| {
                        if assigned {
                            s.draft.keys[i] = protocol::DEFAULT_KEYS[i];
                            return;
                        }
                        if s.draft.sequences[index].events.is_empty() {
                            return s.error(tr("Record the macro before assigning it."));
                        }
                        s.draft.keys[i] = Some(Action::Macro { slot: index as u8, mode: 0 });
                        s.selected_button = i;
                    })
                }))),
        );
        let target = Some(self.selected_button)
            .filter(|&i| runs(self.draft.keys[i]))
            .or_else(|| self.draft.keys.iter().position(|k| runs(*k)));
        if let Some(target) = target
            && let Some(current) = self.draft.keys[target]
        {
            pane = pane.child(self.play_modes(target, index as u8, current, cx));
        }

        pane
    }
}
