// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

mod art;
mod gaps;
mod hits;
mod mesh;
mod motion;
mod render;
mod shape;
mod vector;

pub use motion::Motion;

use super::*;
use gpui::MouseMoveEvent;
use lingbao_core::MouseColor;
use std::{cell::Cell, rc::Rc};

const ART_SCALE: f32 = 0.88;
/// Shell colors in the order shown, with the dot that stands for each.
const SHELLS: [(MouseColor, &str, u32); 3] = [
    (MouseColor::Black, "Black", 0x1b1d1f),
    (MouseColor::White, "White", 0xf4f5f5),
    (MouseColor::Red, "Red", 0xb3202c),
];
const DRAWING_WIDTH: f32 = 440.;
const DRAWING_HEIGHT: f32 = 632.;

/// The drawing shrinks to fit a small stage and never grows.
fn stage_scale(area: gpui::Size<gpui::Pixels>) -> f32 {
    (f32::from(area.width) / DRAWING_WIDTH).min(f32::from(area.height) / DRAWING_HEIGHT).min(1.)
}

/// The button under the mouse, which sits right of the sensor.
const BOTTOM_BUTTON: usize = 5;
const BOTTOM_BUTTON_AT: [f32; 4] = [52., 180., 25., 39.];

fn hit(x: f32, y: f32, underside: bool) -> Option<usize> {
    let (x, y) = ((x - 220.) / ART_SCALE, (y - 72.) / ART_SCALE);
    if !underside {
        return hits::button_at(x, y);
    }
    let [left, top, width, height] = BOTTOM_BUTTON_AT;
    ((left..left + width).contains(&x) && (top..top + height).contains(&y)).then_some(BOTTOM_BUTTON)
}

fn mouse_drawing(
    p: Palette,
    hot: Option<usize>,
    glow: gpui::Hsla,
    battery: Option<f32>,
    labels: bool,
    underside: bool,
    bounds: Rc<Cell<Bounds<gpui::Pixels>>>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |area, _, window, _| {
            bounds.set(area);
            let scale = stage_scale(area.size);
            let ox = area.origin.x + (area.size.width - px(DRAWING_WIDTH * scale)) / 2.;
            let oy = area.origin.y + (area.size.height - px(DRAWING_HEIGHT * scale)) / 2.;
            let at = |x: f32, y: f32| point(ox + px(x * scale), oy + px(y * scale));
            let body = |x: f32, y: f32| at(220. + x * ART_SCALE, 72. + y * ART_SCALE);
            let rect = |x, y, w, h, radius, color, window: &mut Window| {
                window.paint_quad(
                    fill(Bounds::new(body(x, y), size(px(w * ART_SCALE * scale), px(h * ART_SCALE * scale))), color)
                        .corner_radii(px(radius * ART_SCALE * scale)),
                );
            };
            if underside {
                let [x, y, w, h] = BOTTOM_BUTTON_AT;
                let color = if hot == Some(BOTTOM_BUTTON) { p.accent } else { p.edge };
                if hot == Some(BOTTOM_BUTTON) {
                    rect(x, y, w, h, w / 2., glow, window);
                }
                if labels {
                    let corner = point(at(416., 0.).x, body(x, y + h / 2.).y);
                    let mut b = PathBuilder::stroke(px(scale));
                    b.move_to(body(x + w, y + h / 2.));
                    b.line_to(corner);
                    b.line_to(at(416., 564.));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                return;
            }
            if let Some(index) = hot.and_then(|b| match b {
                0 => Some(0),
                1 => Some(1),
                4 => Some(2),
                3 => Some(3),
                _ => None,
            }) && let Ok(path) = hits::shape(index, body).build()
            {
                window.paint_path(path, glow.opacity(if index < 2 { 0.78 } else { 1. }));
            }
            if hot == Some(2) {
                rect(-15.5, 61., 31., 76., 8., glow.opacity(0.8), window);
            }
            if let Some(level) = battery {
                rect(-46., 262., 92., 140., 9., p.edge, window);
                rect(-45., 263., 90., 138., 8., rgb(0x0c0d0e).into(), window);
                rect(-41., 267. + 130. * (1. - level), 82., 130. * level, 5., p.good, window);
            }
            if labels {
                for (i, x0, x1, y) in [
                    (0, 24., 160., 146.),
                    (4, 24., 110., 230.),
                    (3, 24., 110., 298.),
                    (2, 416., 236., 146.),
                    (1, 416., 290., 214.),
                ] {
                    let color = if hot == Some(i) { p.accent } else { p.edge };
                    let mut b = PathBuilder::stroke(px(scale));
                    b.move_to(at(x0, y));
                    b.line_to(at(x1, y));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                    window.paint_quad(fill(Bounds::new(at(x1 - 2.5, y - 2.5), size(px(5. * scale), px(5. * scale))), color).corner_radii(px(2.5 * scale)));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

impl Control {
    fn shell_picker(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let current = self.settings.mouse_color;
        let name = SHELLS.iter().find(|(c, ..)| *c == current).map_or("", |(_, name, _)| tr(name));
        column()
            .items_center()
            .gap(px(6.))
            .child(row().children(SHELLS.into_iter().enumerate().map(|(i, (color, name, dot))| {
                let selected = color == current;
                area(cx, ("shell", i), tr(name), move |s, _, _| s.change_settings(|v| v.mouse_color = color))
                    .relative()
                    .size(px(28.))
                    .rounded_full()
                    .border_2()
                    .border_color(if selected { p.ink } else { gpui::transparent_black() })
                    .when(!selected, |s| s.hover(|s| s.border_color(p.edge)))
                    .focus_visible(|s| s.border_color(p.accent))
                    .aria_selected(selected)
                    .child(
                        div()
                            .absolute()
                            .inset(px(4.))
                            .rounded_full()
                            .bg(rgb(dot))
                            .border_1()
                            .border_color(p.ink.opacity(0.25)),
                    )
            })))
            .child(hint(p, trf!("Mouse color: {}", name)))
    }
    fn wants_underside(&self) -> bool {
        self.page == Page::Buttons && !self.profile_menu && self.selected_button == BOTTOM_BUTTON
    }
    fn select_button(&mut self, button: usize) {
        self.selected_button = button;
        self.hover_button = None;
        self.button_editor = Default::default();
        self.edit = None;
        self.motion.show(button == BOTTOM_BUTTON);
    }
    /// Steps the turn and the color change, and asks for the next frame while either runs.
    pub(super) fn advance_mouse(&mut self, available: gpui::Size<gpui::Pixels>, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_button != BOTTOM_BUTTON {
            self.motion.top_button = self.selected_button;
        }
        let underside = self.wants_underside();
        let led = self
            .draft
            .config
            .stages
            .get(self.draft.config.active_stage.map_or(self.selected_stage, usize::from))
            .map_or([255, 0, 255], |s| s.rgb);
        let scale = stage_scale(available) * ART_SCALE * window.scale_factor();
        let (old, more) = self.motion.advance(underside, self.settings.mouse_color, led, scale, self.animate && visible);
        if let Some(old) = old {
            cx.drop_image(old, Some(window));
        }
        if more {
            window.request_animation_frame();
        }
    }
    pub(super) fn mouse_stage(&self, available: gpui::Size<gpui::Pixels>, window: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let scale = stage_scale(available);
        let label_x = (f32::from(available.width) - DRAWING_WIDTH * scale) / 2. + 24. * scale;
        let label_y = (f32::from(available.height) - DRAWING_HEIGHT * scale) / 2.;
        let labels = self.page == Page::Buttons && !self.profile_menu;
        let hot = if self.page == Page::Diagnostics {
            self.tester.pressed
        } else if labels {
            self.hover_button.or(Some(self.selected_button))
        } else {
            None
        };
        let battery = (self.page == Page::Battery)
            .then(|| self.display_battery().map(|b| f32::from(b.percent) / 100.))
            .flatten();
        let shell = self.settings.mouse_color;
        // The accent disappears on the red shell.
        let glow = if shell == MouseColor::Red { gpui::white() } else { p.accent };
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let underside = self.motion.underside();
        let shown = self.motion.labels();
        let draw = mouse_drawing(p, hot, glow, battery, labels, underside, bounds.clone());
        let locate = move |position: gpui::Point<gpui::Pixels>| {
            let area = bounds.get();
            let scale = stage_scale(area.size);
            if scale <= 0. {
                return None;
            }
            let x = f32::from(position.x - area.origin.x) - (f32::from(area.size.width) - DRAWING_WIDTH * scale) / 2.;
            let y = f32::from(position.y - area.origin.y) - (f32::from(area.size.height) - DRAWING_HEIGHT * scale) / 2.;
            hit(x / scale, y / scale, underside)
        };
        let click_at = locate.clone();
        // One image pixel per screen pixel, or the picture turns soft.
        let density = window.scale_factor();
        let snap = |v: f32| px((v * density).round() / density);
        let art = self.motion.image.size(0);
        let (art_width, art_height) = (art.width.0 as f32 / density, art.height.0 as f32 / density);
        let mut stage = div()
            .relative()
            .overflow_hidden()
            .child(
                gpui::img(self.motion.image.clone())
                    .absolute()
                    .left(snap((f32::from(available.width) - art_width) / 2.))
                    .top(snap(label_y + (72. - 10. * ART_SCALE) * scale))
                    .w(px(art_width))
                    .h(px(art_height)),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                let next = locate(e.position);
                if next != s.hover_button {
                    s.hover_button = next;
                    cx.notify();
                }
            }))
            .on_any_mouse_down(cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                if s.page == Page::Diagnostics {
                    s.tester.press(e.button);
                } else if e.button == MouseButton::Left {
                    s.focus.focus(w, cx);
                    if e.click_count == 2 && s.motion.tilted() {
                        s.motion.show(s.wants_underside());
                    } else {
                        s.motion.press([f32::from(e.position.x), f32::from(e.position.y)]);
                    }
                }
                cx.notify();
            }))
            .on_scroll(cx.listener(|s, e: &ScrollEvent, _, cx| {
                if s.page == Page::Diagnostics {
                    s.tester.scroll(e.delta);
                    cx.notify();
                }
            }));
        for mouse in [
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::Navigate(NavigationDirection::Back),
            MouseButton::Navigate(NavigationDirection::Forward),
        ] {
            let click_at = click_at.clone();
            stage = stage
                .on_mouse_up(
                    mouse,
                    cx.listener(move |s, e: &gpui::MouseUpEvent, _, cx| {
                        if s.page == Page::Diagnostics {
                            s.tester.release(mouse);
                        } else if mouse == MouseButton::Left
                            && s.motion.release()
                            && labels
                            && s.motion.resting()
                            && let Some(i) = click_at(e.position)
                        {
                            s.select_button(i);
                        }
                        cx.notify();
                    }),
                )
                .on_mouse_up_out(
                    mouse,
                    cx.listener(move |s, _, _, cx| {
                        if s.page == Page::Diagnostics {
                            s.tester.release(mouse);
                            cx.notify();
                        } else if mouse == MouseButton::Left && s.motion.grabbed() {
                            s.motion.release();
                            cx.notify();
                        }
                    }),
                );
        }
        let mut overlay = div().absolute().size_full().opacity(shown).child(draw);
        if labels {
            // Widths keep the text clear of the mouse.
            for (i, y, width, right) in [
                (0, 106., 100., false),
                (4, 190., 86., false),
                (3, 258., 86., false),
                (2, 106., 86., true),
                (1, 174., 86., true),
                (BOTTOM_BUTTON, 572., 180., true),
            ] {
                if underside && i != BOTTOM_BUTTON {
                    continue;
                }
                let name = tr(BUTTONS[i]);
                let action = actions::action_name(&self.draft, self.draft.keys[i]);
                overlay = overlay.child(
                    area(cx, ("mouse-label", i), format!("{name}, {action}"), move |s, _, _| s.select_button(i))
                        .absolute()
                        .when(right, |b| b.right(px(label_x)))
                        .when(!right, |b| b.left(px(label_x)))
                        .top(px(label_y + y * scale))
                        .w(px(width * scale))
                        .text_size(px(BODY * scale))
                        .line_height(px(20. * scale))
                        .on_hover(cx.listener(move |s, hovered: &bool, _, cx| {
                            s.hover_button = hovered.then_some(i);
                            cx.notify();
                        }))
                        .child(
                            column()
                                .items_start()
                                .when(right, |b| b.items_end())
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if hot == Some(i) { p.accent } else { p.ink })
                                        .child(name),
                                )
                                .child(
                                    hint(p, action)
                                        .max_w_full()
                                        .truncate()
                                        .text_size(px(SMALL * scale))
                                        .line_height(px(18. * scale)),
                                ),
                        ),
                );
            }
            if underside {
                overlay = overlay.child(
                    area(cx, "mouse-top", tr("Turn to the top side"), |s, _, _| s.select_button(s.motion.top_button))
                        .absolute()
                        .left(px(label_x))
                        .top(px(label_y + 572. * scale))
                        .text_size(px(BODY * scale))
                        .line_height(px(20. * scale))
                        .hover(|s| s.text_color(p.accent))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Top side")))
                        .child(hint(p, tr("Turn the mouse back")).text_size(px(SMALL * scale)).line_height(px(18. * scale))),
                );
            }
        } else if self.page == Page::Battery && !self.profile_menu {
            stage = stage.child(
                self.cell_switcher(cx)
                    .absolute()
                    .top(px(label_y + 584. * scale))
                    .left(px(label_x))
                    .right(px(label_x)),
            );
        } else if self.page == Page::Settings && !self.profile_menu {
            stage = stage.child(self.shell_picker(cx).absolute().bottom(px(20.)).w_full());
        } else if !self.profile_menu && matches!(self.page, Page::Diagnostics | Page::Performance) {
            let text = if self.page == Page::Diagnostics {
                tr("Click and scroll inside this window")
            } else {
                tr("The light on the mouse shows the active stage")
            };
            stage = stage.child(hint(p, text).absolute().bottom(px(20.)).w_full().text_center());
        }
        let turns = self.page != Page::Diagnostics;
        stage
            .when(turns && !self.motion.grabbed(), |s| s.cursor_grab())
            .when(turns && self.motion.grabbed(), |s| s.cursor_grabbing())
            .when(shown > 0., |s| s.child(overlay))
            .when(self.motion.tilted(), |s| {
                s.child(hint(p, tr("Double-click to lay the mouse flat")).absolute().top(px(20.)).w_full().text_center())
            })
    }
}
