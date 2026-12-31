// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_i18n::{tr, trf};

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub receiver: Option<bool>,
    pub wired: bool,
    pub linked: bool,
    pub vendor_running: Option<bool>,
    pub suspend_ac: Option<bool>,
    pub suspend_dc: Option<bool>,
    pub hub: Option<bool>,
    pub drops: usize,
    pub fast_drain: bool,
    pub stalled_charge: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    pub title: String,
    pub advice: String,
    /// The fix is in the Windows power settings.
    pub power_settings: bool,
}

pub fn diagnose(snapshot: &Snapshot) -> Vec<Finding> {
    use Severity::*;
    let mut findings = Vec::new();
    let mut add = |severity, title: &str, advice: &str| {
        findings.push(Finding {
            severity,
            title: title.into(),
            advice: advice.into(),
            power_settings: false,
        });
    };
    match (snapshot.wired, snapshot.linked, snapshot.receiver) {
        (true, true, _) => add(
            Info,
            tr("The mouse is wired"),
            tr("Unplug the cable and switch to 2.4 GHz to check the wireless link."),
        ),
        (true, false, _) => add(
            Critical,
            tr("Cable connected, but the mouse is not responding"),
            tr("Try another data cable and plug it straight into the PC."),
        ),
        (false, true, _) => add(
            Info,
            tr("Connected over 2.4 GHz"),
            tr("Keep the receiver near the mouse, away from obstacles and interference."),
        ),
        (false, false, Some(true)) => add(
            Critical,
            tr("The 2.4 GHz receiver cannot see the mouse"),
            tr(
                "Switch to 2.4 GHz, click to wake the mouse and bring it closer to the receiver. If it still will not connect, plug in the cable and check the battery.",
            ),
        ),
        (false, false, Some(false)) => add(
            Critical,
            tr("2.4 GHz receiver not found"),
            tr("Plug the receiver straight into another USB port, or use the cable."),
        ),
        (false, false, None) => add(
            Critical,
            tr("Connection unknown"),
            tr("Check the USB port and close other apps that use the mouse."),
        ),
    }
    if snapshot.wired {
        match snapshot.receiver {
            Some(true) => add(
                Info,
                tr("The 2.4 GHz receiver is plugged in"),
                tr("The wireless link cannot be checked while the cable is in use."),
            ),
            Some(false) => add(
                Info,
                tr("The 2.4 GHz receiver is not plugged in"),
                tr("Plug in the receiver when you want to go wireless."),
            ),
            None => add(
                Warning,
                tr("Receiver status unknown"),
                tr("Try unplugging the receiver and plugging it in again."),
            ),
        }
    }
    if snapshot.drops != 0 {
        add(
            Warning,
            &trf!("Disconnections recorded: {}", snapshot.drops),
            tr("Compare the times and battery levels in the log. Try each battery, check the contacts and compare with the cable."),
        );
    }
    if snapshot.stalled_charge {
        add(
            Warning,
            tr("The battery charges slowly or not at all"),
            tr("Turn the mouse off, refit the battery and check the contacts. Try another cable or battery to compare."),
        );
    }
    if snapshot.fast_drain {
        add(
            Warning,
            tr("The battery is draining fast"),
            tr("Lower the polling rate, turn on sleep, then watch the same battery."),
        );
    }
    match snapshot.vendor_running {
        Some(true) => add(
            Warning,
            tr("The LingBao app is running"),
            tr("Quit LingBao, including its tray icon, before saving to the mouse."),
        ),
        Some(false) => add(Info, tr("The LingBao app is closed"), tr("Use only one app to configure the mouse.")),
        None => add(
            Warning,
            tr("Could not check for the LingBao app"),
            tr("Close the vendor app and try again before saving."),
        ),
    }
    if snapshot.receiver == Some(true) {
        match snapshot.hub {
            Some(true) => add(
                Warning,
                tr("The receiver is on a USB hub"),
                tr("This can cause stutter. Plug it straight into the PC, close to the mouse"),
            ),
            Some(false) => add(
                Info,
                tr("The receiver is plugged straight into the PC"),
                tr("If the mouse still stutters, try another USB port."),
            ),
            None => add(
                Info,
                tr("USB path unknown"),
                tr("If you use a USB hub, try plugging the receiver straight into the PC."),
            ),
        }
    }
    let power_title = match (snapshot.suspend_ac, snapshot.suspend_dc) {
        (Some(true), Some(false)) => tr("Windows cuts power to USB when plugged in"),
        (Some(false), Some(true)) => tr("Windows cuts power to USB on battery"),
        _ => tr("Windows cuts power to USB"),
    };
    if snapshot.suspend_ac == Some(true) || snapshot.suspend_dc == Some(true) {
        add(Warning, power_title, tr("Turn off USB selective suspend in the power settings."));
        if let Some(finding) = findings.last_mut() {
            finding.power_settings = true;
        }
    }
    findings
}
