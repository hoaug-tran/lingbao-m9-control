// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! DPI: six stage tiles, then one slider and the details of the chosen stage.
use super::*;
use std::{cell::Cell, rc::Rc};

const TILE_HEIGHT: f32 = 54.;
const SLIDER_HEIGHT: f32 = 44.;
const RAIL_Y: f32 = 12.;
const THUMB: f32 = 18.;
const LABELLED: [u16; 4] = [100, 1000, 5000, 26_000];

fn position(value: u16) -> f32 {
    (f32::from(value).max(100.) / 100.).ln() / 260_f32.ln()
}
fn value_at(position: f32) -> u16 {
    ((100. * 260_f32.powf(position.clamp(0., 1.)) / 50.).round() * 50.).clamp(100., 26000.) as u16
}
fn rgb_of(color: [u8; 3]) -> gpui::Hsla {
    rgb(u32::from_be_bytes([0, color[0], color[1], color[2]])).into()
}

impl Control {
    pub fn set_dpi(&mut self, i: usize, value: u16) {
        let step = u32::from(DPI_STEP);
        let value = ((u32::from(value).clamp(u32::from(DPI_INPUT_MIN), u32::from(protocol::DPI_MAX)) + step / 2) / step * step) as u16;
        self.draft.config.stages[i].x = Some(value);
        self.draft.config.stages[i].y = Some(value);
        self.refresh_tray();
    }
    fn select_stage(&mut self, i: usize) {
        self.selected_stage = i;
        if self.draft.config.stages[i].enabled == Some(true) {
            self.draft.config.active_stage = Some(i as u8);
        }
        self.refresh_tray();
    }
    fn enable_stage(&mut self, i: usize, on: bool) {
        let config = &mut self.draft.config;
        if on {
            config.stages[i].enabled = Some(true);
            config.active_stage = Some(i as u8);
        } else {
            let Some(other) = (0..config.stages.len()).find(|&j| j != i && config.stages[j].enabled == Some(true)) else {
                return self.error(tr("At least one DPI stage must stay on."));
            };
            config.stages[i].enabled = Some(false);
            if config.active_stage == Some(i as u8) {
                config.active_stage = Some(other as u8);
            }
        }
        self.refresh_tray();
    }

    fn stage_tile(&self, i: usize, cx: &Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let stage = self.draft.config.stages[i];
        let selected = i == self.selected_stage;
        let on = stage.enabled == Some(true);
        let dpi = stage.x.unwrap_or(DPI_INPUT_MIN);
        let ink = if selected { p.surface } else { p.ink };
        area(cx, ("stage", i), trf!("Stage {}, {} DPI", i + 1, dpi), move |s, _, _| s.select_stage(i))
            .flex_1()
            .min_w_0()
            .h(px(TILE_HEIGHT))
            .rounded(px(CONTROL_RADIUS))
            .bg(if selected { p.ink } else { p.fill })
            .when(!selected, |t| t.hover(|s| s.bg(p.fill_hover)))
            .focus_visible(|s| s.border_1().border_color(p.accent))
            .aria_selected(selected)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .child(
                div()
                    .font_family(NUMERAL)
                    .text_size(px(17.))
                    .text_color(if on { ink } else { ink.opacity(0.45) })
                    .child(dpi.to_string()),
            )
            .child(if on {
                div().w(px(20.)).h(px(4.)).rounded_full().bg(rgb_of(stage.rgb)).into_any_element()
            } else {
                div()
                    .text_size(px(11.))
                    .line_height(px(12.))
                    .text_color(ink.opacity(0.6))
                    .child(tr("Off"))
                    .into_any_element()
            })
    }

    fn dpi_slider(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let i = self.selected_stage;
        let stage = self.draft.config.stages[i];
        let here = position(stage.x.unwrap_or(DPI_INPUT_MIN));
        let on = stage.enabled == Some(true);
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let painted = bounds.clone();
        let rail = canvas(
            |_, _, _| (),
            move |b, _, w, _| {
                painted.set(b);
                let left = b.origin.x + px(THUMB / 2.);
                let width = b.size.width - px(THUMB);
                let bar = |from: f32, to: f32| Bounds::new(point(left + width * from, b.origin.y + px(RAIL_Y - 2.)), size(width * (to - from), px(4.)));
                w.paint_quad(fill(bar(0., 1.), p.fill_hover).corner_radii(px(2.)));
                w.paint_quad(fill(bar(0., here), if on { p.ink } else { p.edge }).corner_radii(px(2.)));
                for v in LABELLED {
                    w.paint_quad(fill(
                        Bounds::new(point(left + width * position(v) - px(0.5), b.origin.y + px(RAIL_Y + 11.)), size(px(1.), px(4.))),
                        p.edge,
                    ));
                }
                let dot = |radius: f32, color: gpui::Hsla| {
                    let center = point(left + width * here, b.origin.y + px(RAIL_Y));
                    fill(
                        Bounds::new(center - point(px(radius), px(radius)), size(px(2. * radius), px(2. * radius))),
                        color,
                    )
                    .corner_radii(px(radius))
                };
                w.paint_quad(dot(THUMB / 2., if on { p.ink } else { p.edge }));
                w.paint_quad(dot(THUMB / 2. - 4., rgb_of(stage.rgb)));
            },
        )
        .size_full();
        let to_value = move |x: gpui::Pixels| {
            let b = bounds.get();
            value_at(f32::from(x - b.origin.x - px(THUMB / 2.)) / f32::from(b.size.width - px(THUMB)))
        };
        let drag = to_value.clone();
        let label = |v: u16| {
            // Zero-width anchor on the tick, with the text centred over it.
            let edge = v == LABELLED[0] || v == LABELLED[LABELLED.len() - 1];
            div()
                .absolute()
                .top(px(RAIL_Y + 15.))
                .left(relative(position(v)))
                .ml(px(THUMB / 2. - THUMB * position(v)))
                .w_0()
                .flex()
                .when(!edge, |d| d.justify_center())
                .when(v == LABELLED[LABELLED.len() - 1], |d| d.justify_end())
                .child(hint(p, v.to_string()).font_family(NUMERAL).flex_shrink_0().whitespace_nowrap())
        };
        div()
            .relative()
            .h(px(SLIDER_HEIGHT))
            .cursor_pointer()
            .child(rail)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.dragging_stage = Some(i);
                    s.set_dpi(i, to_value(e.position.x));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |s, e: &gpui::MouseMoveEvent, _, cx| {
                if s.dragging_stage == Some(i) && e.dragging() {
                    s.set_dpi(i, drag(e.position.x));
                    cx.notify();
                } else {
                    s.dragging_stage = None;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.dragging_stage = None))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.dragging_stage = None))
            .children(LABELLED.map(label))
    }

    fn swatch(&self, i: usize, j: usize, color: [u8; 3], cx: &Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let selected = self.draft.config.stages[i].rgb == color;
        area(cx, ("swatch", j), color_text(color), move |s, _, _| s.draft.config.stages[i].rgb = color)
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_2()
            .border_color(if selected { p.ink } else { gpui::transparent_black() })
            .when(!selected, |s| s.hover(|s| s.border_color(p.edge)))
            .focus_visible(|s| s.border_color(p.accent))
            .aria_selected(selected)
            .child(div().size(px(14.)).rounded_full().bg(rgb_of(color)))
    }

    pub(super) fn dpi(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let i = self.selected_stage;
        let stage = self.draft.config.stages[i];
        let dpi = stage.x.unwrap_or(DPI_INPUT_MIN);
        let on = stage.enabled == Some(true);
        column()
            .gap(px(2. * UNIT))
            .child(row().children((0..self.draft.config.stages.len()).map(|i| self.stage_tile(i, cx))))
            .child(
                row()
                    .items_start()
                    .gap(px(2.5 * UNIT))
                    .child(self.dpi_slider(cx).flex_1().min_w_0())
                    .child(self.field(cx, "dpi-value", "DPI", Edit::Dpi(i), dpi, "DPI")),
            )
            .when(stage.x != stage.y, |r| {
                r.child(hint(p, format!("X {} DPI, Y {} DPI", stage.x.unwrap_or(0), stage.y.unwrap_or(0))))
            })
            .child(
                row()
                    .justify_between()
                    .child(
                        row()
                            .gap(px(12.))
                            .child(self.toggle(cx, "stage-enabled", tr("Use this stage"), on, move |s, v| s.enable_stage(i, v)))
                            .child(tr("Use this stage")),
                    )
                    .child(
                        row()
                            .gap(px(4.))
                            .child(hint(p, tr("LED color")).mr(px(4.)))
                            .children(DPI_PRESETS.into_iter().enumerate().map(|(j, color)| self.swatch(i, j, color, cx)))
                            .child(
                                div()
                                    .ml(px(UNIT))
                                    .child(self.field(cx, "stage-color", tr("LED color"), Edit::StageColor(i), color_text(stage.rgb), "")),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slider_round_trip() {
        for v in (100..=26000).step_by(50) {
            assert_eq!(value_at(position(v)), v);
        }
        assert_eq!(value_at(-1.), 100);
        assert_eq!(value_at(2.), 26000);
    }
}
