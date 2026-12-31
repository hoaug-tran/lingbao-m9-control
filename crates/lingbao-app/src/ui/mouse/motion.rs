// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Moves the drawn mouse: turning to a face, dragging it around and changing its color.
use super::{
    render::{Pose, Scene},
    vector::smooth,
};
use lingbao_core::MouseColor;
use std::{
    f32::consts::PI,
    sync::Arc,
    time::{Duration, Instant},
};

const TURN: Duration = Duration::from_millis(1700);
const SPREAD: Duration = Duration::from_millis(1100);
/// Radians per pixel dragged.
const DRAG_RATE: f32 = 0.009;
const PITCH_LIMIT: f32 = 1.4;
/// Seconds a released mouse keeps its speed.
const GLIDE: f32 = 0.3;
/// Letting go this close to a face lays the mouse flat on it.
const SNAP: f32 = 0.45;
/// Labels are gone by this angle.
const LABELS_GONE: f32 = 0.32;
/// Pointer travel that turns a press into a drag.
const DRAG_START: f32 = 4.;

#[derive(Clone, Copy)]
enum Pace {
    /// A slow start that gathers speed, then a long settle.
    Camera,
    /// Carries on at the speed it was let go.
    Glide,
}
impl Pace {
    fn at(self, t: f32) -> f32 {
        let t = t.clamp(0., 1.);
        match self {
            Self::Camera => {
                let t = t.powf(1.15);
                t * t * t * (t * (t * 6. - 15.) + 10.)
            }
            Self::Glide => 1. - (1. - t).powi(3),
        }
    }
}

struct Move {
    from: Pose,
    to: Pose,
    start: Instant,
    length: Duration,
    pace: Pace,
}

struct Grab {
    start: [f32; 2],
    last: [f32; 2],
    at: Instant,
    speed: [f32; 2],
    moved: bool,
}

/// What the stage shows right now.
pub struct Motion {
    pose: Pose,
    moving: Option<Move>,
    grab: Option<Grab>,
    wanted: bool,
    colors: (MouseColor, MouseColor),
    spread: Option<Instant>,
    drawn: Option<Scene>,
    pub image: Arc<gpui::RenderImage>,
    /// The last button chosen on the top face, to return to it.
    pub top_button: usize,
}

fn image([width, height]: [usize; 2], pixels: Vec<u8>) -> Arc<gpui::RenderImage> {
    let buffer = image::RgbaImage::from_raw(width as u32, height as u32, pixels).expect("A frame fills its size");
    Arc::new(gpui::RenderImage::new([image::Frame::new(buffer)]))
}

/// The nearest flat pose showing the wanted face.
fn flat(yaw: f32, underside: bool) -> Pose {
    let offset = if underside { PI } else { 0. };
    // Halfway between two equal turns, prefer the one back toward zero.
    let turns = ((yaw - offset) / (2. * PI) - 1e-3 * yaw.signum()).round();
    Pose {
        yaw: turns * 2. * PI + offset,
        pitch: 0.,
    }
}

impl Motion {
    pub fn new(color: MouseColor) -> Self {
        Self {
            pose: Pose::default(),
            moving: None,
            grab: None,
            wanted: false,
            colors: (color, color),
            spread: None,
            drawn: None,
            image: image([1, 1], vec![0; 4]),
            top_button: 0,
        }
    }

    /// Visibility of the labels and markers, which only fit a mouse lying flat.
    pub fn labels(&self) -> f32 {
        1. - smooth(self.pose.tilt() / LABELS_GONE)
    }
    pub fn underside(&self) -> bool {
        self.pose.underside()
    }
    /// Lying flat and still, so a click can mean a button.
    pub fn resting(&self) -> bool {
        self.moving.is_none() && self.pose.tilt() < 0.01
    }
    /// Left at an angle by the user.
    pub fn tilted(&self) -> bool {
        self.moving.is_none() && self.grab.is_none() && self.pose.tilt() > LABELS_GONE
    }
    pub fn grabbed(&self) -> bool {
        self.grab.is_some()
    }

    /// Turns to show a face, from any pose.
    pub fn show(&mut self, underside: bool) {
        self.wanted = underside;
        self.grab = None;
        let to = flat(self.pose.yaw, underside);
        let distance = (to.yaw - self.pose.yaw).hypot(to.pitch - self.pose.pitch);
        if self.moving.as_ref().map_or(self.pose, |m| m.to) != to {
            self.go(to, TURN.mul_f32((0.4 + 0.6 * distance / PI).min(1.2)), Pace::Camera);
        }
    }

    fn go(&mut self, to: Pose, length: Duration, pace: Pace) {
        self.moving = Some(Move {
            from: self.pose,
            to,
            start: Instant::now(),
            length,
            pace,
        });
    }

    pub fn press(&mut self, at: [f32; 2]) {
        self.grab = Some(Grab {
            start: at,
            last: at,
            at: Instant::now(),
            speed: [0.; 2],
            moved: false,
        });
    }

    pub fn drag(&mut self, at: [f32; 2]) {
        let Some(grab) = &mut self.grab else { return };
        if !grab.moved {
            if (at[0] - grab.start[0]).hypot(at[1] - grab.start[1]) < DRAG_START {
                return;
            }
            grab.moved = true;
            grab.last = at;
            grab.at = Instant::now();
            self.moving = None;
            return;
        }
        let step = [(at[0] - grab.last[0]) * DRAG_RATE, (grab.last[1] - at[1]) * DRAG_RATE];
        let seconds = grab.at.elapsed().as_secs_f32().max(0.001);
        for (speed, step) in grab.speed.iter_mut().zip(step) {
            *speed = *speed * 0.6 + step / seconds * 0.4;
        }
        (grab.last, grab.at) = (at, Instant::now());
        self.pose.yaw += step[0];
        self.pose.pitch = (self.pose.pitch + step[1]).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Ends a press. Returns true when it was a click rather than a drag.
    pub fn release(&mut self) -> bool {
        let Some(grab) = self.grab.take() else { return false };
        if !grab.moved {
            return true;
        }
        // A pause before letting go means no throw.
        let speed = if grab.at.elapsed() < Duration::from_millis(80) {
            grab.speed.map(|v| v.clamp(-12., 12.))
        } else {
            [0.; 2]
        };
        let landing = Pose {
            yaw: self.pose.yaw + speed[0] * GLIDE,
            pitch: (self.pose.pitch + speed[1] * GLIDE).clamp(-PITCH_LIMIT, PITCH_LIMIT),
        };
        let to = if landing.tilt() < SNAP {
            flat(landing.yaw, landing.underside())
        } else {
            landing
        };
        self.go(to, Duration::from_secs_f32(GLIDE * 3.), Pace::Glide);
        false
    }

    /// Brings the picture up to date. Returns the replaced frame, and whether more frames are due.
    pub fn advance(&mut self, underside: bool, color: MouseColor, led: [u8; 3], scale: f32, animate: bool) -> (Option<Arc<gpui::RenderImage>>, bool) {
        if underside != self.wanted {
            self.show(underside);
        }
        if let Some(step) = &self.moving {
            let t = if animate {
                step.start.elapsed().as_secs_f32() / step.length.as_secs_f32()
            } else {
                1.
            };
            let amount = step.pace.at(t);
            self.pose = Pose {
                yaw: step.from.yaw + (step.to.yaw - step.from.yaw) * amount,
                pitch: step.from.pitch + (step.to.pitch - step.from.pitch) * amount,
            };
            if t >= 1. {
                self.pose = step.to;
                self.moving = None;
            }
        }
        if color != self.colors.1 {
            self.colors = (self.colors.1, color);
            self.spread = Some(Instant::now());
        }
        if !animate || self.spread.is_some_and(|at| at.elapsed() >= SPREAD) {
            self.spread = None;
        }
        let spread = self.spread.map_or(1., |at| smooth(at.elapsed().as_secs_f32() / SPREAD.as_secs_f32()));
        let scene = Scene {
            pose: self.pose,
            colors: self.colors,
            spread,
            led,
            scale,
            still: self.moving.is_none() && self.grab.is_none() && self.spread.is_none(),
        };
        let old = (self.drawn != Some(scene)).then(|| {
            self.drawn = Some(scene);
            std::mem::replace(&mut self.image, image(scene.size(), scene.render()))
        });
        (old, self.moving.is_some() || self.spread.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(motion: &mut Motion, underside: bool) {
        motion.advance(underside, MouseColor::Black, [0; 3], 0.2, false);
    }

    #[test]
    fn asking_for_the_bottom_shows_it_and_back() {
        let mut motion = Motion::new(MouseColor::Black);
        step(&mut motion, true);
        assert!(motion.underside() && motion.resting() && motion.labels() == 1.);
        step(&mut motion, false);
        assert!(!motion.underside() && motion.pose == Pose::default());
    }

    #[test]
    fn a_short_press_is_a_click_and_a_long_one_turns() {
        let mut motion = Motion::new(MouseColor::Black);
        motion.press([10., 10.]);
        motion.drag([12., 11.]);
        assert!(motion.release() && motion.resting());

        motion.press([0., 0.]);
        for x in [5., 60., 120.] {
            motion.drag([x, 0.]);
        }
        assert!(motion.labels() == 0. && motion.pose.yaw > 1.);
        std::thread::sleep(Duration::from_millis(100));
        assert!(!motion.release());
        step(&mut motion, false);
        assert!(motion.tilted());
        motion.show(false);
        step(&mut motion, false);
        assert_eq!(motion.pose, Pose::default());
    }

    #[test]
    fn letting_go_near_a_face_lays_it_flat() {
        let mut motion = Motion::new(MouseColor::Black);
        motion.pose = Pose {
            yaw: 3. * PI + 0.2,
            pitch: 0.2,
        };
        motion.press([0., 0.]);
        motion.drag([5., 0.]);
        std::thread::sleep(Duration::from_millis(100));
        motion.release();
        step(&mut motion, false);
        assert!(motion.underside() && motion.resting());
        assert!((motion.pose.yaw - 3. * PI).abs() < 1e-4);
    }
}
