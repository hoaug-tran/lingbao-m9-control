// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use lingbao_core::ChargeState;
use std::{cell::Cell, rc::Rc};

const DAY: u64 = 86400;
const CHART_HEIGHT: f32 = 190.;
const LABEL_MERGE_SECS: u64 = 10 * 60;
const LABEL_SPACE: f32 = 24.;
fn merged_charges(charges: &[(u64, u64)], start: u64, end: u64) -> Option<(u64, u64)> {
    let mut merged: Vec<(u64, u64)> = Vec::new();
    for &(a, b) in charges {
        if let Some(last) = merged.last_mut()
            && a.saturating_sub(last.1) < LABEL_MERGE_SECS
        {
            last.1 = b.max(last.1);
        } else {
            merged.push((a, b));
        }
    }
    merged
        .into_iter()
        .filter(|&(a, b)| a <= end && b >= start)
        .map(|(a, b)| (a.max(start), b.min(end)))
        .max_by_key(|(a, b)| b - a)
}
/// Shortest span drawn when there is little history.
const MIN_SPAN: u64 = 2 * 3600;
const MAX_TICKS: u64 = 6;
const TICK_STEPS: [u64; 6] = [30 * 60, 3600, 2 * 3600, 3 * 3600, 6 * 3600, DAY];

/// Round local times inside the window. `offset` is the local offset from UTC in seconds.
fn ticks(start: u64, end: u64, offset: i64) -> Vec<u64> {
    let span = end - start;
    let step = TICK_STEPS.into_iter().find(|s| span / s <= MAX_TICKS).unwrap_or(DAY);
    let local = start.saturating_add_signed(offset);
    let first = local.div_ceil(step) * step;
    (first..)
        .step_by(step as usize)
        .map(|at| at.saturating_add_signed(-offset))
        // The right edge belongs to the "now" label.
        .take_while(|at| *at <= end - span / 9)
        .collect()
}

fn clock(at: u64, week: bool) -> String {
    let Some(date) = i64::try_from(at)
        .ok()
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|d| d.with_timezone(&chrono::Local))
    else {
        return tr(UNKNOWN).into();
    };
    if week {
        use chrono::Datelike;
        tr(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][date.weekday().num_days_from_monday() as usize]).into()
    } else {
        date.format("%H:%M").to_string()
    }
}
/// Zero-width box at `x`, so that its text is centred on that point.
fn centred(x: f32, text: Div) -> Div {
    div()
        .absolute()
        .left(relative(x))
        .w_0()
        .flex()
        .justify_center()
        .child(text.flex_shrink_0().whitespace_nowrap())
}
impl Control {
    pub(super) fn history_chart(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let end = now();
        let longest = if self.week { 7 * DAY } else { DAY };
        let runs_here = || {
            self.history
                .trusted_runs()
                .flat_map(|run| run.iter())
                .filter(|r| r.cell == self.settings.cell && r.at >= end - longest)
        };
        let oldest = runs_here().map(|r| r.at).min().unwrap_or(end - longest);
        let span = end.saturating_sub(oldest).clamp(MIN_SPAN, longest);
        let start = end - span;
        let low = self.settings.low;
        let offset = i64::from(chrono::Local::now().offset().local_minus_utc());
        let mut runs = Vec::new();
        let mut charges = Vec::new();
        for run in self.history.trusted_runs() {
            let points = run
                .iter()
                .filter(|r| r.cell == self.settings.cell && (start..=end).contains(&r.at))
                .map(|r| ((r.at - start) as f32 / span as f32, f32::from(r.percent)))
                .collect::<Vec<_>>();
            if !points.is_empty() {
                let charging = run[0].state == ChargeState::Charging;
                if charging {
                    charges.push((run[0].at, run.last().unwrap().at));
                }
                runs.push((charging, points));
            }
        }
        let label = merged_charges(&charges, start, end);
        let (left, right) = runs
            .iter()
            .flat_map(|(_, points)| points)
            .fold((1_f32, 0_f32), |(left, right), &(x, _)| (left.min(x), right.max(x)));
        let data_at_right = left + right >= 1.;
        let hover = self.chart_hover;
        let hover_time = hover.map(|(x, _)| start + (x.clamp(0., 1.) * span as f32) as u64);
        let hover_sample = hover_time.and_then(|at| {
            self.history
                .charge_readings()
                .filter(|(_, trust)| trust.is_trusted())
                .map(|(r, _)| r)
                .filter(|r| r.cell == self.settings.cell && (start..=end).contains(&r.at) && r.at.abs_diff(at) <= lingbao_core::MAX_GAP_SECS)
                .min_by_key(|r| r.at.abs_diff(at))
        });
        let hover_percent = hover_sample.map(|s| f32::from(s.percent));
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let paint_bounds = bounds.clone();
        let plot = canvas(
            |_, _, _| (),
            move |b, _, w, _| {
                paint_bounds.set(b);
                let width = b.size.width - px(8.);
                let height = b.size.height - px(LABEL_SPACE);
                let at = |x, y| point(b.origin.x + px(4.) + width * x, b.origin.y + px(4.) + height * (1. - y / 100.));
                w.paint_quad(fill(Bounds::new(at(0., 0.), size(width, px(1.))), p.edge));
                let mut x = px(0.);
                while x < width {
                    w.paint_quad(fill(
                        Bounds::new(point(at(0., f32::from(low)).x + x, at(0., f32::from(low)).y), size(px(2.), px(1.))),
                        p.low,
                    ));
                    x += px(6.);
                }
                let mut last = None;
                for (charging, points) in runs {
                    // Dots join two runs when the mouse was away in between.
                    if let (Some(from), Some(&(x, y))) = (last, points.first()) {
                        let (from, to): (gpui::Point<gpui::Pixels>, _) = (from, at(x, y));
                        let steps = (f32::from(to.x - from.x) / 6.) as usize;
                        for i in 1..steps {
                            let pos = from + (to - from) * (i as f32 / steps as f32);
                            w.paint_quad(fill(Bounds::new(pos - point(px(1.), px(1.)), size(px(2.), px(2.))), p.muted).corner_radii(px(1.)));
                        }
                    }
                    let (Some(&(first_x, first_y)), Some(&(last_x, _))) = (points.first(), points.last()) else {
                        continue;
                    };
                    let color = if charging { p.good } else { p.ink };
                    if charging {
                        w.paint_quad(fill(
                            Bounds::new(at(first_x, 100.), size(width * (last_x - first_x).max(0.001), height)),
                            p.good.opacity(0.13),
                        ));
                    }
                    let mut area = PathBuilder::fill();
                    area.move_to(at(first_x, 0.));
                    area.line_to(at(first_x, first_y));
                    let mut stroke = PathBuilder::stroke(px(if charging { 2.5 } else { 2. }));
                    stroke.move_to(at(first_x, first_y));
                    for &(x, y) in points.iter().skip(1) {
                        stroke.line_to(at(x, y));
                        area.line_to(at(x, y));
                    }
                    if points.len() == 1 {
                        stroke.line_to(at(if first_x > 0.99 { first_x - 0.012 } else { first_x + 0.012 }, first_y));
                    }
                    area.line_to(at(last_x, 0.));
                    area.close();
                    if let Ok(path) = area.build() {
                        w.paint_path(path, p.ink.opacity(0.07));
                    }
                    if let Ok(path) = stroke.build() {
                        w.paint_path(path, color);
                    }
                    last = points.last().copied().map(|(x, y)| at(x, y));
                }
                if let Some(pos) = last {
                    w.paint_quad(fill(Bounds::new(pos - point(px(3.), px(3.)), size(px(6.), px(6.))), p.ink).corner_radii(px(3.)));
                }
                if let Some(percent) = hover_percent {
                    w.paint_quad(fill(Bounds::new(at(0., percent), size(width, px(1.))), p.muted.opacity(0.6)));
                }
                if let Some((x, _)) = hover {
                    w.paint_quad(fill(Bounds::new(at(x, 100.), size(px(1.), height)), p.muted.opacity(0.6)));
                }
            },
        )
        .size_full();
        let mut chart = div()
            .id("history-chart")
            .relative()
            .h(px(CHART_HEIGHT))
            .child(plot)
            .on_mouse_move(cx.listener(move |s, e: &gpui::MouseMoveEvent, _, cx| {
                let b = bounds.get();
                let x = (f32::from(e.position.x - b.origin.x) - 4.) / (f32::from(b.size.width) - 8.);
                s.chart_hover = Some((x.clamp(0., 1.), 0.));
                cx.notify();
            }))
            .on_hover(cx.listener(|s, hovered, _, cx| {
                if !hovered {
                    s.chart_hover = None;
                    cx.notify();
                }
            }))
            .child(
                hint(p, trf!("Low battery alert {}%", low))
                    .absolute()
                    .when(data_at_right, |v| v.left_0())
                    .when(!data_at_right, |v| v.right_0())
                    .top(relative((1. - f32::from(low) / 100.) * 0.87 - 0.10))
                    .text_size(px(11.)),
            );
        if let Some((a, b)) = label {
            let middle = ((a + b) as f32 / 2. - start as f32) / span as f32;
            chart = chart.child(centred(middle.clamp(0.08, 0.92), hint(p, trf!("Charged {}", duration((b - a) / 60))).text_size(px(11.))).bottom_0());
        }
        if let Some(sample) = hover_sample {
            chart = chart.child(
                hint(p, format!("{}  {}%", time(sample.at), sample.percent))
                    .bg(p.surface)
                    .p(px(4.))
                    .absolute()
                    .left(px(8.))
                    .top_0(),
            );
        }
        column()
            .gap(px(12.))
            .child(
                row()
                    .justify_between()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Battery level")))
                    .child(
                        segment_track(cx)
                            .child(segment(cx, "day", tr("24 hours"), !self.week, |s, _, _| s.week = false))
                            .child(segment(cx, "week", tr("7 days"), self.week, |s, _, _| s.week = true)),
                    ),
            )
            .child(chart)
            .child(
                div()
                    .relative()
                    .h(px(18.))
                    .w_full()
                    .children(
                        ticks(start, end, offset)
                            .into_iter()
                            .map(|at| centred((at - start) as f32 / span as f32, hint(p, clock(at, self.week)).font_family(NUMERAL))),
                    )
                    .child(hint(p, tr("Now")).absolute().right_0()),
            )
    }
}
#[test]
fn charge_labels_merge_and_pick_longest_visible() {
    assert_eq!(merged_charges(&[(100, 200), (500, 900), (1700, 1800)], 0, 2000), Some((100, 900)));
    assert_eq!(merged_charges(&[(100, 200), (800, 900)], 150, 840), Some((150, 200)));
}
#[test]
fn ticks_are_round_local_times() {
    let (end, offset) = (1_798_700_000, 7 * 3600);
    for span in [MIN_SPAN, 5 * 3600, 14 * 3600, DAY, 7 * DAY] {
        let ticks = ticks(end - span, end, offset);
        assert!((3..=7).contains(&ticks.len()), "{span}: {}", ticks.len());
        for at in ticks {
            assert!((end - span..=end).contains(&at));
            assert_eq!((at + offset as u64) % 1800, 0);
        }
    }
}
