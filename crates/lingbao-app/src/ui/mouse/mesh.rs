// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Sheets of points that make up the mouse.
use super::{shape::*, vector::*};
use std::sync::LazyLock;

/// The whole mouse, lying flat.
pub(super) static MODEL: LazyLock<Vec<Sheet>> = LazyLock::new(|| shell_and_base().into_iter().chain(channel()).chain(side_buttons()).collect());

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    /// Units from the pivot, z toward the viewer.
    pub(super) at: [f32; 3],
    pub(super) normal: [f32; 3],
    /// Where the vertex reads its face and its wall. The base keeps its distance from the edge there.
    pub(super) face: [f32; 2],
    pub(super) wall: [f32; 2],
}
impl Vertex {
    /// From a place on the mouse: across, along, and above the desk.
    fn new([x, y, height]: [f32; 3], face: [f32; 2]) -> Self {
        Self {
            at: [x, y - PIVOT, DESK + height],
            normal: [0.; 3],
            face: [ORIGIN[0] + face[0], ORIGIN[1] + face[1]],
            wall: [0.; 2],
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Part {
    Shell,
    Base,
    /// Pieces set into the shell, colored from the top drawing.
    Inlay,
}
/// A sheet of points, seen from the side where its columns run right and its rows run down.
pub(super) struct Sheet {
    pub(super) part: Part,
    columns: usize,
    pub(super) points: Vec<Vertex>,
}
impl Sheet {
    fn new(part: Part, columns: usize, points: Vec<Vertex>) -> Self {
        let mut sheet = Self { part, columns, points };
        let mut normals = vec![[0f32; 3]; sheet.points.len()];
        for triangle in sheet.triangles() {
            let triangle = sheet.triangle(triangle);
            let [a, b, c] = triangle.map(|i| sheet.points[i].at);
            let normal = cross(minus(b, a), minus(c, a));
            for i in triangle {
                normals[i] = [0, 1, 2].map(|axis| normals[i][axis] + normal[axis]);
            }
        }
        for (point, normal) in sheet.points.iter_mut().zip(normals) {
            point.normal = unit(normal);
        }
        sheet
    }
    /// Corners of one triangle. Every square of four points holds two, numbered in pairs.
    pub(super) fn triangle(&self, number: usize) -> [usize; 3] {
        let i = number / 2;
        if number.is_multiple_of(2) {
            [i, i + 1, i + self.columns]
        } else {
            [i + 1, i + self.columns + 1, i + self.columns]
        }
    }
    pub(super) fn triangles(&self) -> impl Iterator<Item = usize> + use<> {
        let columns = self.columns;
        (0..(self.points.len() - columns) * 2).filter(move |n| n / 2 % columns != columns - 1)
    }
}

/// A spot in the top drawing painted as a shadow.
const DARK: [f32; 2] = [-150., 510.];
/// And one painted as black plastic.
const BLACK: [f32; 2] = [150., 510.];

fn shell_and_base() -> Vec<Sheet> {
    const COLUMNS: usize = 64;
    // Rows crowd where the outline bends most.
    let nose = (0..47).map(|i| i as f32);
    let shoulder = (0..12).map(|i| 47. + i as f32 * 2.5);
    let body = (0..74).map(|i| 77. + i as f32 * 4.);
    let tail = (0..=48).map(|i| 370. + 130. * (i as f32 / 48. * std::f32::consts::FRAC_PI_2).sin());
    let rows: Vec<f32> = nose.chain(shoulder).chain(body).chain(tail).collect();
    let across = |column: usize| {
        let t = column as f32 / COLUMNS as f32 * 2. - 1.;
        t * (1.5 - 0.5 * t * t)
    };
    let shown = |y: f32| y.clamp(0.5, LENGTH - 2.);
    let on_wall = |at: [f32; 3], face: [f32; 2]| {
        let wall = [at[1] + 20., if at[0] < 0. { 170. } else { 340. } - at[2]];
        Vertex { wall, ..Vertex::new(at, face) }
    };
    let shell = rows.iter().flat_map(|&y| {
        let section = section(y);
        (0..=COLUMNS).map(move |column| {
            let x = across(column) * section.half;
            on_wall([x, y, section.height(x)], [x, shown(y)])
        })
    });
    let shell = Sheet::new(Part::Shell, COLUMNS + 1, shell.collect());

    // One wall runs all the way around, from the tail over the front and back.
    const DROP: usize = 10;
    const MIDDLE: usize = 12;
    let mirror = |[x, y, height]: [f32; 3], side: f32| [x * side, y, height];
    let mut ends: Vec<[[f32; 3]; 2]> = rows.iter().rev().map(|&y| [wall_top(y), wall_foot(y)]).collect();
    let foot = wall_foot(0.)[0];
    ends.extend((1..MIDDLE).map(|i| {
        let x = 1. - 2. * i as f32 / MIDDLE as f32;
        [[x * GAP, PANEL_FRONT + x * x, crest(x * GAP)], base_front(x * foot)]
    }));
    ends.extend(rows.iter().map(|&y| [mirror(wall_top(y), -1.), mirror(wall_foot(y), -1.)]));
    let wall = (0..=DROP).flat_map(|step| {
        let t = step as f32 / DROP as f32;
        ends.iter().map(move |[top, foot]| {
            // The front is flat. The sides start upright.
            let side = smooth((top[1] - SLOT_END) / 50.);
            let share = [t + (lean(t) - t) * side, t, t];
            let at = [0, 1, 2].map(|i| top[i] + (foot[i] - top[i]) * share[i]);
            // The front carries the cable port. The rest is plain.
            on_wall(at, [at[0], if at[1] < PIVOT { FRONT_DESK - at[2] } else { shown(at[1]) }])
        })
    });
    let mut wall = Sheet::new(Part::Shell, ends.len(), wall.collect());
    // The black base shows below it as a band.
    let rim = |y: f32| 3. + (SEAM - 3.) * smooth((y - 60.) / 25.);
    let band = [0., 1.].iter().flat_map(|&down| {
        ends.iter().map(move |&[_, [x, y, height]]| Vertex {
            wall: [LENGTH, 0.],
            ..Vertex::new([x, y, height + (rim(y) - height) * down], [x, y])
        })
    });
    let band = Sheet::new(Part::Base, ends.len(), band.collect());
    // Past the slot the edge melts into the side, over this many steps down.
    const MELT: f32 = 6.;
    for (row, y) in rows.iter().enumerate() {
        let melt = smooth((y - SLOT_END + 3.) / 70.);
        for (column, edge) in [(rows.len() - 1 - row, COLUMNS), (ends.len() - rows.len() + row, 0)] {
            let roof = shell.points[row * (COLUMNS + 1) + edge].normal;
            for step in 0..=DROP {
                let share = melt * (1. - smooth(step as f32 / MELT));
                let point = &mut wall.points[step * ends.len() + column];
                point.normal = unit([0, 1, 2].map(|axis| point.normal[axis] + (roof[axis] - point.normal[axis]) * share));
            }
        }
    }
    // The corners twist from a flat front into a leaning side. Even shading keeps creases out of them.
    const SPREAD: usize = 5;
    for _ in 0..4 {
        let before: Vec<_> = wall.points.iter().map(|point| point.normal).collect();
        for (i, point) in wall.points.iter_mut().enumerate() {
            let (step, column) = (i / ends.len(), i % ends.len());
            let near = column.saturating_sub(SPREAD)..=(column + SPREAD).min(ends.len() - 1);
            let sum = near
                .map(|c| before[step * ends.len() + c])
                .fold([0.; 3], |sum, n| [0, 1, 2].map(|axis| sum[axis] + n[axis]));
            // The top row keeps the normals it shares with the roof.
            let share = (step as f32 / 2.).min(1.);
            let even = unit(sum);
            point.normal = unit([0, 1, 2].map(|axis| point.normal[axis] + (even[axis] - point.normal[axis]) * share));
        }
    }
    let mut sheets = vec![shell, wall, band];

    // The edge of each button, and the dark slot under it.
    for side in [1., -1.] {
        let mut along: Vec<f32> = rows.iter().copied().filter(|y| *y <= SLOT_END).collect();
        if side > 0. {
            along.reverse();
        }
        let lower = |y: f32| {
            let section = section(y);
            [section.half, y, section.edge() - PLATE.min(section.edge() - wall_top(y)[2])]
        };
        let plate = [0., 1.].iter().flat_map(|&down| {
            along.iter().map(move |&y| {
                let [x, _, low] = lower(y);
                let edge = section(y).edge();
                on_wall([side * x, y, edge + (low - edge) * down], [side * 60., 100.])
            })
        });
        sheets.push(Sheet::new(Part::Shell, along.len(), plate.collect()));
        let slot = (0..3).flat_map(|row| {
            along.iter().map(move |&y| {
                let (low, top) = (lower(y), wall_top(y));
                let deep = 25. * (1. - smooth((y - CORNER) / (SLOT_END - CORNER)));
                let back = [low[0] - deep * 0.4, y + deep, (low[2] + top[2]) / 2.];
                Vertex::new(mirror([low, back, top][row], side), BLACK)
            })
        });
        sheets.push(Sheet::new(Part::Inlay, along.len(), slot.collect()));
    }

    let curved = (0..=24).map(|i| BASE_FRONT + (BASE_FULL - BASE_FRONT) * (i as f32 / 24.).powi(2));
    let base = curved.chain(rows.iter().copied().filter(|y| *y > BASE_FULL)).flat_map(|y| {
        let half = base_half(y);
        // How far a sideways step really is from the edge, which turns away at both ends.
        let near = |y: f32| base_half(y.min(LENGTH));
        let slant = (near(y + 0.5) - near(y - 0.5)).hypot(1.).recip();
        // The base is bevelled, most of all under the tail.
        let bevel = 3. + 12. * smooth((y - 370.) / 90.);
        (0..=COLUMNS).map(move |column| {
            let x = -across(column) * half;
            let edge = (half - x.abs()) * slant;
            Vertex {
                wall: [edge, 0.],
                ..Vertex::new([x, y, rim(y) * (1. - smooth((edge - LIP) / bevel))], [-x, shown(y)])
            }
        })
    });
    sheets.push(Sheet::new(Part::Base, COLUMNS + 1, base.collect()));
    sheets
}

/// The panel with the light, the walls of the channel and the wheel.
fn channel() -> Vec<Sheet> {
    const DEEP: f32 = 45.;
    let inlay = |columns, points| Sheet::new(Part::Inlay, columns, points);
    let line = |from: f32, to: f32, count: usize| (0..=count).map(move |i| from + (to - from) * i as f32 / count as f32);

    // The panel starts on the crest of the front wall and runs back to the wheel.
    let floor = |x: f32, y: f32| {
        let ahead = (1. - (y - PANEL_FRONT) / 40.).max(0.);
        roof(y) - PANEL_DEEP + (crest(x) - roof(PANEL_FRONT) + PANEL_DEEP) * ahead
    };
    let panel = line(PANEL_FRONT, 60., 18).chain([60.]).enumerate().flat_map(|(row, y)| {
        line(-GAP, GAP, 8).map(move |x| {
            let bow = (x / GAP).powi(2) * (1. - (y - PANEL_FRONT) / 50.);
            let drop = if row > 18 { DEEP } else { 0. };
            Vertex::new([x, y + bow, floor(x, y) - drop], [x, y + bow])
        })
    });

    let wall = |side: f32| {
        let along: Vec<f32> = line(0., GAP_END, 32).collect();
        let point = move |y: f32, down: f32| {
            let top = section(y).height(GAP);
            // Only the button itself hangs over the front wall.
            let deepest = PLATE + (DEEP - PLATE) * smooth((y - PANEL_FRONT) / 6.);
            // And behind the wall it stays inside.
            let slope = (crest(0.) - SEAM) / (BASE_FRONT - PANEL_FRONT);
            let inside = crest(0.) + 3. - slope * (y - PANEL_FRONT).max(0.);
            let height = (top - down.min(deepest)).max(inside).min(top);
            // A lit edge of shell, then shadow.
            Vertex::new([side * GAP, y, height], if down < 3. { [side * 60., 100.] } else { DARK })
        };
        let depths = [0., 2.5, 3.5, DEEP];
        if side < 0. {
            inlay(
                along.len(),
                depths.iter().rev().flat_map(|&d| along.iter().map(move |&y| point(y, d))).collect(),
            )
        } else {
            inlay(
                depths.len(),
                along.iter().flat_map(|&y| depths.iter().rev().map(move |&d| point(y, d))).collect(),
            )
        }
    };
    let pit = [[58., -DEEP], [GAP_END, -DEEP], [GAP_END, 0.]].into_iter();
    let pit = pit.flat_map(|[y, down]| [-GAP, GAP].map(|x| Vertex::new([x, y, roof(y) + down], DARK)));

    // The wheel rises 14 units out of the channel.
    const RADIUS: f32 = 39.;
    let axle = [98., roof(98.) + 14. - RADIUS];
    let profile = [
        (-14.5, 5.),
        (-14.5, 1.2),
        (-13.6, 0.),
        (-11.6, 0.),
        (-11.4, 1.6),
        (-8., 0.6),
        (0., 0.),
        (8., 0.6),
        (11.4, 1.6),
        (11.6, 0.),
        (13.6, 0.),
        (14.5, 1.2),
        (14.5, 5.),
    ];
    let wheel = line(-2., 2., 64).flat_map(|angle| {
        profile.map(|(x, inset)| {
            let reach = RADIUS - inset;
            Vertex::new([x, axle[0] + reach * angle.sin(), axle[1] + reach * angle.cos()], [x, 99. + angle * 19.])
        })
    });
    vec![
        inlay(9, panel.collect()),
        wall(-1.),
        wall(1.),
        inlay(2, pit.collect()),
        inlay(profile.len(), wheel.collect()),
    ]
}

/// The two buttons on the left wall, given by length and height and rounded at their corners.
fn side_buttons() -> [Sheet; 2] {
    let button = |corners: [[f32; 2]; 4]| {
        const ROUND: f32 = 8.;
        let mix = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let toward = |a: [f32; 2], b: [f32; 2]| mix(a, b, (ROUND / (b[0] - a[0]).hypot(b[1] - a[1])).min(0.5));
        let mut border = Vec::new();
        for i in 0..4 {
            let [before, corner, after] = [i + 3, i, i + 1].map(|i| corners[i % 4]);
            let (enter, leave) = (toward(corner, before), toward(corner, after));
            border.extend((0..6).map(|k| k as f32 / 6.).map(|t| mix(mix(enter, corner, t), mix(corner, leave, t), t)));
            let end = toward(after, corner);
            border.extend((0..10).map(|k| mix(leave, end, k as f32 / 10.)));
        }
        border.push(border[0]);
        let center = corners.iter().fold([0.; 2], |sum, c| [sum[0] + c[0] / 4., sum[1] + c[1] / 4.]);
        let rings = [(0., 5.), (0.5, 5.), (0.84, 4.8), (0.93, 4.2), (0.98, 2.8), (1., 0.6), (1., -2.)];
        let points = rings.iter().flat_map(|&(size, proud)| {
            border.iter().map(move |&edge| {
                let [y, height] = mix(center, edge, size);
                Vertex::new([-section(y).wall(height) - proud, y, height], BLACK)
            })
        });
        Sheet::new(Part::Inlay, border.len(), points.collect())
    };
    [
        button([[212., 57.], [212., 91.], [143., 91.], [160., 57.]]),
        button([[273., 57.], [296., 91.], [221., 91.], [221., 57.]]),
    ]
}
