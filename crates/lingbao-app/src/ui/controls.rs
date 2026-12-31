// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Every clickable or editable control in the app. Pages pick a kind, never colors.
use super::*;
use gpui::{App, Entity, Hsla, transparent_black};
use gpui_component::{button::ButtonCustomVariant, input::InputState};

struct Look {
    bg: Hsla,
    ink: Hsla,
    hover_bg: Hsla,
    hover_ink: Hsla,
}
fn dress(button: Button, look: Look, cx: &App) -> Button {
    let variant = ButtonCustomVariant::new(cx)
        .foreground(look.hover_ink)
        .hover(look.hover_bg)
        .hover_foreground(look.hover_ink)
        .active(look.hover_bg);
    button.custom(variant).bg(look.bg).text_color(look.ink)
}

fn base(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> Button {
    let label = label.into();
    Button::new(id)
        .when(!label.is_empty(), |b| b.label(label))
        .rounded(px(CONTROL_RADIUS))
        .h(px(CONTROL_HEIGHT))
        .px(px(CONTROL_PAD))
        .flex_shrink_0()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, window, cx| {
            f(this, window, cx);
            this.persist_macros();
            cx.notify();
        }))
}

/// Filled button for a secondary action.
pub(super) fn button(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> Button {
    let p = Palette::of(cx);
    let look = Look {
        bg: p.fill,
        ink: p.ink,
        hover_bg: p.fill_hover,
        hover_ink: p.ink,
    };
    dress(base(cx, id, label, f), look, cx)
}
/// The one main action on screen.
pub(super) fn primary(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> Button {
    let p = Palette::of(cx);
    let look = Look {
        bg: p.accent,
        ink: gpui::white(),
        hover_bg: p.accent_hover,
        hover_ink: gpui::white(),
    };
    dress(base(cx, id, label, f), look, cx)
}
/// Text button. Its hover fill keeps the same padding as a filled button.
pub(super) fn quiet(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> Button {
    let p = Palette::of(cx);
    let look = Look {
        bg: transparent_black(),
        ink: p.muted,
        hover_bg: p.ink.opacity(0.08),
        hover_ink: p.ink,
    };
    dress(base(cx, id, label, f), look, cx)
}
/// A clickable shape that draws its own states, such as a swatch or a timeline block.
pub(super) fn area(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .tab_index(0)
        .role(gpui::Role::Button)
        .aria_label(label)
        .on_click(cx.listener(move |this, _, window, cx| {
            f(this, window, cx);
            this.persist_macros();
            cx.notify();
        }))
}
/// Full-width list row. The hover fill reaches past the text on both sides.
pub(super) fn list_row(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    selected: bool,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> Button {
    let p = Palette::of(cx);
    let hover = p.ink.opacity(0.08);
    let look = Look {
        bg: if selected { hover } else { transparent_black() },
        ink: p.ink,
        hover_bg: if selected { p.ink.opacity(0.12) } else { p.ink.opacity(0.05) },
        hover_ink: p.ink,
    };
    dress(base(cx, id, "", f), look, cx)
        .h_auto()
        .justify_start()
        .mx(px(-LIST_PAD))
        .px(px(LIST_PAD))
        .py(px(UNIT))
        .aria_selected(selected)
}
/// One option out of a free-standing group.
pub(super) fn choice(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> Button {
    if selected { primary(cx, id, label, f) } else { button(cx, id, label, f) }.aria_selected(selected)
}

pub(super) fn segment_track(cx: &Context<Control>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(SEGMENT_GAP))
        .h(px(CONTROL_HEIGHT))
        .p(px(SEGMENT_GAP))
        .bg(Palette::of(cx).track)
        .rounded(px(CONTROL_RADIUS))
        .flex_shrink_0()
}
/// One option inside `segment_track`.
pub(super) fn segment(
    cx: &Context<Control>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    f: impl Fn(&mut Control, &mut Window, &mut Context<Control>) + 'static,
) -> Button {
    let p = Palette::of(cx);
    let look = if selected {
        Look {
            bg: p.ink,
            ink: p.surface,
            hover_bg: p.ink,
            hover_ink: p.surface,
        }
    } else {
        Look {
            bg: transparent_black(),
            ink: p.muted,
            hover_bg: p.ink.opacity(0.08),
            hover_ink: p.ink,
        }
    };
    dress(base(cx, id, label, f), look, cx)
        .aria_selected(selected)
        .h(px(CONTROL_HEIGHT - 2. * SEGMENT_GAP))
        .rounded(px(CONTROL_RADIUS - SEGMENT_GAP))
        .px(px(11.))
}

/// Box shared by every place that takes typed text.
fn field_box(p: Palette, editing: bool) -> Div {
    row()
        .gap(px(4.))
        .h(px(CONTROL_HEIGHT))
        .px(px(10.))
        .flex_shrink_0()
        .rounded(px(CONTROL_RADIUS))
        .border_1()
        .border_color(if editing { p.ink } else { p.edge })
        .bg(p.field)
}
pub(super) fn text_field(cx: &Context<Control>, input: &Entity<InputState>) -> Div {
    let p = Palette::of(cx);
    field_box(p, false)
        .flex_1()
        .min_w_0()
        .px_0()
        .child(Input::new(input).appearance(false).size_full())
}

impl Control {
    /// A value that turns into an input in place. Enter or leaving the box keeps it, Esc drops it.
    pub(super) fn field(
        &self,
        cx: &Context<Self>,
        id: &'static str,
        label: &'static str,
        edit: Edit,
        value: impl ToString,
        unit: &'static str,
    ) -> gpui::AnyElement {
        let p = self.palette;
        let value = value.to_string();
        let unit = (!unit.is_empty()).then(|| hint(p, unit));
        if self.edit == Some(edit) {
            return field_box(p, true)
                .w(px(FIELD_WIDTH))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(NUMERAL)
                        .child(Input::new(&self.value).appearance(false).px_0().h(px(CONTROL_HEIGHT - 2.))),
                )
                .children(unit)
                .into_any_element();
        }
        let shown = value.clone();
        field_box(p, false)
            .id(id)
            .w(px(FIELD_WIDTH))
            .justify_between()
            .cursor_text()
            .tab_index(0)
            .role(gpui::Role::Button)
            .aria_label(format!("{label}, {shown}"))
            .hover(|s| s.border_color(p.ink))
            .focus_visible(|s| s.border_color(p.accent))
            .on_click(cx.listener(move |s, _, w, cx| {
                s.start_edit(edit, &value, w, cx);
                cx.notify();
            }))
            .child(div().font_family(NUMERAL).child(shown))
            .children(unit)
            .into_any_element()
    }
}
