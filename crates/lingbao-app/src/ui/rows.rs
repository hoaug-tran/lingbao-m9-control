// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Setting rows: label and helper on the left, one control on the right.
use super::*;

pub(super) fn options<T: Copy + PartialEq + 'static>(
    cx: &Context<Control>,
    id: &'static str,
    values: &[T],
    selected: Option<T>,
    label: impl Fn(T) -> String,
    apply: fn(&mut Control, T),
) -> Div {
    segment_track(cx).children(
        values
            .iter()
            .copied()
            .enumerate()
            .map(|(i, v)| segment(cx, (id, i), label(v), selected == Some(v), move |s, _, _| apply(s, v))),
    )
}

pub(super) fn setting(p: Palette, label: impl Into<SharedString>, help: impl Into<SharedString>, control: impl IntoElement) -> Div {
    let help = help.into();
    row()
        .min_h(px(ROW_HEIGHT))
        .py(px(UNIT))
        .gap(px(2. * UNIT))
        .border_t_1()
        .border_color(p.line)
        .justify_between()
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(label.into())
                .when(!help.is_empty(), |r| r.child(hint(p, help))),
        )
        .child(div().flex_shrink_0().child(control))
}

/// Shown in place of a control when the mouse sent a value this app does not know.
pub(super) fn known(p: Palette, known: bool, control: impl IntoElement) -> gpui::AnyElement {
    if known {
        control.into_any_element()
    } else {
        row().child(hint(p, tr(UNKNOWN))).child(control).into_any_element()
    }
}
