// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

const TRACK: (f32, f32) = (38., 20.);
const THUMB: f32 = 14.;
const INSET: f32 = 3.;

impl Control {
    pub(super) fn toggle(
        &self,
        cx: &Context<Self>,
        id: &'static str,
        label: &'static str,
        on: bool,
        apply: impl Fn(&mut Self, bool) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        let travel = TRACK.0 - THUMB - 2. * INSET;
        let thumb = div().absolute().top(px(INSET)).size(px(THUMB)).rounded_full().bg(gpui::white());
        let thumb = if self.animate {
            thumb
                .with_animation(
                    (id, on as usize),
                    gpui::Animation::new(std::time::Duration::from_millis(MOTION_MS)),
                    move |el, t| el.left(px(INSET + travel * if on { t } else { 1. - t })),
                )
                .into_any_element()
        } else {
            thumb.left(px(if on { INSET + travel } else { INSET })).into_any_element()
        };
        let state = if on { tr("on") } else { tr("off") };
        area(cx, id, format!("{label}, {state}"), move |s, _, _| apply(s, !on))
            .relative()
            .flex_shrink_0()
            .w(px(TRACK.0))
            .h(px(TRACK.1))
            .rounded_full()
            .bg(if on { p.accent } else { p.edge.opacity(0.6) })
            .hover(|s| s.bg(if on { p.accent_hover } else { p.edge }))
            .focus_visible(|s| s.border_1().border_color(p.ink))
            .role(gpui::Role::Switch)
            .child(thumb)
    }
}
