// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use lingbao_core::{cell_test, estimate};
use lingbao_i18n::Language;

/// What the battery saver sets.
const SAVER_SLEEP: u16 = 300;
const SAVER_HZ: u16 = 1000;

fn decimal(value: f64) -> String {
    let text = format!("{value:.1}");
    if lingbao_i18n::language() == Language::Vietnamese {
        text.replace('.', ",")
    } else {
        text
    }
}

impl Control {
    /// Battery picker under the mouse. Naming happens in the same spot.
    pub(super) fn cell_switcher(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        if let Some(rename) = self.cell_edit {
            return row()
                .child(text_field(cx, &self.cell_name))
                .child(primary(cx, "save-cell", tr("Done"), move |s, _, cx| s.edit_cell(rename, cx)))
                .child(quiet(cx, "cancel-cell", tr("Cancel"), |s, _, _| s.cell_edit = None));
        }
        let open = |id, label, rename: bool| {
            quiet(cx, id, label, move |s, w, cx| {
                s.cell_edit = Some(rename);
                let name = if rename { s.settings.cell.clone() } else { String::new() };
                s.cell_name.update(cx, |input, cx| {
                    input.set_value(name, w, cx);
                    input.focus(w, cx);
                });
            })
            .px(px(10.))
        };
        let cells = &self.settings.cells;
        let picker = if cells.len() < 2 {
            row().child(self.settings.cell.clone())
        } else {
            segment_track(cx).bg(p.stage_track).children(cells.iter().enumerate().map(|(i, name)| {
                let next = name.clone();
                segment(cx, ("cell", i), name.clone(), self.settings.cell == *name, move |s, _, _| {
                    s.change_settings(|v| v.cell = next.clone())
                })
            }))
        };
        row()
            .flex_wrap()
            .justify_between()
            .child(picker)
            .child(
                row()
                    .gap(px(4.))
                    .child(open("rename-cell-open", tr("Rename"), true))
                    .child(open("add-cell-open", tr("Add battery"), false)),
            )
    }

    pub(super) fn edit_cell(&mut self, rename: bool, cx: &Context<Self>) {
        let next = self.cell_name.read(cx).value().trim().to_owned();
        if !lingbao_core::valid_name(&next) {
            return self.error(lingbao_core::StoreError::Name);
        }
        if rename && next == self.settings.cell {
            self.cell_edit = None;
            return;
        }
        if self
            .settings
            .cells
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&next) && !(rename && *n == self.settings.cell))
        {
            return self.error(tr("That battery name is taken."));
        }
        let mut settings = self.settings.clone();
        if rename {
            let old = settings.cell.clone();
            let mut history = self.history.clone();
            history.rename_cell(&old, &next);
            if let Some(name) = settings.cells.iter_mut().find(|n| **n == old) {
                *name = next.clone();
            } else {
                settings.cells.push(next.clone());
            }
            if let Some(start) = settings.cell_tests.remove(&old) {
                settings.cell_tests.insert(next.clone(), start);
            }
            settings.cell = next;
            if let Err(e) = history.save(&self.dir) {
                return self.error(e);
            }
            match self.save_settings(settings) {
                Ok(()) => self.history = history,
                Err(e) => {
                    if let Err(rollback) = self.history.save(&self.dir) {
                        self.error(format!("{e} {rollback}"));
                    } else {
                        self.error(e);
                    }
                }
            }
        } else {
            settings.cells.push(next.clone());
            settings.cell = next;
            if let Err(e) = self.save_settings(settings) {
                self.error(e);
            }
        }
        self.cell_edit = None;
    }
    pub(super) fn battery(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let reading = self.display_battery();
        let percent = reading.map_or_else(|| "?".into(), |b| b.percent.to_string());
        let mut estimate_line = String::new();
        let mut state_line = reading.map_or(tr(NO_MOUSE), |b| charge(b.state)).to_owned();
        if let Some(rate) = estimate(&self.history) {
            if rate.percent_per_hour > 0. {
                state_line = trf!("Charging, full in about {}", duration((rate.hours_left * 60.).round() as u64));
            } else {
                let left = if rate.hours_left >= 48. {
                    trf!("{} days", (rate.hours_left / 24.).round() as u64)
                } else {
                    duration((rate.hours_left * 60.).round() as u64)
                };
                estimate_line = trf!("About {} left", left);
                state_line = trf!("On battery, using {}% per hour", decimal(rate.percent_per_hour.abs()));
            }
        }
        if let Some(raw) = self.last.as_ref().filter(|r| r.cell == self.settings.cell && reading.is_some()) {
            match self.history.charge_trust(raw) {
                lingbao_core::ChargeTrust::Previous(_) => {
                    estimate_line.clear();
                    state_line = tr("Charging. The mouse has no new reading yet, this is the level before plugging in.").into();
                }
                lingbao_core::ChargeTrust::InitialZero { seconds } => {
                    estimate_line.clear();
                    state_line = if seconds >= lingbao_core::ZERO_CHARGE_WARNING_SECS {
                        tr("The battery is not taking a charge. Refit it or try the other one.")
                    } else {
                        tr("Charging. The mouse can report 0% for up to 15 minutes after plugging in.")
                    }
                    .into();
                }
                lingbao_core::ChargeTrust::Trusted => {}
            }
        }
        let c = self.draft.config;
        let mut panel = column()
            .gap(px(PANEL_GAP))
            .child(
                row()
                    .items_end()
                    .gap(px(22.))
                    .child(
                        row()
                            .gap_0()
                            .items_end()
                            .child(
                                div()
                                    .font_family(NUMERAL)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(104.))
                                    .line_height(px(92.))
                                    .child(percent),
                            )
                            .child(div().font_family(NUMERAL).text_size(px(44.)).line_height(px(54.)).child("%")),
                    )
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .pb(px(4.))
                            .when(!estimate_line.is_empty(), |v| {
                                v.child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(18.)).child(estimate_line))
                            })
                            .child(hint(p, state_line)),
                    ),
            )
            .child(self.history_chart(cx))
            .child(
                column()
                    .child(setting(
                        p,
                        tr("Sleep when idle"),
                        if c.sleep_seconds == Some(0) {
                            tr("Off, so the battery drains even when idle")
                        } else {
                            ""
                        },
                        options(
                            cx,
                            "sleep",
                            &protocol::SLEEP_SECONDS,
                            c.sleep_seconds,
                            |s| match s {
                                0 => tr("Off").into(),
                                s if s == protocol::SLEEP_SECONDS[protocol::SLEEP_SECONDS.len() - 1] => trf!("{} min", s / 60),
                                s => (s / 60).to_string(),
                            },
                            |s, v| s.draft.config.sleep_seconds = Some(v),
                        ),
                    ))
                    .when(c.sleep_seconds == Some(0) || c.wireless_hz.is_some_and(|hz| hz > SAVER_HZ), |v| {
                        v.child(setting(
                            p,
                            tr("Save battery"),
                            trf!("Sleep after {} min, polling {} Hz", SAVER_SLEEP / 60, SAVER_HZ),
                            button(cx, "saver", tr("Apply"), |s, _, _| {
                                s.draft.config.sleep_seconds = Some(SAVER_SLEEP);
                                s.draft.config.wireless_hz = Some(SAVER_HZ);
                            }),
                        ))
                    })
                    .child(setting(
                        p,
                        tr("Battery health test"),
                        tr("Use it from full to empty to see how worn it is"),
                        button(
                            cx,
                            "cell-test",
                            if self.cell_panel { tr("Hide results") } else { tr("Start test") },
                            |s, _, _| {
                                let cell = s.settings.cell.clone();
                                if !s.cell_panel && !s.settings.cell_tests.contains_key(&cell) {
                                    s.change_settings(|v| {
                                        v.cell_tests.insert(cell, now());
                                    });
                                }
                                s.cell_panel = !s.cell_panel;
                            },
                        ),
                    )),
            );
        if self.cell_panel {
            let start = self.settings.cell_tests.get(&self.settings.cell).copied().unwrap_or(0);
            let history = self.history.since(start, &self.settings.cell);
            let test = cell_test(&history, &self.settings.cell);
            panel = panel.child(setting(
                p,
                trf!("Used {}% in {}", test.discharged, duration(test.discharging_secs / 60)),
                trf!("Charged {}% in {}", test.charged, duration(test.charging_secs / 60)),
                button(cx, "restart-cell-test", tr("Restart from now"), |s, _, _| {
                    let cell = s.settings.cell.clone();
                    s.change_settings(|v| {
                        v.cell_tests.insert(cell, now());
                    });
                }),
            ));
        }
        panel
    }
}
