// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Draws the mouse in any pose, on the processor.
use super::{
    art::{Shell, WALLS, shell_of},
    gaps::gap_at,
    mesh::{MODEL, Part, Vertex},
    shape::*,
    vector::*,
};
use lingbao_core::MouseColor;

/// How the mouse is held: `yaw` turns it over sideways, `pitch` tips its nose.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
}
impl Pose {
    fn turned(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let ((sy, cy), (sp, cp)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        let (x, z) = (x * cy + z * sy, z * cy - x * sy);
        [x, y * cp - z * sp, y * sp + z * cp]
    }
    fn facing(self) -> f32 {
        self.yaw.cos() * self.pitch.cos()
    }
    pub fn underside(self) -> bool {
        self.facing() < 0.
    }
    /// Angle away from lying flat on either face.
    pub fn tilt(self) -> f32 {
        self.facing().abs().min(1.).acos()
    }
}

/// Everything one frame depends on.
#[derive(Clone, Copy, PartialEq)]
pub struct Scene {
    pub pose: Pose,
    pub colors: (MouseColor, MouseColor),
    /// How far the second color has spread over the first, 0 to 1.
    pub spread: f32,
    pub led: [u8; 3],
    /// Screen pixels per unit.
    pub scale: f32,
    /// Finished rather than moving, so worth the extra samples.
    pub still: bool,
}

#[derive(Clone, Copy)]
struct Corner {
    at: [f32; 3],
    /// Unturned position.
    spot: [f32; 3],
    face: [f32; 2],
    wall: [f32; 2],
    light: [f32; 2],
}

/// The triangle in front at one sample: its sheet plus one in the top byte, its number below. Zero is empty.
type Seen = u32;
const NUMBER_BITS: u32 = 24;

/// Where a triangle lies on the frame.
struct Plane<'a> {
    corners: [&'a Corner; 3],
    /// Weights of the first two corners: at the origin, per step right, per step down.
    weights: [[f32; 3]; 2],
}
impl<'a> Plane<'a> {
    /// None if it faces away.
    fn new(corners: [&'a Corner; 3]) -> Option<Self> {
        let [a, b, c] = corners.map(|corner| corner.at);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let weight = |p: [f32; 3], q: [f32; 3]| {
            let (right, down) = ((p[1] - q[1]) / area, (q[0] - p[0]) / area);
            [-(p[0] * right + p[1] * down), right, down]
        };
        (area > 1e-4).then(|| Self {
            corners,
            weights: [weight(b, c), weight(c, a)],
        })
    }
    fn at(&self, x: usize, y: usize) -> [f32; 3] {
        let [a, b] = self.weights.map(|w| w[0] + w[1] * x as f32 + w[2] * y as f32);
        [a, b, 1. - a - b]
    }
    fn mix(&self, weights: [f32; 3], value: impl Fn(&Corner) -> f32) -> f32 {
        value(self.corners[0]) * weights[0] + value(self.corners[1]) * weights[1] + value(self.corners[2]) * weights[2]
    }
}

/// A band of rows, so that several threads can share one frame.
struct Band<'a> {
    scene: &'a Scene,
    sheets: &'a [Vec<Corner>],
    /// Samples per unit.
    sharp: f32,
    shells: [&'static Shell; 2],
    width: usize,
    top: usize,
    seen: Vec<Seen>,
    depth: Vec<f32>,
}

impl Band<'_> {
    /// Picks from both shells, the second color growing in a soft ring from the tail.
    fn blend(&self, spot: [f32; 3], pick: impl Fn(&Shell) -> [f32; 4]) -> [f32; 4] {
        const SOFT: f32 = 90.;
        let distance = spot[0].hypot(spot[1] + PIVOT - LENGTH);
        let mix = smooth((self.scene.spread * (LENGTH + 20. + SOFT) - distance) / SOFT);
        let [old, new] = self.shells;
        if mix >= 1. {
            return pick(new);
        }
        if mix <= 0. {
            return pick(old);
        }
        let (a, b) = (pick(old), pick(new));
        [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * mix)
    }

    /// Surface color, with the strength of its highlight last.
    fn skin(&self, part: Part, at: [f32; 2], spot: [f32; 3]) -> [f32; 4] {
        self.blend(spot, |shell| {
            let [b, g, r, _] = (if part == Part::Base { &shell.bottom } else { &shell.top }).read(at);
            [b, g, r, shell.gloss]
        })
    }

    /// The DPI light in front of the wheel, with its halo.
    fn led(&self, color: &mut [f32; 4], at: [f32; 2]) {
        let [r, g, b] = self.scene.led.map(f32::from);
        for (half, radius, strength) in [([11., 6.5], 6.5, 0.16), ([6.5, 2.], 1.5, 1.)] {
            let dx = ((at[0] - ORIGIN[0]).abs() - half[0] + radius).max(0.);
            let dy = ((at[1] - ORIGIN[1] - 35.).abs() - half[1] + radius).max(0.);
            let cover = ((radius - dx.hypot(dy)) * 3. + 0.5).clamp(0., 1.) * strength;
            for (value, light) in color.iter_mut().zip([b, g, r]) {
                *value += (light - *value) * cover;
            }
        }
    }

    /// Notes the triangle at every sample where it is in front.
    fn cover(&mut self, part: Part, plane: &Plane, seen: Seen) {
        let bounds = |value: fn(&Corner) -> f32| {
            let [a, b, c] = plane.corners.map(value);
            [a.min(b).min(c), a.max(b).max(c)]
        };
        let ([left, right], [top, bottom]) = (bounds(|v| v.at[0]), bounds(|v| v.at[1]));
        let low = |v: f32| v.ceil().max(0.) as usize;
        let end = |v: f32, limit: usize| ((v.floor() + 1.).max(0.) as usize).min(limit);
        // The channel between the buttons is open.
        let face = |v: &Corner| [v.face[0] - ORIGIN[0], v.face[1] - ORIGIN[1]];
        let cut = part == Part::Shell && bounds(|v| v.face[1])[0] < ORIGIN[1] + GAP_END && {
            let [left, right] = bounds(|v| v.face[0] - ORIGIN[0]);
            left < GAP && right > -GAP
        };
        for y in low(top).max(self.top)..end(bottom, self.top + self.depth.len() / self.width) {
            for x in low(left)..end(right, self.width) {
                let weights = plane.at(x, y);
                if weights.iter().any(|weight| *weight < -1e-4) {
                    continue;
                }
                let z = plane.mix(weights, |v| v.at[2]);
                let index = (y - self.top) * self.width + x;
                if z <= self.depth[index] || cut && in_gap(plane.mix(weights, |v| face(v)[0]), plane.mix(weights, |v| face(v)[1])) {
                    continue;
                }
                self.depth[index] = z;
                self.seen[index] = seen;
            }
        }
    }

    fn draw(&mut self) {
        for (number, (sheet, corners)) in (1..).zip(MODEL.iter().zip(self.sheets)) {
            for triangle in sheet.triangles() {
                if let Some(plane) = Plane::new(sheet.triangle(triangle).map(|i| &corners[i])) {
                    self.cover(sheet.part, &plane, number << NUMBER_BITS | triangle as Seen);
                }
            }
        }
    }

    /// Lit color of what is seen at a sample.
    fn color(&self, seen: Seen, x: usize, y: usize) -> [f32; 3] {
        let sheet = (seen >> NUMBER_BITS) as usize - 1;
        let (part, corners) = (MODEL[sheet].part, &self.sheets[sheet]);
        let triangle = MODEL[sheet].triangle((seen & ((1 << NUMBER_BITS) - 1)) as usize);
        let Some(plane) = Plane::new(triangle.map(|i| &corners[i])) else {
            return [0.; 3];
        };
        let weights = plane.at(x, y);
        let mix = |value: fn(&Corner) -> f32| plane.mix(weights, value);

        let at = [mix(|v| v.face[0]), mix(|v| v.face[1])];
        let (across, along) = (at[0] - ORIGIN[0], at[1] - ORIGIN[1]);
        let spot = [mix(|v| v.spot[0]), mix(|v| v.spot[1]), mix(|v| v.spot[2])];
        let mut color = self.skin(part, at, spot);
        let gloss = color[3];
        if part != Part::Base {
            self.led(&mut color, at);
        } else {
            // The front wall stands right on the base.
            let base = smooth(mix(|v| v.wall[0]) - LIP * smooth((along - 40.) / 40.) + 0.5);
            if base < 1. {
                let rim = self.skin(Part::Shell, [ORIGIN[0] + 60., 110.], spot);
                color = [0, 1, 2, 3].map(|i| rim[i] + (color[i] - rim[i]) * base);
            }
        }
        if part == Part::Shell {
            let cover = gap_at(spot, self.sharp);
            if cover > 0. {
                let hair = self.blend(spot, |shell| shell.seam);
                color = [0, 1, 2, 3].map(|i| color[i] + (hair[i] - color[i]) * cover);
            }
            // Each wall has its own drawing, so the middle carries none.
            if across.abs() > 8. {
                let ink = WALLS.read([mix(|v| v.wall[0]), mix(|v| v.wall[1])]);
                color = [0, 1, 2, 3].map(|i| color[i] * (1. - ink[3] / 255.) + ink[i]);
            }
        }
        let (shade, gleam) = (mix(|v| v.light[0]), mix(|v| v.light[1]) * gloss);
        [0, 1, 2].map(|i| {
            let value = (color[i] * shade).min(255.);
            value + gleam * (1. - value / 255.)
        })
    }

    /// Sum of the colors in a square of samples, and how many of them show the mouse.
    fn pixel(&self, x: usize, y: usize, samples: usize) -> ([f32; 3], usize) {
        // A moving mouse needs smooth edges more than sharp print, so each sheet is colored once a pixel.
        let mut last = None;
        let (mut sum, mut count) = ([0.; 3], 0);
        for y in y * samples..(y + 1) * samples {
            for x in x * samples..(x + 1) * samples {
                let seen = self.seen[(y - self.top) * self.width + x];
                if seen == 0 {
                    continue;
                }
                let sheet = seen >> NUMBER_BITS;
                let color = match last {
                    Some((same, color)) if same == sheet && !self.scene.still => color,
                    _ => self.color(seen, x, y),
                };
                last = Some((sheet, color));
                sum = [0, 1, 2].map(|i| sum[i] + color[i]);
                count += 1;
            }
        }
        (sum, count)
    }
}

/// Brightness and highlight of a surface that faces `normal`.
fn light(normal: [f32; 3]) -> [f32; 2] {
    let key = unit([-0.5, -0.55, 0.75]);
    let fill = unit([0.8, 0.1, 0.45]);
    let glance = unit([key[0], key[1], key[2] + 1.]);
    let edge = unit([0.75, -0.2, 0.62]);
    let shine = |toward: [f32; 3], power: i32| dot(normal, toward).max(0.).powi(power);
    [
        0.36 + 0.66 * dot(normal, key).max(0.) + 0.24 * dot(normal, fill).max(0.),
        0.75 * shine(glance, 14) + 0.45 * shine(edge, 30),
    ]
}

impl Scene {
    /// Size of the frame in screen pixels.
    pub fn size(&self) -> [usize; 2] {
        AREA.map(|v| ((v * self.scale).round() as usize).max(1))
    }

    /// The frame as straight BGRA.
    pub fn render(&self) -> Vec<u8> {
        let [width, height] = self.size();
        // Several samples a pixel keep every edge smooth; fewer while it moves on a dense screen.
        let samples = match (self.still, self.scale < 1.5) {
            (true, true) => 3,
            (true, false) | (false, true) => 2,
            (false, false) => 1,
        };
        let wide = width * samples;
        let scale = self.scale * samples as f32;
        // The camera backs off a little while the side is in view.
        let zoom = scale * (1. - 0.05 * self.pose.tilt().sin());
        let project = |v: &Vertex| {
            let [x, y, z] = self.pose.turned(v.at);
            Corner {
                at: [x * zoom + ORIGIN[0] * scale - 0.5, y * zoom + (ORIGIN[1] + PIVOT) * scale - 0.5, z],
                spot: v.at,
                face: v.face,
                wall: v.wall,
                light: light(self.pose.turned(v.normal)),
            }
        };
        let sheets: Vec<Vec<_>> = MODEL.iter().map(|sheet| sheet.points.iter().map(project).collect()).collect();
        let shells = [shell_of(self.colors.0), shell_of(self.colors.1)];
        let shadow = 0.36 * (1. - smooth(self.pose.tilt() / 0.35));

        const THREADS: usize = 8;
        let mut out = vec![0; width * height * 4];
        let band = height.div_ceil(THREADS);
        std::thread::scope(|scope| {
            for (i, out) in out.chunks_mut(band * width * 4).enumerate() {
                let sheets = &sheets;
                scope.spawn(move || {
                    let count = out.len() / (width * 4) * samples * wide;
                    let mut band = Band {
                        scene: self,
                        sheets,
                        sharp: scale,
                        shells,
                        width: wide,
                        top: i * band * samples,
                        seen: vec![0; count],
                        depth: vec![f32::MIN; count],
                    };
                    band.draw();
                    let first = band.top / samples;
                    for (n, pixel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let (x, y) = (n % width, first + n / width);
                        let (sum, count) = band.pixel(x, y, samples);
                        let cover = count as f32 / (samples * samples) as f32;
                        // The shadow under a flat mouse, which leaves as it lifts off.
                        let across = ((x as f32 + 0.5) / self.scale - ORIGIN[0]) / 96.;
                        let along = (y as f32 + 0.5) / self.scale - ORIGIN[1] - 484.;
                        let under = if cover < 1. {
                            shadow * (1. - smooth((across.hypot(along / 34.) - 0.45) / 0.55))
                        } else {
                            0.
                        };
                        let alpha = cover + under * (1. - cover);
                        if alpha > 0. {
                            for (value, sum) in pixel.iter_mut().zip(sum) {
                                *value = (sum / (samples * samples) as f32 / alpha).round() as u8;
                            }
                            pixel[3] = (alpha * 255.).round() as u8;
                        }
                    }
                });
            }
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn scene(yaw: f32, pitch: f32) -> Scene {
        Scene {
            pose: Pose { yaw, pitch },
            colors: (MouseColor::Black, MouseColor::White),
            spread: 1.,
            led: [255, 40, 50],
            scale: 1.1,
            still: false,
        }
    }
    /// Mean change of what is seen, so color under empty pixels does not count.
    fn difference(a: &[u8], b: &[u8]) -> f64 {
        let seen = |p: &[u8; 4], i: usize| f64::from(p[i]) * f64::from(p[3]) / 255.;
        let pairs = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
        pairs.map(|(a, b)| (0..3).map(|i| (seen(a, i) - seen(b, i)).abs()).sum::<f64>()).sum::<f64>() / a.len() as f64
    }

    #[test]
    fn small_turns_make_small_changes() {
        for face in [0., PI / 2., PI, 2. * PI] {
            let moved = difference(&scene(face, 0.).render(), &scene(face + 0.002, 0.).render());
            assert!(moved < 1., "{face}: {moved}");
        }
    }

    #[test]
    fn every_pose_stays_whole_and_inside_the_frame() {
        for step in 0..24 {
            for pitch in [-1.4, -0.7, 0., 0.7, 1.4] {
                let scene = scene(step as f32 * PI / 12. + 0.05, pitch);
                let ([width, height], frame) = (scene.size(), scene.render());
                assert_eq!(frame.len(), width * height * 4);
                assert!(frame.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count() > 18_000, "{step} {pitch}");
                let clear = |x: usize, y: usize| frame[(y * width + x) * 4 + 3] == 0;
                assert!((0..height).all(|y| clear(0, y) && clear(width - 1, y)), "{step} {pitch}");
                assert!((0..width).all(|x| clear(x, 0) && clear(x, height - 1)), "{step} {pitch}");
            }
        }
    }

    #[test]
    fn a_new_color_starts_and_ends_exact() {
        let plain = |color| {
            Scene {
                colors: (color, color),
                ..scene(0.4, 0.2)
            }
            .render()
        };
        assert_eq!(Scene { spread: 0., ..scene(0.4, 0.2) }.render(), plain(MouseColor::Black));
        assert_eq!(scene(0.4, 0.2).render(), plain(MouseColor::White));
    }

    /// `LINGBAO_SHEET=<folder> cargo test --release -p lingbao-app contact_sheet -- --ignored` writes raw BGRA poses.
    #[test]
    #[ignore = "writes files for a person to check"]
    fn contact_sheet() {
        let out = std::path::PathBuf::from(std::env::var("LINGBAO_SHEET").expect("LINGBAO_SHEET names a folder"));
        let poses = [
            (0., 0.),
            (0.5, 0.),
            (PI / 2., 0.),
            (-PI / 2., 0.),
            (2.2, 0.),
            (PI, 0.),
            (0.6, 0.6),
            (0.5, 0.42),
            (0., 1.4),
            (0., -1.35),
            (3.7, 0.4),
            (0.4, -0.7),
            (0., 0.),
            (-0.6, 0.4),
            (0., 0.),
        ];
        for (i, (yaw, pitch)) in poses.into_iter().enumerate() {
            let color = if i > 12 {
                MouseColor::Red
            } else if i % 2 == 0 && i < 12 {
                MouseColor::Black
            } else {
                MouseColor::White
            };
            let shown = Scene {
                colors: (color, color),
                ..scene(yaw, pitch)
            };
            let start = std::time::Instant::now();
            shown.render();
            println!("{i}: {:?}", start.elapsed());
            let large = Scene {
                scale: 2.,
                still: true,
                ..shown
            };
            std::fs::write(out.join(format!("{i:02}.raw")), large.render()).unwrap();
        }
        for (name, color, yaw, pitch) in [
            ("white", MouseColor::White, 0., 0.2),
            ("black", MouseColor::Black, 0., 0.2),
            ("turned", MouseColor::White, 0.42, 0.3),
        ] {
            let shown = Scene {
                colors: (color, color),
                scale: 4.,
                still: true,
                ..scene(yaw, pitch)
            };
            std::fs::write(out.join(format!("logo-{name}.bgra")), shown.render()).unwrap();
        }
    }
}
