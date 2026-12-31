// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use protocol::{Action, MEDIA_USAGES, MOUSE_BUTTONS, OFFICE_KEYS};

pub(super) const MOUSE: [&str; 5] = ["Left click", "Right click", "Middle click", "Back", "Forward"];
pub(super) const DPI: [(u8, &str); 3] = [(1, "DPI up"), (2, "DPI down"), (3, "Next DPI stage")];
pub(super) const SYSTEM: [(u8, &str); 3] = [(1, "Shut down"), (2, "Sleep"), (4, "Wake up")];
pub(super) const FIRE: &str = "Rapid fire";
pub(super) const REPEAT_MODE: usize = 4;
pub(super) const MODES: [(&str, &str); 5] = [
    ("Once", "One press plays the whole macro"),
    ("Loop while held", "Loops while held, finishes the last run on release"),
    ("Toggle", "Press to loop, press again to stop"),
    ("Stop on release", "Cuts off as soon as you let go"),
    ("Set count", "Stops after the count you set"),
];
const KEY_ROWS: &[(u8, &[&str])] = &[
    (
        0x04,
        &[
            "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
        ],
    ),
    (
        0x1e,
        &[
            "1",
            "2",
            "3",
            "4",
            "5",
            "6",
            "7",
            "8",
            "9",
            "0",
            "Enter",
            "Esc",
            "Backspace",
            "Tab",
            "Space",
            "-",
            "=",
            "[",
            "]",
            "Backslash",
        ],
    ),
    (
        0x33,
        &[
            ";",
            "'",
            "`",
            ",",
            ".",
            "/",
            "CapsLock",
            "F1",
            "F2",
            "F3",
            "F4",
            "F5",
            "F6",
            "F7",
            "F8",
            "F9",
            "F10",
            "F11",
            "F12",
            "PrintScreen",
            "ScrollLock",
            "Pause",
            "Insert",
            "Home",
            "PageUp",
            "Delete",
            "End",
            "PageDown",
            "Right",
            "Left",
            "Down",
            "Up",
            "NumLock",
            "NumDivide",
            "NumMultiply",
            "NumSubtract",
            "NumAdd",
            "NumEnter",
            "Num1",
            "Num2",
            "Num3",
            "Num4",
            "Num5",
            "Num6",
            "Num7",
            "Num8",
            "Num9",
            "Num0",
            "NumDecimal",
        ],
    ),
];
pub(super) fn keys() -> impl Iterator<Item = (u8, &'static str)> {
    KEY_ROWS.iter().flat_map(|&(start, labels)| (start..).zip(labels.iter().copied()))
}
pub(super) fn key_usage(key: &str) -> Option<u8> {
    let alias = match key {
        "escape" => "Esc",
        "space" => "Space",
        "backslash" => "Backslash",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        _ => key,
    };
    keys().find(|(_, name)| name.eq_ignore_ascii_case(alias)).map(|(code, _)| code)
}
pub(super) fn key_name(key: u8) -> &'static str {
    keys().find(|(code, _)| *code == key).map_or(tr(UNKNOWN), |(_, name)| name)
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Group {
    Mouse,
    Keyboard,
    Shortcut,
    Media,
    Macro,
}
pub(super) const GROUPS: [(Group, &str); 5] = [
    (Group::Mouse, "Mouse"),
    (Group::Keyboard, "Keyboard"),
    (Group::Shortcut, "Shortcuts"),
    (Group::Media, "Media"),
    (Group::Macro, "Macro"),
];
#[derive(Default)]
pub struct ButtonEditor {
    pub(super) group: Option<Group>,
    pub capture: bool,
    pub(super) modifier: u8,
}
pub(super) fn group_for(action: Action) -> Group {
    match action {
        Action::Mouse(_) | Action::Dpi(_) | Action::Fire { .. } => Group::Mouse,
        Action::Keyboard { modifier: 0, .. } => Group::Keyboard,
        Action::Keyboard { .. } | Action::Office(_) => Group::Shortcut,
        Action::System(_) | Action::Media(_) => Group::Media,
        _ => Group::Macro,
    }
}
fn label<T: PartialEq>(options: impl IntoIterator<Item = (T, &'static str)>, value: T) -> &'static str {
    options.into_iter().find(|(v, _)| *v == value).map_or_else(|| tr(UNKNOWN), |(_, name)| tr(name))
}
pub(super) fn mouse_name(mask: u8) -> &'static str {
    label(MOUSE_BUTTONS.into_iter().zip(MOUSE), mask)
}
pub(super) fn play_mode(action: Action) -> Option<usize> {
    match action {
        Action::Macro { mode, .. } => Some(usize::from(mode)),
        Action::Repeat { .. } => Some(REPEAT_MODE),
        _ => None,
    }
}
pub(super) fn short_name(name: &str) -> String {
    name.chars().take(24).collect()
}
pub(super) fn action_name(profile: &Profile, action: Option<Action>) -> String {
    match action {
        Some(Action::Mouse(mask)) => mouse_name(mask).into(),
        Some(Action::Dpi(n)) => label(DPI, n).into(),
        Some(Action::Fire { count, .. }) => trf!("{} clicks", count),
        Some(Action::Keyboard { modifier, key }) => {
            let mut parts = Vec::new();
            for (mask, name) in [(1, "Ctrl"), (2, "Shift"), (4, "Alt"), (8, "Win")] {
                if modifier & mask != 0 {
                    parts.push(name);
                }
            }
            if key != 0 {
                parts.push(key_name(key));
            }
            parts.join(" + ")
        }
        Some(Action::Office(key)) => label(OFFICE_KEYS.into_iter().zip(OFFICE), key).into(),
        Some(Action::Media(key)) => label(MEDIA_USAGES.into_iter().zip(MEDIA), key).into(),
        Some(Action::System(key)) => label(SYSTEM, key).into(),
        Some(Action::Macro { slot, .. } | Action::Repeat { slot, .. }) => profile
            .sequences
            .get(usize::from(slot))
            .map_or_else(|| tr(MACRO_OLD).into(), |s| s.name.clone()),
        None => tr(UNKNOWN).into(),
    }
}
