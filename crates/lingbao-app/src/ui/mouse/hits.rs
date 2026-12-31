// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[derive(Clone, Copy)]
enum Segment {
    Move(f32, f32),
    Line(f32, f32),
    Curve { to: [f32; 2], control: [f32; 2] },
    Close,
}
use Segment::*;
// The buttons seen from above, shared by highlights and hit testing. They follow the outline and the
// side buttons in mesh.rs.
const SHAPES: [&[Segment]; 4] = [
    &[
        Move(-18.5, 0.),
        Curve {
            control: [-39.6, 5.5],
            to: [-93.0, 24.5],
        },
        Line(-111.0, 32.),
        Line(-107.0, 204.),
        Curve {
            control: [-107.0, 218.],
            to: [-93.0, 218.],
        },
        Line(-1.0, 218.),
        Line(-1.0, 131.),
        Line(-11.5, 131.),
        Curve {
            control: [-18.5, 131.],
            to: [-18.5, 124.],
        },
        Close,
    ],
    &[
        Move(18.5, 0.),
        Curve {
            control: [39.6, 5.5],
            to: [93.0, 24.5],
        },
        Line(111.0, 32.),
        Line(107.0, 204.),
        Curve {
            control: [107.0, 218.],
            to: [93.0, 218.],
        },
        Line(1.0, 218.),
        Line(1.0, 131.),
        Line(11.5, 131.),
        Curve {
            control: [18.5, 131.],
            to: [18.5, 124.],
        },
        Close,
    ],
    &[
        Move(-113.5, 146.),
        Line(-122.5, 149.),
        Curve {
            control: [-125.5, 151.],
            to: [-125.5, 155.],
        },
        Line(-125.5, 203.),
        Curve {
            control: [-125.5, 207.],
            to: [-122.5, 209.],
        },
        Line(-113.5, 212.),
        Close,
    ],
    &[
        Move(-116.0, 221.),
        Line(-126.0, 224.),
        Curve {
            control: [-129.0, 226.],
            to: [-129.0, 230.],
        },
        Line(-129.0, 283.),
        Curve {
            control: [-129.0, 287.],
            to: [-126.0, 289.],
        },
        Line(-116.0, 292.),
        Close,
    ],
];
pub(super) fn shape(index: usize, at: impl Fn(f32, f32) -> gpui::Point<gpui::Pixels>) -> PathBuilder {
    let mut builder = PathBuilder::fill();
    for &segment in SHAPES[index] {
        match segment {
            Move(x, y) => builder.move_to(at(x, y)),
            Line(x, y) => builder.line_to(at(x, y)),
            Curve { to, control } => builder.curve_to(at(to[0], to[1]), at(control[0], control[1])),
            Close => builder.close(),
        }
    }
    builder
}
fn contains(index: usize, x: f32, y: f32) -> bool {
    let mut previous = [0., 0.];
    let mut first = previous;
    let mut crossings = 0;
    let mut edge = |a: [f32; 2], b: [f32; 2]| {
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            crossings += 1;
        }
    };
    for &segment in SHAPES[index] {
        match segment {
            Move(px, py) => {
                previous = [px, py];
                first = previous;
            }
            Line(px, py) => {
                edge(previous, [px, py]);
                previous = [px, py];
            }
            Curve { to, control } => {
                let from = previous;
                for i in 1..=16 {
                    let t = i as f32 / 16.;
                    let u = 1. - t;
                    let next = [
                        u * u * from[0] + 2. * u * t * control[0] + t * t * to[0],
                        u * u * from[1] + 2. * u * t * control[1] + t * t * to[1],
                    ];
                    edge(previous, next);
                    previous = next;
                }
            }
            Close => {
                edge(previous, first);
                previous = first;
            }
        }
    }
    crossings % 2 == 1
}
pub(super) fn button_at(x: f32, y: f32) -> Option<usize> {
    if (-15.5..15.5).contains(&x) && (61. ..137.).contains(&y) {
        return Some(2);
    }
    [(0, 0), (1, 1), (2, 4), (3, 3)]
        .into_iter()
        .find(|(shape, _)| contains(*shape, x, y))
        .map(|(_, button)| button)
}
#[test]
fn points_land_on_their_buttons() {
    for (x, y, b) in [
        (-60., 100., Some(0)),
        (60., 100., Some(1)),
        (0., 90., Some(2)),
        (-121., 180., Some(4)),
        (-121., 250., Some(3)),
        (0., 300., None),
    ] {
        assert_eq!(button_at(x, y), b);
    }
}
