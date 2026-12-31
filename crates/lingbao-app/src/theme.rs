// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use gpui::*;
use gpui_component::{Theme, ThemeMode};
use lingbao_core::ThemeChoice;

pub const WIDTH: f32 = 1040.;
pub const HEIGHT: f32 = 680.;
pub const MIN_WIDTH: f32 = 900.;
pub const MIN_HEIGHT: f32 = 600.;
pub const HEADER: f32 = 48.;
pub const STAGE: f32 = 440.;
pub const CONTENT: f32 = 640.;
pub const PANEL_X: f32 = 32.;
pub const PANEL_Y: f32 = 28.;
pub const PANEL_GAP: f32 = 22.;
pub const CONTROL_HEIGHT: f32 = 32.;
pub const CONTROL_RADIUS: f32 = 6.;
pub const CONTROL_PAD: f32 = 14.;
pub const LIST_PAD: f32 = 12.;
pub const SEGMENT_GAP: f32 = 2.;
pub const ROW_HEIGHT: f32 = 52.;
pub const TITLE_LINE: f32 = 28.;
pub const WINDOW_TARGET: f32 = 46.;
pub const WINDOW_GLYPH: f32 = 10.;
pub const GEAR_GLYPH: f32 = 14.;
pub const DPI_INPUT_MIN: u16 = 100;
pub const DPI_STEP: u16 = 50;
pub const FIELD_WIDTH: f32 = 96.;
pub const DPI_PRESETS: [[u8; 3]; 6] = [[255, 0, 0], [0, 0, 255], [255, 0, 255], [0, 255, 0], [255, 255, 0], [0, 255, 255]];
pub const MOTION_MS: u64 = 160;
pub const UNIT: f32 = 8.;
pub const SMALL: f32 = 12.;
pub const BODY: f32 = 14.;
pub const TITLE: f32 = 22.;
pub const FONT: &str = "Segoe UI Variable Text";
pub const ICON_FONT: &str = "Segoe Fluent Icons";
pub const NUMERAL: &str = "Bahnschrift";

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub ground: Hsla,
    pub surface: Hsla,
    pub stage: Hsla,
    pub edge: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub fill: Hsla,
    pub fill_hover: Hsla,
    pub field: Hsla,
    pub track: Hsla,
    pub stage_track: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub danger: Hsla,
    pub good: Hsla,
    pub low: Hsla,
}
impl Global for Palette {}
impl Palette {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }
    pub fn new(choice: ThemeChoice, window: &Window) -> Self {
        let dark = match choice {
            ThemeChoice::Dark => true,
            ThemeChoice::Light => false,
            ThemeChoice::System => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
        };
        let pick = |light, dark_value| rgb(if dark { dark_value } else { light }).into();
        Self {
            dark,
            ground: pick(0xe9ebec, 0x1d2022),
            surface: pick(0xe9ebec, 0x1d2022),
            stage: pick(0xcfd5d8, 0x2f3539),
            edge: pick(0x7d878c, 0x8a959b),
            ink: pick(0x17191b, 0xeef0ef),
            muted: pick(0x50585d, 0xa2aaae),
            line: pick(0xcbd1d4, 0x33393c),
            fill: pick(0xd9dee0, 0x31373a),
            fill_hover: pick(0xc9d0d3, 0x3e464a),
            field: pick(0xf7f8f8, 0x141617),
            track: pick(0xdce0e2, 0x292e31),
            stage_track: pick(0xbfc7cb, 0x242a2d),
            accent: pick(0xb8232f, 0xd93a45),
            accent_hover: pick(0x9c1b26, 0xec5560),
            danger: pick(0xb8232f, 0xe2404b),
            good: pick(0x1c7a4c, 0x5fcf95),
            low: pick(0x9a5b00, 0xeba63f),
        }
    }
    pub fn install(self, window: &mut Window, cx: &mut App) {
        Theme::change(if self.dark { ThemeMode::Dark } else { ThemeMode::Light }, Some(window), cx);
        Theme::update(cx, |theme| {
            theme.font_family = FONT.into();
            theme.colors.primary = self.accent;
            theme.colors.primary_foreground = rgb(0xFFFFFF).into();
            theme.colors.primary_hover = self.accent_hover;
            theme.colors.primary_active = self.accent;
            theme.colors.foreground = self.ink;
            theme.colors.background = self.surface;
            theme.colors.secondary = self.track;
            theme.colors.secondary_foreground = self.ink;
            theme.colors.border = self.line;
            theme.radius = px(CONTROL_RADIUS);
            theme.colors.ring = self.ink;
            theme.colors.caret = self.ink;
            theme.colors.muted_foreground = self.muted;
            // One border per control: focus recolors it instead of drawing a second ring.
            theme.focus_ring = false;
            theme.colors.button = self.fill;
            theme.colors.button_foreground = self.ink;
            theme.colors.button_hover = self.fill_hover;
            theme.colors.button_active = self.fill_hover;
            theme.colors.button_primary = self.accent;
            theme.colors.button_primary_foreground = gpui::white();
            theme.colors.button_primary_hover = self.accent_hover;
            theme.colors.button_primary_active = self.accent;
            theme.colors.accent = self.fill;
            theme.colors.accent_foreground = self.ink;
            theme.colors.input = self.edge;
        });
        cx.set_global(self);
    }
}
