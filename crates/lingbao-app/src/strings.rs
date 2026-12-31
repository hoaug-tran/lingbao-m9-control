// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_i18n::{tr, trf};
use lingbao_protocol::ChargeState;

pub const APP_TITLE: &str = "LingBao Control";
pub const PREVIEW: &str = "Demo";
pub const SAVING: &str = "Saving";
pub const SAVED: &str = "Saved to the mouse";
pub const NO_MOUSE: &str = "No mouse found";
pub const OFFLINE_DRAFT: &str = "No mouse found. Your changes are kept.";
pub const MACRO_OLD: &str = "Macro from the old app";
pub const LIBRARY_FULL: &str = "The macro library is full.";
pub const UNKNOWN: &str = "Unknown";
pub const DISCONNECTED: &str = "Disconnected";
/// Codes in the event log. They stay the same in every language.
pub const LOG_LOST: &str = "lost";
pub const LOG_LINKED: &str = "linked";
pub const BUTTONS: [&str; 6] = ["Left", "Right", "Wheel", "Back", "Forward", "Bottom button"];
pub const BUTTON_TITLES: [&str; 6] = ["Left button", "Right button", "Wheel button", "Back button", "Forward button", "Bottom button"];
pub const MEDIA: [&str; 18] = [
    "Media player",
    "Play / pause",
    "Stop playback",
    "Previous track",
    "Next track",
    "Volume down",
    "Volume up",
    "Mute",
    "Home page",
    "Reload",
    "Stop loading",
    "Previous page",
    "Next page",
    "Favorites",
    "Search",
    "My computer",
    "Calculator",
    "Mail",
];
pub const OFFICE: [&str; 11] = [
    "Open",
    "New",
    "Undo",
    "Save",
    "Copy",
    "Cut",
    "Paste",
    "Find",
    "Select all",
    "Minimize",
    "Maximize",
];
pub const MODIFIERS: [&str; 4] = ["Ctrl", "Shift", "Alt", "Win"];

pub fn charge(state: ChargeState) -> &'static str {
    match state {
        ChargeState::Idle => tr("On battery"),
        ChargeState::Charging => tr("Charging"),
        ChargeState::Full => tr("Fully charged"),
        ChargeState::Unknown(_) => tr("Charging status unknown"),
    }
}

pub fn time(at: u64) -> String {
    i64::try_from(at)
        .ok()
        .and_then(|secs| chrono::DateTime::from_timestamp(secs, 0))
        .map(|t| t.with_timezone(&chrono::Local).format(tr("%H:%M, %d %b")).to_string())
        .unwrap_or_else(|| tr(UNKNOWN).into())
}

pub fn duration(minutes: u64) -> String {
    match minutes {
        0 => tr("Under 1 min").into(),
        1..60 => trf!("{} min", minutes),
        _ if minutes.is_multiple_of(60) => trf!("{} h", minutes / 60),
        _ => trf!("{} h {} min", minutes / 60, minutes % 60),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn visible_source_strings_have_no_banned_characters() {
        fn scan(dir: &std::path::Path) {
            for file in std::fs::read_dir(dir).unwrap() {
                let path = file.unwrap().path();
                if path.is_dir() {
                    scan(&path);
                } else if path.extension().is_some_and(|s| s == "rs") {
                    let source = std::fs::read_to_string(&path).unwrap();
                    for literal in source.split('"').skip(1).step_by(2) {
                        assert!(
                            !literal
                                .chars()
                                .any(|c| ['\u{b7}', '\u{2014}', '\u{2013}', '\u{2192}', '\u{2026}', '\u{2022}'].contains(&c)),
                            "{}: {literal}",
                            path.display()
                        );
                    }
                }
            }
        }
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        scan(&crate_dir.join("src"));
        for name in ["lingbao-protocol", "lingbao-device", "lingbao-core"] {
            scan(&crate_dir.join("..").join(name).join("src"));
        }
    }
}
