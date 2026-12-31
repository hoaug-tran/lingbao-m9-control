// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! The thin gap around the two main buttons, as lines in space so that it keeps its width on any slope.
use super::{shape::*, vector::*};
use std::sync::LazyLock;

struct Gaps {
    lines: Vec<[[f32; 3]; 2]>,
    /// Which lines pass near each unit of the length.
    near: Vec<Vec<usize>>,
}
/// Where the gap runs beside a button, straight from the end of the slot to where it turns.
const SIDE: f32 = 107.;
const TURN: f32 = 204.;
/// The gap behind the buttons.
const BACK: f32 = 218.;

/// Right half of the gaps. The left half mirrors it.
static GAPS: LazyLock<Gaps> = LazyLock::new(|| {
    let on_roof = |x: f32, y: f32| [x, y - PIVOT, DESK + section(y).height(x)];
    let step = |from: f32, to: f32, i: usize, count: usize| from + (to - from) * i as f32 / count as f32;
    let start = SLOT_END - 1.;
    let corner = half_width(start);
    let mut path: Vec<_> = (0..=60).map(|i| on_roof(step(corner, SIDE, i, 60), step(start, TURN, i, 60))).collect();
    let inner = SIDE - (BACK - TURN);
    path.extend((1..=10).map(|i| {
        let (sin, cos) = (i as f32 / 10. * std::f32::consts::FRAC_PI_2).sin_cos();
        on_roof(inner + (SIDE - inner) * cos, TURN + (BACK - TURN) * sin)
    }));
    path.extend((1..=16).map(|i| on_roof(step(inner, 0., i, 16), BACK)));
    // Between the buttons, back to the wheel.
    path.extend((1..=22).map(|i| on_roof(0., step(BACK, GAP_END, i, 22))));
    let lines: Vec<_> = path.windows(2).map(|pair| [pair[0], pair[1]]).collect();
    let near = (0..BACK as usize + 6)
        .map(|y| {
            let y = y as f32 + 0.5 - PIVOT;
            let close = |[a, b]: &[[f32; 3]; 2]| y > a[1].min(b[1]) - 4. && y < a[1].max(b[1]) + 4.;
            (0..lines.len()).filter(|i| close(&lines[*i])).collect()
        })
        .collect();
    Gaps { lines, near }
});

/// How much of a gap covers a point of the shell. `sharp` is pixels per unit.
pub(super) fn gap_at([x, y, z]: [f32; 3], sharp: f32) -> f32 {
    const RADIUS: f32 = 0.85;
    let point = [x.abs(), y, z];
    // Most of the shell is far from every gap.
    if (5. ..90.).contains(&point[0]) && (40. ..210.).contains(&(y + PIVOT)) {
        return 0.;
    }
    let near = GAPS.near.get((y + PIVOT).max(0.) as usize).into_iter().flatten();
    let distance = near.map(|&i| {
        let [a, b] = GAPS.lines[i];
        let (along, from) = (minus(b, a), minus(point, a));
        let t = (dot(from, along) / dot(along, along).max(1e-6)).clamp(0., 1.);
        let off = minus(from, along.map(|v| v * t));
        dot(off, off)
    });
    ((RADIUS - distance.fold(f32::MAX, f32::min).sqrt()) * sharp + 0.5).clamp(0., 1.)
}
