// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
const LANE_HEIGHT: f32 = 40.;
use protocol::{MACRO_KEYBOARD, MACRO_MODIFIER, MACRO_MOUSE, MacroEvent};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub(super) struct Block {
    pub index: usize,
    pub release: Option<usize>,
    pub start: u32,
    pub end: u32,
    pub kind: u8,
    pub button: u8,
}
fn paired(kind: u8) -> bool {
    matches!(kind, MACRO_KEYBOARD | MACRO_MODIFIER | MACRO_MOUSE)
}
fn timed(events: &[MacroEvent]) -> Vec<(u32, usize, MacroEvent)> {
    let mut at = 0;
    events
        .iter()
        .copied()
        .enumerate()
        .map(|(i, e)| {
            let row = (at, i, e);
            at += u32::from(e.delay_ms);
            row
        })
        .collect()
}
pub(super) fn blocks(events: &[MacroEvent]) -> Vec<Block> {
    let mut held = BTreeMap::new();
    let mut out = Vec::new();
    for (at, i, e) in timed(events) {
        if !paired(e.kind) {
            out.push(Block {
                index: i,
                release: None,
                start: at,
                end: at,
                kind: e.kind,
                button: e.button,
            });
        } else if e.down {
            held.insert((e.kind, e.button), (i, at));
        } else if let Some((index, start)) = held.remove(&(e.kind, e.button)) {
            out.push(Block {
                index,
                release: Some(i),
                start,
                end: at,
                kind: e.kind,
                button: e.button,
            });
        }
    }
    for ((kind, button), (index, start)) in held {
        out.push(Block {
            index,
            release: None,
            start,
            end: start,
            kind,
            button,
        });
    }
    out.sort_by_key(|b| b.index);
    out
}
fn replace_times(events: &mut Vec<MacroEvent>, mut rows: Vec<(u32, usize, MacroEvent)>) -> Result<(), String> {
    rows.sort_by_key(|(at, i, _)| (*at, *i));
    // Delays follow events on the wire; there is no leading-wait command.
    if rows.first().is_some_and(|r| r.0 != 0) {
        return Err(tr("The first step must start at 0 ms.").into());
    }
    let mut held = BTreeMap::new();
    for (_, _, e) in &rows {
        e.validate().map_err(|e| e.to_string())?;
        if paired(e.kind) {
            if e.down {
                if held.insert((e.kind, e.button), ()).is_some() {
                    return Err(tr("Two holds of the same key overlap.").into());
                }
            } else if held.remove(&(e.kind, e.button)).is_none() {
                return Err(tr("A release has no matching press.").into());
            }
        }
    }
    if !held.is_empty() {
        return Err(tr("The macro has a key that is never released.").into());
    }
    let mut next = Vec::new();
    for (i, (at, _, event)) in rows.iter().enumerate() {
        let mut event = *event;
        if let Some((following, _, _)) = rows.get(i + 1) {
            event.delay_ms = u16::try_from(following - at).map_err(|_| tr("The delay is longer than 65535 ms."))?;
        }
        next.push(event);
    }
    *events = next;
    Ok(())
}
pub(super) fn edit_block(events: &mut Vec<MacroEvent>, index: usize, start: u32, hold: u32) -> Result<(), String> {
    let block = blocks(events).into_iter().find(|b| b.index == index).ok_or(tr("Select the step again."))?;
    let end = start.checked_add(hold).ok_or(tr("The time is too long."))?;
    let mut rows = timed(events);
    rows[index].0 = start;
    if let Some(release) = block.release {
        rows[release].0 = end;
    }
    replace_times(events, rows)
}
pub(super) fn remove_event(events: &mut Vec<MacroEvent>, index: usize) -> Result<(), String> {
    let Some(block) = blocks(events).into_iter().find(|b| b.index == index || b.release == Some(index)) else {
        return Ok(());
    };
    let mut rows: Vec<_> = timed(events)
        .into_iter()
        .filter(|(_, i, _)| *i != block.index && Some(*i) != block.release)
        .collect();
    if let Some((first, _, _)) = rows.first().copied() {
        for row in &mut rows {
            row.0 -= first;
        }
    }
    replace_times(events, rows)
}
pub(super) fn lane_name(kind: u8, button: u8) -> String {
    match kind {
        MACRO_KEYBOARD => actions::key_name(button).into(),
        MACRO_MOUSE => actions::mouse_name(button).into(),
        MACRO_MODIFIER => {
            let i = button.trailing_zeros() as usize;
            lingbao_i18n::fill(if i < 4 { tr("Left {}") } else { tr("Right {}") }, &[&MODIFIERS[i % 4]])
        }
        _ => trf!("Move {}", button),
    }
}
impl Control {
    pub(super) fn macro_timeline(&self, seq: &Sequence, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let blocks = blocks(&seq.events);
        let mut lanes = Vec::new();
        for b in &blocks {
            if !lanes.contains(&(b.kind, b.button)) {
                lanes.push((b.kind, b.button));
            }
        }
        let total = blocks.iter().map(|b| b.end).max().unwrap_or(400).max(100);
        let selected = self.selected_block;
        let height = lanes.len().max(1) as f32 * LANE_HEIGHT + 36.;
        let mut timeline = div().relative().h(px(height));
        for (lane, (kind, key)) in lanes.iter().enumerate() {
            timeline = timeline.child(
                hint(p, lane_name(*kind, *key))
                    .absolute()
                    .left_0()
                    .top(px(12. + lane as f32 * LANE_HEIGHT))
                    .w(px(88.))
                    .truncate(),
            );
        }
        let mut plot = div().relative().h_full().ml(px(90.));
        for lane in 0..lanes.len() {
            plot = plot.child(div().absolute().top(px(36. + lane as f32 * LANE_HEIGHT)).w_full().h(px(1.)).bg(p.line));
        }
        for b in blocks {
            let lane = lanes.iter().position(|v| *v == (b.kind, b.button)).unwrap_or(0);
            let width = ((b.end - b.start) as f32 / total as f32).max(0.008);
            plot = plot.child(
                area(
                    cx,
                    ("block", b.index),
                    trf!("{}, {} ms, held {} ms", lane_name(b.kind, b.button), b.start, b.end - b.start),
                    move |s, _, _| s.selected_block = Some(b.index),
                )
                .absolute()
                .left(relative(b.start as f32 / total as f32 * 0.98))
                .top(px(8. + lane as f32 * LANE_HEIGHT))
                .w(relative(width * 0.98))
                .min_w(px(6.))
                .h(px(22.))
                .rounded(px(3.))
                .bg(if selected == Some(b.index) { p.accent } else { p.ink })
                .hover(|s| s.bg(if selected == Some(b.index) { p.accent_hover } else { p.muted }))
                .focus_visible(|s| s.border_2().border_color(p.accent)),
            );
        }
        for i in 0..=4 {
            plot = plot.child(
                hint(p, format!("{}{}", total * i / 4, if i == 4 { " ms" } else { "" }))
                    .font_family(NUMERAL)
                    .absolute()
                    .bottom_0()
                    .when(i == 4, |r| r.right_0())
                    .when(i != 4, |r| r.left(relative(i as f32 * 0.245))),
            );
        }
        timeline = timeline.child(plot);
        if seq.events.is_empty() {
            timeline = timeline.child(hint(p, tr("Press Record to start")).absolute().top(px(12.)));
        }
        timeline
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_edit_reorders_pairs_without_losing_ticks() {
        let e = |down, key, delay_ms| MacroEvent {
            kind: MACRO_KEYBOARD,
            down,
            button: key,
            delay_ms,
        };
        let tick = MacroEvent {
            kind: protocol::MACRO_HORIZONTAL,
            down: false,
            button: 4,
            delay_ms: 10,
        };
        let mut events = vec![tick, e(true, 4, 10), e(true, 5, 20), e(false, 4, 10), e(false, 5, 0)];
        edit_block(&mut events, 1, 30, 30).unwrap();
        let b = blocks(&events);
        let a = b.iter().find(|b| b.button == 4 && b.kind == MACRO_KEYBOARD).unwrap();
        assert_eq!((a.start, a.end), (30, 60));
        assert_eq!((events[0].kind, events[0].button), (tick.kind, tick.button));
        let copy = events.clone();
        assert!(edit_block(&mut events, 0, u32::MAX, 10).is_err());
        assert_eq!(events, copy);
        remove_event(&mut events, a.index).unwrap();
        assert_eq!(events.len(), 3);
    }
}
