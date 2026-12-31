// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use lingbao_core::{Finding, Severity, Snapshot, Verdict, cell_test, diagnose, estimate};
use lingbao_device::LinkKind;
use std::time::Instant;

const RAPID_CLICK_MS: u128 = 50;
fn button_index(button: MouseButton) -> usize {
    match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::Navigate(NavigationDirection::Back) => 3,
        MouseButton::Navigate(NavigationDirection::Forward) => 4,
    }
}
impl Tester {
    pub(super) fn press(&mut self, button: MouseButton) {
        self.click(button, Instant::now());
    }
    fn click(&mut self, button: MouseButton, at: Instant) {
        let i = button_index(button);
        self.pressed = Some(i);
        self.clicks = self.clicks.saturating_add(1);
        self.presses[i] = self.presses[i].saturating_add(1);
        self.interval = self.last_down[i].replace(at).map(|previous| at.saturating_duration_since(previous).as_millis());
        if self.interval.is_some_and(|ms| ms < RAPID_CLICK_MS) {
            self.rapid = self.rapid.saturating_add(1);
            self.doubles[i] = self.doubles[i].saturating_add(1);
        }
        self.down_at[i] = Some(at);
        self.previous = Some((button, at));
    }
    pub(super) fn release(&mut self, button: MouseButton) {
        let i = button_index(button);
        if let Some(at) = self.down_at[i].take() {
            self.holds_ms[i] = self.holds_ms[i].saturating_add(at.elapsed().as_millis());
            self.releases[i] = self.releases[i].saturating_add(1);
        }
        self.pressed = None;
    }
    pub(super) fn scroll(&mut self, delta: ScrollDelta) {
        let y = delta.pixel_delta(px(BODY)).y;
        if y > px(0.) {
            self.upward = self.upward.saturating_add(1);
        } else if y < px(0.) {
            self.downward = self.downward.saturating_add(1);
        }
    }
    fn last_click(&self) -> String {
        self.previous
            .map_or_else(|| tr("none").into(), |(button, _)| tr(BUTTONS[button_index(button)]).to_owned())
    }
}
const MAX_DROPS_SHOWN: usize = 20;

struct Lost {
    at: u64,
    seconds: Option<u64>,
}
/// Reads the log newest first and pairs each lost connection with the next one that came back.
fn lost_connections<'a>(lines: impl Iterator<Item = &'a String>) -> Vec<Lost> {
    let mut back = None;
    let mut out = Vec::new();
    for line in lines {
        let Some((at, event)) = line.split_once('\t').and_then(|(at, event)| Some((at.parse::<u64>().ok()?, event))) else {
            continue;
        };
        let is = |code| event.strip_prefix(code).is_some_and(|rest| rest.starts_with([',', ' ']));
        if is(LOG_LINKED) {
            back = Some(at);
        // Logs written by older builds start with the Vietnamese label.
        } else if is(LOG_LOST) || is(DISCONNECTED) {
            out.push(Lost {
                at,
                seconds: back.take().map(|back: u64| back.saturating_sub(at)),
            });
        }
    }
    out
}
fn time_away(lost: &Lost) -> String {
    match lost.seconds {
        None => tr("duration unknown").into(),
        Some(s) if s < 60 => trf!("{} s", s),
        Some(s) => duration(s / 60),
    }
}
fn today(at: u64) -> bool {
    i64::try_from(at)
        .ok()
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .is_some_and(|t| t.with_timezone(&chrono::Local).date_naive() == chrono::Local::now().date_naive())
}
impl Control {
    fn lost_today(&self) -> Vec<Lost> {
        lost_connections(self.recent.iter()).into_iter().filter(|l| today(l.at)).collect()
    }
    fn findings(&self) -> Vec<Finding> {
        let system = self.system.unwrap_or_default();
        let mut findings: Vec<_> = diagnose(&Snapshot {
            receiver: Some(self.live.receiver_present),
            wired: self.live.kind == Some(LinkKind::Wired),
            linked: self.live.battery.is_some(),
            vendor_running: if self.preview {
                Some(false)
            } else if self.live.vendor_running {
                Some(true)
            } else {
                system.vendor_running
            },
            suspend_ac: system.suspend_ac,
            suspend_dc: system.suspend_dc,
            hub: system.hub,
            drops: self.lost_today().len(),
            fast_drain: estimate(&self.history).is_some_and(|r| r.percent_per_hour <= -FAST_DRAIN_PER_HOUR),
            stalled_charge: cell_test(&self.history, &self.settings.cell).verdict == Verdict::CheckContacts,
        })
        .into_iter()
        .filter(|f| f.severity != Severity::Info)
        .collect();
        if self.live.battery.is_none()
            && let Some(hung) = system.hung
        {
            // diagnose starts with connection status; replace its generic missing-mouse finding.
            let issue = Finding {
                severity: Severity::Warning,
                title: hung.title().into(),
                advice: hung.advice().into(),
                power_settings: false,
            };
            if let Some(connection) = findings.first_mut() {
                *connection = issue;
            } else {
                findings.push(issue);
            }
        }
        findings
    }
    fn rates(&self) -> String {
        let configured = self.live.config.and_then(|c| match self.live.kind? {
            LinkKind::Wired => c.wired_hz,
            LinkKind::Wireless => c.wireless_hz,
        });
        configured.map_or_else(|| tr("Polling rate not read yet").into(), |v| trf!("Set to {} Hz", v))
    }
    fn copy_report(&mut self, cx: &mut Context<Self>) {
        let mode = if self.preview { tr(PREVIEW) } else { self.link_name() };
        let mut lines = vec![
            format!("{APP_TITLE} {}, M9 Pro Max, {mode}", env!("CARGO_PKG_VERSION")),
            chrono::Local::now().format("%d/%m/%Y %H:%M:%S %:z").to_string(),
            self.rates(),
        ];
        if let Some(last) = &self.last {
            lines.push(trf!(
                "Last reading: {}, {}%, {}",
                time(last.at),
                self.history.charge_trust(last).percent(last.percent),
                charge(last.state)
            ));
        }
        if let Some(error) = &self.live.error {
            lines.push(error.clone());
        }
        for issue in self.findings() {
            lines.push(format!("{}: {}", issue.title, issue.advice));
        }
        let t = &self.tester;
        lines.push(trf!(
            "{} clicks, {} under {} ms, last {}, scrolled up {}, scrolled down {}",
            t.clicks,
            t.rapid,
            RAPID_CLICK_MS,
            t.last_click(),
            t.upward,
            t.downward
        ));
        for lost in lost_connections(self.recent.iter()) {
            lines.push(trf!("{}, disconnected, {}", time(lost.at), time_away(&lost)));
        }
        let text = lines.join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        if cx.read_from_clipboard().and_then(|item| item.text()) == Some(text) {
            self.info(tr("Report copied. Check the battery names before you share it."));
        } else {
            self.error(tr("Could not copy the report. Close the app that is using the clipboard and try again."));
        }
    }

    pub(super) fn diagnostics(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let t = &self.tester;
        let title = if t.clicks == 0 {
            tr("Try each button")
        } else if t.rapid == 0 {
            tr("No faulty double clicks so far")
        } else {
            tr("Faulty double clicks found, under 50 ms")
        };
        let cell = |text: String| div().flex_1().min_w_0().text_right().font_family(NUMERAL).child(text);
        let mut table = column().child(
            row().pb(px(6.)).children(
                [tr("Button"), tr("Clicks"), tr("Double-click faults"), tr("Average hold")]
                    .into_iter()
                    .enumerate()
                    .map(|(i, label)| hint(p, label).flex_1().min_w_0().when(i != 0, |v| v.text_right())),
            ),
        );
        for i in 0..5 {
            let hold = if t.releases[i] == 0 {
                String::new()
            } else {
                format!("{} ms", t.holds_ms[i] / u128::from(t.releases[i]))
            };
            table = table.child(
                row()
                    .min_h(px(36.))
                    .border_t_1()
                    .border_color(p.line)
                    .child(div().flex_1().min_w_0().child(tr(BUTTONS[i])))
                    .child(cell(t.presses[i].to_string()))
                    .child(cell(t.doubles[i].to_string()).when(t.doubles[i] > 0, |c| c.text_color(p.danger)))
                    .child(cell(hold)),
            );
        }
        let lost = self.lost_today();
        let count = lost.len();
        let mut checks = column()
            .child(setting(
                p,
                tr("Measured rate"),
                self.rates(),
                match t.hz {
                    Some(hz) => div()
                        .font_family(NUMERAL)
                        .text_size(px(TITLE))
                        .line_height(px(TITLE_LINE))
                        .child(format!("{hz} Hz")),
                    None => hint(p, tr("Keep moving the mouse to measure")),
                },
            ))
            .children(self.findings().into_iter().enumerate().map(|(i, issue)| {
                let control = if issue.power_settings {
                    div().child(button(cx, ("power", i), tr("Open settings"), |s, _, _| {
                        if let Err(e) = crate::platform::open("control.exe", Some("powercfg.cpl")) {
                            s.error(e);
                        }
                    }))
                } else {
                    div()
                };
                setting(p, issue.title, issue.advice, control)
            }))
            .child(setting(
                p,
                tr("Disconnections today"),
                "",
                if count == 0 {
                    div().child(tr("None"))
                } else {
                    div().child(button(
                        cx,
                        "show-drops",
                        if self.show_drops { tr("Hide").to_owned() } else { trf!("Show {}", count) },
                        |s, _, _| s.show_drops = !s.show_drops,
                    ))
                },
            ));
        if self.show_drops {
            checks = checks.child(column().pb(px(UNIT)).children(lost.iter().take(MAX_DROPS_SHOWN).map(|l| {
                row()
                    .justify_between()
                    .min_h(px(28.))
                    .child(hint(p, time(l.at)).font_family(NUMERAL))
                    .child(hint(p, time_away(l)))
            })));
        }
        column()
            .gap(px(PANEL_GAP))
            .child(row().justify_between().child(section(title)).when(t.clicks != 0, |r| {
                r.child(button(cx, "reset-test", tr("Start over"), |s, _, _| {
                    s.tester = Tester {
                        hz: s.tester.hz,
                        ..Default::default()
                    }
                }))
            }))
            .child(table)
            .child(checks)
            .child(
                row()
                    .child(button(cx, "refresh-checks", tr("Check again"), |s, _, cx| {
                        s.refresh();
                        s.read_system(cx);
                    }))
                    .child(button(cx, "copy-report", tr("Copy report"), |s, _, cx| s.copy_report(cx))),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn per_button_counts_do_not_interfere() {
        let mut t = Tester::default();
        let at = Instant::now();
        t.click(MouseButton::Left, at);
        t.click(MouseButton::Right, at + std::time::Duration::from_millis(10));
        t.click(MouseButton::Left, at + std::time::Duration::from_millis(30));
        assert_eq!(t.presses, [2, 1, 0, 0, 0]);
        assert_eq!(t.doubles, [1, 0, 0, 0, 0]);
        let log = ["900\tlinked usb, 80%", "860\tlost, 70%, A", "300\tlost, 60%, B"].map(String::from);
        let lost = lost_connections(log.iter());
        assert_eq!(lost.iter().map(|l| (l.at, l.seconds)).collect::<Vec<_>>(), [(860, Some(40)), (300, None)]);
    }
}
