// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! The drawings wrapped around the mouse, in every shell color.
use super::shape::{AREA, FRONT};
use lingbao_core::MouseColor;
use std::sync::{Arc, LazyLock};

/// Art pixels per unit.
const DETAIL: f32 = 3.;

/// Art as premultiplied BGRA, read by unit coordinates.
pub(super) struct Art {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Art {
    fn new(svg: &str, width: usize, height: usize) -> Self {
        // The renderer doubles the scale it is given, and the art is written at two pixels a unit.
        let image = gpui::SvgRenderer::new(Arc::new(()))
            .render_single_frame(svg.as_bytes(), DETAIL / 4.)
            .expect("Embedded mouse art must render");
        let bytes = image.as_bytes(0).expect("Embedded mouse art has one frame");
        let (width, height) = (width * DETAIL as usize, height * DETAIL as usize);
        assert_eq!(bytes.len(), width * height * 4, "Embedded mouse art must keep its size");
        let pixels = bytes.as_chunks::<4>().0.iter().map(|&[b, g, r, a]| {
            let scale = |v: u8| (u16::from(v) * u16::from(a) / 255) as u8;
            [scale(b), scale(g), scale(r), a]
        });
        Self {
            width,
            height,
            pixels: pixels.collect(),
        }
    }

    /// Carries color past the outline, so the mesh never reads an empty pixel at its rim.
    fn filled(mut self) -> Self {
        for row in self.pixels.chunks_exact_mut(self.width) {
            let solid = |p: &[u8; 4]| p[3] == u8::MAX;
            if let (Some(left), Some(right)) = (row.iter().position(solid), row.iter().rposition(solid)) {
                let (first, last) = (row[left], row[right]);
                row[..left].fill(first);
                row[right..].fill(last);
            }
        }
        self
    }

    pub(super) fn read(&self, [x, y]: [f32; 2]) -> [f32; 4] {
        let x = (x * DETAIL - 0.5).clamp(0., self.width as f32 - 1.001);
        let y = (y * DETAIL - 0.5).clamp(0., self.height as f32 - 1.001);
        let (column, row) = (x as usize, y as usize);
        let (fx, fy) = (x - column as f32, y - row as f32);
        let at = row * self.width + column;
        let near = [at, at + 1, at + self.width, at + self.width + 1].map(|i| self.pixels[i]);
        let weight = [(1. - fx) * (1. - fy), fx * (1. - fy), (1. - fx) * fy, fx * fy];
        [0, 1, 2, 3].map(|c| (0..4).map(|i| f32::from(near[i][c]) * weight[i]).sum())
    }
}

pub(super) struct Shell {
    pub(super) top: Art,
    pub(super) bottom: Art,
    /// Color of the thin gaps between the parts, as BGRA.
    pub(super) seam: [f32; 4],
    /// Strength of the highlight the coating throws back.
    pub(super) gloss: f32,
}

/// Shell, wheel gap and wheel rims, then the thin gaps.
/// The base is black on every version.
static SHELLS: [LazyLock<Shell>; 3] = [
    LazyLock::new(|| shell(["#2e3034", "#070808", "#a9aeb4"], 0x0b0c0d, 62.)),
    LazyLock::new(|| shell(["#f1f0ed", "#6d6b67", "#fdfcfa"], 0x8a8884, 40.)),
    LazyLock::new(|| shell(["#a81c2a", "#22050a", "#d9a7ac"], 0x3d0a11, 70.)),
];

fn shell(colors: [&str; 3], seam: u32, gloss: f32) -> Shell {
    let paint = |svg: &str, height: f32| {
        let names = ["@shell", "@gap", "@rim"];
        let svg = names.iter().zip(colors).fold(svg.to_owned(), |svg, (name, color)| svg.replace(name, color));
        Art::new(&svg, AREA[0] as usize, height as usize).filled()
    };
    let [b, g, r, _] = seam.to_le_bytes();
    Shell {
        top: paint(include_str!("../../../assets/mouse-top.svg"), AREA[1] + FRONT),
        bottom: paint(include_str!("../../../assets/mouse-bottom.svg"), AREA[1]),
        seam: [b, g, r, 255].map(f32::from),
        gloss,
    }
}

pub(super) fn shell_of(color: MouseColor) -> &'static Shell {
    match color {
        MouseColor::Black => &SHELLS[0],
        MouseColor::White => &SHELLS[1],
        MouseColor::Red => &SHELLS[2],
    }
}

/// What the walls carry, by length and height: the left one above, the right one below.
pub(super) static WALLS: LazyLock<Art> = LazyLock::new(|| Art::new(include_str!("../../../assets/mouse-side.svg"), 540, 340));
