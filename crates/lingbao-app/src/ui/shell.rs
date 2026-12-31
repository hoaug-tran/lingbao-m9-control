// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use lingbao_core::ThemeChoice;

pub(super) fn row() -> Div {
    div().flex().flex_row().items_center().gap(px(UNIT))
}
pub(super) fn column() -> Div {
    div().flex().flex_col()
}
pub(super) fn line(p: Palette) -> Div {
    div().h(px(1.)).w_full().flex_shrink_0().bg(p.line)
}
pub(super) fn section(text: impl Into<SharedString>) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE))
        .line_height(px(TITLE_LINE))
        .child(text.into())
}
pub(super) fn hint(p: Palette, text: impl Into<SharedString>) -> Div {
    div().text_color(p.muted).text_size(px(SMALL)).line_height(px(18.)).child(text.into())
}

impl Control {
    fn keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if self.recorder.active {
            return;
        }
        if self.button_editor.capture && self.page == Page::Buttons {
            if self.capture_binding(event) {
                window.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if self.edit.is_none()
            && !self.profile_menu
            && self.focus.contains_focused(window, cx)
            && self.page == Page::Performance
            && matches!(stroke.key.as_str(), "left" | "right")
        {
            let i = self.selected_stage;
            let value = self.draft.config.stages[i].x.unwrap_or(DPI_INPUT_MIN);
            self.set_dpi(
                i,
                if stroke.key == "left" {
                    value.saturating_sub(DPI_STEP)
                } else {
                    value.saturating_add(DPI_STEP)
                },
            );
            cx.notify();
            return;
        }
        if self.edit.is_none()
            && !self.profile_menu
            && self.focus.contains_focused(window, cx)
            && self.page == Page::Buttons
            && matches!(stroke.key.as_str(), "left" | "right" | "up" | "down")
        {
            let previous = matches!(stroke.key.as_str(), "left" | "up");
            self.selected_button = (self.selected_button + if previous { 5 } else { 1 }) % 6;
            self.button_editor = Default::default();
            cx.notify();
            return;
        }
        let key = stroke.key.as_str();
        if self.renaming_macro && key == "enter" {
            self.rename_macro(cx);
            cx.notify();
            return;
        }
        if let Some(rename) = self.cell_edit
            && key == "enter"
        {
            self.edit_cell(rename, cx);
            cx.notify();
            return;
        }

        if stroke.modifiers.control {
            let typing = window.focused(cx).is_some_and(|f| {
                [&self.value, &self.cell_name, &self.profile_name, &self.macro_name]
                    .iter()
                    .any(|i| i.read(cx).focus_handle(cx) == f)
            });
            if key == "s" {
                self.finish_edit(cx);
                self.apply();
            } else if key == "z" && !typing {
                self.undo();
            } else if key == "," {
                self.profile_menu = false;
                self.navigate(Page::Settings, window, cx);
            } else if let Some(page) = key.parse::<usize>().ok().and_then(|v| v.checked_sub(1)).and_then(|i| Page::ALL.get(i)) {
                self.profile_menu = false;
                self.navigate(*page, window, cx);
            } else if key == "t" {
                let mut next = self.settings.clone();
                next.theme = if self.palette.dark { ThemeChoice::Light } else { ThemeChoice::Dark };
                if let Err(e) = self.save_settings(next) {
                    self.error(e)
                }
            } else {
                return;
            }
        } else if key == "escape" {
            self.button_editor.capture = false;
            self.renaming_macro = false;
            self.cell_edit = None;
            if self.edit.take().is_none() {
                self.notice = None
            }
            self.focus.focus(window, cx);
        } else if key == "enter" && self.edit.is_some() && self.value.read(cx).focus_handle(cx).is_focused(window) {
            if let Err(e) = self.save_edit(cx) {
                self.error(e)
            }
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    /// Fades an element in when it first appears under this id.
    fn fade(&self, id: impl Into<ElementId>, element: Div) -> gpui::AnyElement {
        if !self.animate {
            return element.into_any_element();
        }
        let fade = gpui::Animation::new(std::time::Duration::from_millis(MOTION_MS)).with_easing(gpui::ease_out_quint());
        element.with_animation(id, fade, |el, t| el.opacity(t)).into_any_element()
    }

    fn footer(&self) -> Div {
        row().flex_shrink_0().mx(px(LIST_PAD)).pt(px(14.)).border_t_1().border_color(self.palette.line)
    }

    fn content(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let page = if self.profile_menu {
            self.profiles(cx)
        } else {
            match self.page {
                Page::Battery => self.battery(cx),
                Page::Performance => self.performance(cx),
                Page::Buttons => self.buttons(cx),
                Page::Macros => self.macros(cx),
                Page::Diagnostics => self.diagnostics(cx),
                Page::Settings => self.settings(cx),
            }
        };
        let mut body = column().size_full().min_h_0().gap(px(16.));
        if let Some(name) = &self.pending_profile {
            let name = name.clone();
            body = body.child(
                row()
                    .px(px(LIST_PAD))
                    .child(div().flex_1().child(tr("Opening this profile discards your unsaved changes.")))
                    .child(button(cx, "cancel-profile", tr("Go back"), |s, _, _| s.pending_profile = None))
                    .child(primary(cx, "discard-profile", tr("Open anyway"), move |s, _, _| {
                        s.pending_profile = None;
                        s.open_profile(&name);
                    })),
            );
        }
        let view = match self.page {
            _ if self.profile_menu => Page::ALL.len() + BUTTONS.len(),
            Page::Buttons => Page::ALL.len() + self.selected_button,
            page => page as usize,
        };
        let page = self.fade(("page", view), page);
        body = body.child(
            div()
                .id(("scroll", self.page as usize))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(div().px(px(LIST_PAD)).pb(px(UNIT)).child(page)),
        );
        if let Some((error, msg)) = &self.notice {
            let color = if *error { p.danger } else { p.muted };
            body = body.child(
                self.footer()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(SMALL))
                            .line_height(px(18.))
                            .text_color(color)
                            .child(msg.clone()),
                    )
                    .when(self.deleted_macro.is_some(), |r| {
                        r.child(quiet(cx, "undo-macro", tr("Undo"), |s, _, _| s.undo_macro()))
                    })
                    .child(
                        quiet(cx, "dismiss", "\u{e8bb}", |s, _, _| {
                            s.notice = None;
                            s.deleted_macro = None;
                        })
                        .px(px(10.))
                        .font_family(ICON_FONT)
                        .accessibility_label(tr("Close")),
                    ),
            );
        }
        if self.busy {
            body = body.child(self.footer().child(hint(p, tr(SAVING))));
        } else if self.dirty() {
            let offline = self.live.battery.is_none();
            body = body.child(
                self.footer()
                    .child(
                        hint(
                            p,
                            if offline {
                                tr("Not saved, waiting for the mouse")
                            } else {
                                tr("Not saved to the mouse yet")
                            },
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(quiet(cx, "revert", tr("Discard"), |s, _, _| s.revert()).tooltip(tr("Go back to the settings on the mouse")))
                    .child(primary(cx, "save", tr("Save to mouse"), |s, _, _| s.apply()).tooltip("Ctrl+S")),
            );
        }
        body
    }
}

impl Render for Control {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let viewport = window.viewport_size();
        let panel_width = (f32::from(viewport.width) - STAGE).clamp(460., CONTENT + 2. * PANEL_X);
        let stage_width = f32::from(viewport.width) - panel_width;
        let available = size(px(stage_width), viewport.height - px(HEADER));
        let macros = self.page == Page::Macros && !self.profile_menu && !self.draft.sequences.is_empty();
        self.advance_mouse(available, !macros, window, cx);
        let stage = if macros {
            self.macro_list(cx)
        } else {
            self.mouse_stage(available, window, cx)
        };

        column()
            .size_full()
            .bg(p.ground)
            .text_color(p.ink)
            .font_family(FONT)
            .text_size(px(BODY))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::keys))
            .on_modifiers_changed(cx.listener(|s, e: &ModifiersChangedEvent, _, cx| {
                if s.button_editor.capture && s.page == Page::Buttons {
                    let m = e.modifiers;
                    let modifier = u8::from(m.control) | u8::from(m.shift) << 1 | u8::from(m.alt) << 2 | u8::from(m.platform) << 3;
                    if modifier != 0 {
                        s.draft.keys[s.selected_button] = Some(protocol::Action::Keyboard { modifier, key: 0 });
                    } else {
                        s.button_editor.capture = false;
                    }
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|s, e: &gpui::MouseMoveEvent, _, cx| {
                if s.motion.grabbed() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        s.motion.drag([f32::from(e.position.x), f32::from(e.position.y)]);
                    } else {
                        s.motion.release();
                    }
                    cx.notify();
                }
            }))
            .child(self.header(cx))
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .gap_0()
                    .items_stretch()
                    .child(stage.w(px(stage_width)).flex_shrink_0().h_full().bg(p.stage).border_r_1().border_color(p.line))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .max_w(px(CONTENT + 2. * PANEL_X))
                            .h_full()
                            .bg(p.surface)
                            .px(px(PANEL_X - LIST_PAD))
                            .py(px(PANEL_Y))
                            .child(self.content(cx)),
                    ),
            )
    }
}
