// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! The form of the mouse: outline, roof, walls and base.
//! Built to the maker's 124.69 x 62.71 x 39.1 mm. Four drawing units make one millimetre.
use super::vector::smooth;

/// The drawing area in units, and where its origin sits: the tip of the nose, on the centre line.
pub(super) const AREA: [f32; 2] = [320., 540.];
pub(super) const ORIGIN: [f32; 2] = [160., 10.];
pub(super) const LENGTH: f32 = 500.;
/// Middle of the mouse, which stays in place while it turns.
pub(super) const PIVOT: f32 = LENGTH / 2.;
/// The top drawing goes on below the mouse with the front wall, whose desk level lies at this length.
pub(super) const FRONT: f32 = 100.;
pub(super) const FRONT_DESK: f32 = 625.;

/// A cubic curve down the mouse, as points across and along.
type Curve = [[f32; 2]; 4];

/// Right half of the outline seen from above, from the nose to the tail. The front sweeps back from
/// the button tips and rounds into sides that are almost straight.
const OUTLINE: [Curve; 5] = [
    [[GAP, 0.], [30., 2.], [60., 14.5], [93., 24.5]],
    [[93., 24.5], [107., 28.8], [120., 34.], [120., 62.]],
    [[120., 62.], [120., 92.], [119., 118.], [119., 146.]],
    [[119., 146.], [119., 200.], [126., 246.], [126., 340.]],
    [[126., 340.], [126., 438.], [72., 500.], [0., 500.]],
];
/// The base behind its front edge. It has a real waist, and the side walls lean in to meet it.
const BASE: [Curve; 3] = [
    [[BASE_HALF, BASE_FULL], [106., 116.], [103., 132.], [103., 158.]],
    [[103., 158.], [103., 215.], [124., 255.], [124., 340.]],
    [[124., 340.], [124., 437.], [71., 500.], [0., 500.]],
];
/// Half the width of the channel between the buttons, and where it ends behind the wheel.
pub(super) const GAP: f32 = 18.5;
pub(super) const GAP_END: f32 = 131.;
/// The panel in the channel starts this far behind the button tips.
pub(super) const PANEL_FRONT: f32 = 8.;
/// How far it lies below the roof.
pub(super) const PANEL_DEEP: f32 = 8.;

/// Whether a spot seen from above lies in the open channel.
pub(super) fn in_gap(x: f32, y: f32) -> bool {
    const ROUND: f32 = 7.;
    let corner = [(x.abs() - GAP + ROUND).max(0.), (y - GAP_END + ROUND).max(0.)];
    x.abs() < GAP && y < GAP_END && corner[0].hypot(corner[1]) < ROUND
}

pub(super) fn half_width(y: f32) -> f32 {
    across_at(&OUTLINE, y)
}
/// How far from the centre line a chain of curves is at one point of the length.
fn across_at(chain: &[Curve], y: f32) -> f32 {
    let curve = chain.iter().find(|c| y <= c[3][1]).unwrap_or(&chain[chain.len() - 1]);
    let at = |axis: usize, t: f32| {
        let u = 1. - t;
        u * u * u * curve[0][axis] + 3. * u * u * t * curve[1][axis] + 3. * u * t * t * curve[2][axis] + t * t * t * curve[3][axis]
    };
    // Every curve runs down the page, so halving finds the point.
    let (mut low, mut high) = (0., 1.);
    for _ in 0..24 {
        let middle = (low + high) / 2.;
        if at(1, middle) < y { low = middle } else { high = middle }
    }
    at(0, (low + high) / 2.)
}

/// Height of the roof above the desk along the mouse, measured from side photos and scaled to 39.1 mm.
const ROOF: [(f32, f32); 11] = [
    (0., 71.),
    (50., 93.),
    (110., 115.),
    (165., 135.),
    (210., 149.),
    (260., 156.8),
    (315., 152.),
    (370., 135.),
    (420., 105.),
    (465., 62.),
    (500., 15.),
];
/// The desk sits this far below the pivot, and the shell meets the black base this high above the desk.
pub(super) const DESK: f32 = -72.;
pub(super) const SEAM: f32 = 14.;
/// Edge of shell seen around the base from below.
pub(super) const LIP: f32 = 3.5;

/// Roof height along the length, through a smooth curve.
pub(super) fn roof(y: f32) -> f32 {
    let i = ROOF[1..ROOF.len() - 1].iter().take_while(|(at, _)| *at < y).count();
    let slope = |k: usize| {
        let (a, b) = (ROOF[k.saturating_sub(1)], ROOF[(k + 1).min(ROOF.len() - 1)]);
        (b.1 - a.1) / (b.0 - a.0)
    };
    let ((x0, y0), (x1, y1)) = (ROOF[i], ROOF[i + 1]);
    let (width, t) = (x1 - x0, (y - x0) / (x1 - x0));
    let (t2, t3) = (t * t, t * t * t);
    y0 * (2. * t3 - 3. * t2 + 1.) + y1 * (3. * t2 - 2. * t3) + width * (slope(i) * (t3 - 2. * t2 + t) + slope(i + 1) * (t3 - t2))
}

/// Height of the edge where the roof ends and the side wall starts to lean in. It fades out under the palm.
fn ridge(y: f32) -> f32 {
    (58. - 38. * smooth((y - 200.) / 200.)).min(roof(y)).max(SEAM)
}

/// The cross-section at one point of the length: one smooth roof over walls that lean in to the base.
pub(super) struct Section {
    pub(super) half: f32,
    /// Half the width of the base.
    foot: f32,
    ridge: f32,
    /// Where the roof would meet the base, further out than the outline that cuts it at the nose.
    reach: f32,
    top: f32,
    power: f32,
    /// How far the buttons dip toward the front corners.
    dip: f32,
}
pub(super) fn section(y: f32) -> Section {
    let half = half_width(y);
    // Flat buttons over straight walls in front, a dome under the palm.
    let power = 4.6 - 2.2 * smooth((y - 60.) / 270.);
    // The cut edge of the roof sinks evenly from the front corner until it lies on the ridge.
    let cut = y.max(SLOT_END);
    let edge = 0.8 * (1. - smooth((cut - 10.) / 140.));
    Section {
        half,
        foot: base_half(y),
        ridge: ridge(y),
        reach: half_width(cut) / (1. - edge.powf(power)).powf(1. / power),
        top: roof(y).max(ridge(y)),
        power,
        dip: 13. * (1. - smooth((y - 10.) / 140.)),
    }
}
impl Section {
    pub(super) fn height(&self, x: f32) -> f32 {
        let out = (x.abs() / self.reach.max(0.01)).min(1.);
        let top = self.top - self.dip * smooth((x.abs() - 14.) / 75.);
        self.ridge + (top - self.ridge) * (1. - out.powf(self.power)).powf(1. / self.power)
    }
    pub(super) fn edge(&self) -> f32 {
        self.height(self.half)
    }
    /// Distance of the wall from the centre line at a height.
    pub(super) fn wall(&self, height: f32) -> f32 {
        if height < self.ridge {
            let down = (self.ridge - height) / (self.ridge - SEAM).max(0.01);
            return self.half - (self.half - self.foot) * lean(down);
        }
        let up = ((height - self.ridge) / (self.top - self.ridge)).clamp(0., 1.);
        self.reach * (1. - up.powf(self.power)).powf(1. / self.power)
    }
}

/// How far in a side wall is on its way down. It leaves the roof upright, so no crease shows.
pub(super) fn lean(down: f32) -> f32 {
    down.min(1.).powf(1.5)
}

/// The base starts further back than the buttons, so the front wall leans under them.
pub(super) const BASE_FRONT: f32 = 40.;
pub(super) const BASE_FULL: f32 = 96.;
const BASE_POWER: f32 = 2.6;
const BASE_HALF: f32 = 106.;
pub(super) fn base_half(y: f32) -> f32 {
    if y > BASE_FULL {
        return across_at(&BASE, y);
    }
    let ahead = ((BASE_FULL - y) / (BASE_FULL - BASE_FRONT)).clamp(0., 1.);
    BASE_HALF * (1. - ahead * ahead).powf(1. / BASE_POWER)
}

/// Thickness of a button seen from the front.
pub(super) const PLATE: f32 = 4.;
/// The outline reaches the front corner here, and the slot under the button closes here.
pub(super) const CORNER: f32 = 24.5;
pub(super) const SLOT_END: f32 = 33.;

/// Top of the front wall: a crest in the middle, low under the buttons.
pub(super) fn crest(x: f32) -> f32 {
    54. + 8. * (-(x.abs() / 30.).powf(1.6)).exp() + 2. * smooth((x.abs() - 75.) / 30.)
}
/// Top of the wall below the outline at `y`, as across, along and height. It meets the roof where the slot ends.
pub(super) fn wall_top(y: f32) -> [f32; 3] {
    let section = section(y);
    let open = 1. - smooth((y - CORNER - 3.) / (SLOT_END - CORNER - 3.));
    let back = 2. + 6. * (1. - smooth((section.half - GAP) / 50.));
    [section.half, y + back * open, section.edge() + (crest(section.half) - section.edge()) * open]
}
/// Foot of the same wall, on the front of the base.
pub(super) fn wall_foot(y: f32) -> [f32; 3] {
    const NARROWER: f32 = 0.88;
    let front = |y: f32| base_front(half_width(y) * NARROWER);
    if y < CORNER {
        return front(y);
    }
    let y = y + (front(CORNER)[1] - CORNER) * (1. - (y - CORNER) / (BASE_FULL - CORNER)).max(0.);
    [base_half(y), y, SEAM]
}
pub(super) fn base_front(x: f32) -> [f32; 3] {
    let out = (x.abs() / BASE_HALF).min(1.).powf(BASE_POWER);
    [x, BASE_FULL - (BASE_FULL - BASE_FRONT) * (1. - out).sqrt(), SEAM]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_makers_size() {
        let widest = (0..=500).map(|y| half_width(y as f32) * 2.).fold(0., f32::max);
        let tallest = (0..=500).map(|y| roof(y as f32)).fold(0., f32::max);
        assert!((widest / LENGTH - 62.71 / 124.69).abs() < 0.005, "{widest}");
        assert!((tallest / LENGTH - 39.1 / 124.69).abs() < 0.005, "{tallest}");
    }

    #[test]
    fn the_outline_never_doubles_back() {
        for curve in OUTLINE {
            assert!(curve.windows(2).all(|p| p[0][1] <= p[1][1]));
        }
        assert!(half_width(0.) - GAP < 0.1 && half_width(LENGTH) < 1.);
    }
}
