// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

const TABS: &[Page] = Page::ALL.split_at(Page::Settings as usize).0;
const TAB_WIDTH: f32 = 96.;
const TAB_LINE: f32 = 2.;
const TAB_SLIDE_MS: u64 = 260;
const PROFILE_WIDTH: f32 = 140.;

impl Control {
    fn tab_open(&self, page: Page) -> bool {
        self.page == page && !self.profile_menu
    }

    /// Every tab has the same width, so the targets and the marker never depend on the word inside.
    fn tab(&self, i: usize, page: Page, cx: &Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let selected = self.tab_open(page);
        area(cx, ("nav", i), page.title(), move |s, w, cx| {
            s.profile_menu = false;
            s.navigate(page, w, cx);
        })
        .relative()
        .w(px(TAB_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .role(gpui::Role::Tab)
        .aria_selected(selected)
        .text_color(if selected { p.ink } else { p.muted })
        .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .when(!selected, |tab| tab.hover(|s| s.bg(p.ink.opacity(0.05)).text_color(p.ink)))
        .focus_visible(|s| s.bg(p.fill))
        .child(page.title())
    }

    /// The marker behind the open tab. It slides over from the last one.
    fn tab_marker(&self) -> Option<gpui::AnyElement> {
        let p = self.palette;
        let place = |page: Page| TABS.iter().position(|tab| *tab == page).map(|i| i as f32 * TAB_WIDTH);
        let to = place(self.page).filter(|_| self.tab_open(self.page))?;
        let from = place(self.tab_from).unwrap_or(to);
        let marker = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(to))
            .w(px(TAB_WIDTH))
            .bg(p.fill)
            .child(div().absolute().left_0().right_0().bottom_0().h(px(TAB_LINE)).bg(p.accent));
        if !self.animate || from == to {
            return Some(marker.into_any_element());
        }
        let slide = gpui::Animation::new(std::time::Duration::from_millis(TAB_SLIDE_MS)).with_easing(gpui::ease_out_quint());
        let id = ("tab-marker", self.page as usize);
        Some(
            marker
                .with_animation(id, slide, move |el, t| el.left(px(from + (to - from) * t)))
                .into_any_element(),
        )
    }

    fn window_button(
        &self,
        i: usize,
        glyph: &'static str,
        label: &'static str,
        cx: &Context<Self>,
        f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        let settings = i == 0;
        let close = i == 3;
        let current = settings && self.page == Page::Settings && !self.profile_menu;
        div()
            .id(("window", i))
            .w(px(WINDOW_TARGET))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .font_family(ICON_FONT)
            .text_size(px(if settings { GEAR_GLYPH } else { WINDOW_GLYPH }))
            .text_color(if current { p.ink } else { p.muted })
            .when(current, |b| b.bg(p.fill))
            .hover(move |s| {
                if close {
                    s.bg(p.accent).text_color(gpui::white())
                } else {
                    s.bg(p.fill).text_color(p.ink)
                }
            })
            .active(move |s| if close { s.bg(p.accent_hover) } else { s.bg(p.fill_hover) })
            .role(gpui::Role::Button)
            .aria_label(label)
            .on_click(cx.listener(move |s, _, w, cx| {
                f(s, w, cx);
                cx.notify();
            }))
            .child(glyph)
    }

    /// Only what the user must know right now. A connected, idle mouse shows nothing.
    fn connection(&self, cx: &Context<Self>) -> Option<gpui::AnyElement> {
        let p = self.palette;
        if self.preview {
            Some(hint(p, tr(PREVIEW)).into_any_element())
        } else if self.live.battery.is_none() {
            Some(match self.system.and_then(|s| s.hung) {
                Some(hung) => quiet(cx, "hung-state", hung.title(), |s, w, cx| s.navigate(Page::Diagnostics, w, cx))
                    .text_color(p.low)
                    .into_any_element(),
                None => hint(p, tr(NO_MOUSE)).into_any_element(),
            })
        } else {
            None
        }
    }

    pub(super) fn header(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let battery = self.display_battery().map_or_else(String::new, |b| format!("{}%", b.percent));
        row()
            .h(px(HEADER))
            .w_full()
            .gap_0()
            .flex_shrink_0()
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_row()
                    .h_full()
                    .flex_shrink_0()
                    .children(self.tab_marker())
                    .children(TABS.iter().copied().enumerate().map(|(i, page)| self.tab(i, page, cx))),
            )
            .child(div().flex_1().h_full().on_mouse_down(MouseButton::Left, |e, w, _| {
                if e.click_count == 2 {
                    w.zoom_window();
                } else {
                    w.start_window_move();
                }
            }))
            .child(
                row()
                    .gap(px(4.))
                    .pr(px(UNIT))
                    .children(self.connection(cx))
                    .child(
                        quiet(cx, "profiles", self.loaded.clone().unwrap_or_else(|| tr("Profiles").into()), |s, _, _| {
                            s.profile_menu = !s.profile_menu;
                        })
                        .px(px(10.))
                        .max_w(px(PROFILE_WIDTH))
                        .text_color(p.ink)
                        .when(self.profile_menu, |b| b.bg(p.fill)),
                    )
                    .when(!battery.is_empty(), |r| {
                        r.child(
                            quiet(cx, "battery", battery, |s, w, cx| {
                                s.profile_menu = false;
                                s.navigate(Page::Battery, w, cx);
                            })
                            .px(px(10.))
                            .text_color(p.ink)
                            .font_family(NUMERAL),
                        )
                    }),
            )
            .child(self.window_button(0, "\u{e713}", tr("Settings"), cx, |s, w, cx| {
                s.profile_menu = false;
                s.navigate(Page::Settings, w, cx);
            }))
            .child(self.window_button(1, "\u{e921}", tr("Minimize"), cx, |_, w, _| w.minimize_window()))
            .child(self.window_button(2, "\u{e922}", tr("Maximize"), cx, |_, w, _| w.zoom_window()))
            .child(self.window_button(3, "\u{e8bb}", tr("Close"), cx, |s, _, _| {
                if !s.tray.as_ref().is_some_and(|t| t.hide()) {
                    s.quit();
                }
            }))
    }
}
