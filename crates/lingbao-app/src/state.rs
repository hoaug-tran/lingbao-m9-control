// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_i18n::{tr, trf};
use lingbao_protocol::{self as protocol, Action, DeviceConfig, KeyMap, MacroEvent};
use serde::{Deserialize, Serialize};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Buttons,
    Performance,
    Macros,
    Battery,
    Diagnostics,
    Settings,
}
impl Page {
    pub const ALL: [Self; 6] = [Self::Buttons, Self::Performance, Self::Macros, Self::Battery, Self::Diagnostics, Self::Settings];
    pub fn title(self) -> &'static str {
        match self {
            Self::Buttons => tr("Buttons"),
            Self::Performance => tr("Sensor"),
            Self::Macros => tr("Macro"),
            Self::Battery => tr("Battery"),
            Self::Diagnostics => tr("Checks"),
            Self::Settings => tr("Settings"),
        }
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub use lingbao_core::Sequence;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub config: DeviceConfig,
    pub keys: KeyMap,
    pub sequences: Vec<Sequence>,
    #[serde(default)]
    pub unknown_keys: KeyMap,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            config: DeviceConfig::captured(),
            keys: protocol::DEFAULT_KEYS,
            sequences: Vec::new(),
            unknown_keys: [None; protocol::BUTTON_COUNT],
        }
    }
}

pub const MAX_SEQUENCES: usize = u8::MAX as usize;
pub const FAST_DRAIN_PER_HOUR: f64 = 10.0;
impl Profile {
    pub fn validate(&self) -> Result<(), String> {
        self.config.validate().map_err(|e| e.to_string())?;
        if self.sequences.len() > MAX_SEQUENCES {
            return Err(trf!("The library is over its limit of {} macros.", MAX_SEQUENCES));
        }
        for (index, seq) in self.sequences.iter().enumerate() {
            if !lingbao_core::valid_name(&seq.name) || self.sequences[..index].iter().any(|s| s.name.eq_ignore_ascii_case(&seq.name)) {
                return Err(tr("The macro name is not valid or is already in the profile.").into());
            }
            if seq.events.len() > protocol::MAX_EVENTS {
                return Err(trf!("Macro {} needs between 1 and {} steps.", seq.name, protocol::MAX_EVENTS));
            }
            for event in &seq.events {
                event.validate().map_err(|e| e.to_string())?;
            }
        }
        for (i, action) in self.keys.iter().enumerate() {
            let Some(action) = action else { continue };
            action.validate().map_err(|e| e.to_string())?;
            if let Action::Macro { slot, .. } | Action::Repeat { slot, .. } = action {
                if *slot == u8::MAX {
                    let previous = self.unknown_keys[i].ok_or(tr("A macro from the old app is missing."))?;
                    if !matches!(previous, Action::Macro { .. } | Action::Repeat { .. }) {
                        return Err(tr("The macro from the old app has the wrong format.").into());
                    }
                    previous.validate().map_err(|e| e.to_string())?;
                    continue;
                }
                if usize::from(*slot) >= self.sequences.len() {
                    return Err(tr("A button points to a macro that is not in the library.").into());
                }
            }
        }
        Ok(())
    }

    pub fn write_plan(&self) -> Result<(lingbao_device::ConfigChange, Vec<Sequence>), String> {
        self.validate()?;
        let mut keys = self.keys;
        let mut assigned = Vec::<usize>::new();
        let mut unknown = None;
        for (i, key) in keys.iter_mut().enumerate() {
            if let Some(Action::Macro { slot, .. } | Action::Repeat { slot, .. }) = key {
                if *slot == u8::MAX {
                    *key = self.unknown_keys[i];
                    unknown = Some(i);
                    continue;
                }
                let index = usize::from(*slot);
                let compact = assigned.iter().position(|v| *v == index).unwrap_or_else(|| {
                    assigned.push(index);
                    assigned.len() - 1
                });
                *slot = compact as u8;
            }
        }
        if !assigned.is_empty()
            && let Some(i) = unknown
        {
            return Err(trf!(
                "{} still runs a macro from the old app. Assign it again, then save.",
                tr(crate::strings::BUTTON_TITLES[i])
            ));
        }
        let uploaded: Vec<_> = assigned.iter().map(|&i| self.sequences[i].clone()).collect();
        let macros = uploaded.iter().map(|s| s.events.clone()).collect();
        Ok((
            lingbao_device::ConfigChange {
                config: self.config,
                keys,
                macros,
            },
            uploaded,
        ))
    }
    pub fn same_output(&self, other: &Self) -> bool {
        match (self.write_plan(), other.write_plan()) {
            (Ok((a, _)), Ok((b, _))) => a == b,
            _ => self.config == other.config && self.keys == other.keys && self.sequences == other.sequences,
        }
    }
    pub fn from_mouse(config: DeviceConfig, keys: KeyMap, library: &lingbao_core::MacroLibrary) -> Self {
        let mut p = Self {
            config,
            keys,
            sequences: library.sequences.clone(),
            unknown_keys: [None; protocol::BUTTON_COUNT],
        };
        for (i, key) in p.keys.iter_mut().enumerate() {
            if let Some(Action::Macro { slot, .. } | Action::Repeat { slot, .. }) = key {
                if let Some(index) = library
                    .uploaded
                    .get(usize::from(*slot))
                    .and_then(|seq| p.sequences.iter().position(|s| s.name.eq_ignore_ascii_case(&seq.name)))
                {
                    *slot = index as u8;
                } else {
                    p.unknown_keys[i] = keys[i];
                    *slot = u8::MAX;
                }
            }
        }
        p
    }
    pub fn revert_to(&mut self, base: &Self, library: &mut lingbao_core::MacroLibrary, wire_keys: KeyMap) -> Result<(), lingbao_core::StoreError> {
        let mut restored = base.clone();
        let mut next = library.clone();
        next.sequences = self.sequences.clone();
        let mut mapping = Vec::new();
        for seq in &restored.sequences {
            mapping.push(next.merge(seq)? as u8);
        }
        for key in restored.keys.iter_mut().flatten() {
            if let Action::Macro { slot, .. } | Action::Repeat { slot, .. } = key
                && *slot != u8::MAX
            {
                *slot = mapping[usize::from(*slot)];
            }
        }
        restored.sequences = next.sequences.clone();
        for (i, key) in restored.keys.iter().enumerate() {
            if let Some(Action::Macro { slot: local, .. } | Action::Repeat { slot: local, .. }) = key
                && let Some(Action::Macro { slot: wire, .. } | Action::Repeat { slot: wire, .. }) = wire_keys[i]
                && let Some(saved) = next.uploaded.get_mut(usize::from(wire))
                && let Some(sequence) = restored.sequences.get(usize::from(*local))
                && saved.events == sequence.events
            {
                saved.name = sequence.name.clone();
            }
        }
        *self = restored;
        *library = next;
        Ok(())
    }
    pub fn remove_sequence(&mut self, index: usize) -> DeletedMacro {
        let deleted = DeletedMacro {
            sequence: self.sequences.remove(index),
            keys: self
                .keys
                .map(|key| key.filter(|k| matches!(k,Action::Macro{slot,..}|Action::Repeat{slot,..} if usize::from(*slot)==index))),
        };
        for (i, key) in self.keys.iter_mut().enumerate() {
            if let Some(Action::Macro { slot, .. } | Action::Repeat { slot, .. }) = key {
                match usize::from(*slot).cmp(&index) {
                    std::cmp::Ordering::Equal => *key = protocol::DEFAULT_KEYS[i],
                    std::cmp::Ordering::Greater if *slot != u8::MAX => *slot -= 1,
                    _ => {}
                }
            }
        }
        deleted
    }
    pub fn restore_sequence(&mut self, deleted: DeletedMacro) -> Result<usize, lingbao_core::StoreError> {
        let mut library = lingbao_core::MacroLibrary {
            sequences: self.sequences.clone(),
            uploaded: Vec::new(),
            upload_pending: false,
        };
        let index = library.merge(&deleted.sequence)?;
        self.sequences = library.sequences;
        for (i, key) in deleted.keys.into_iter().enumerate() {
            if self.keys[i] == protocol::DEFAULT_KEYS[i]
                && let Some(mut key) = key
            {
                if let Action::Macro { slot, .. } | Action::Repeat { slot, .. } = &mut key {
                    *slot = index as u8;
                }
                self.keys[i] = Some(key);
            }
        }
        Ok(index)
    }
}

// Validate imported content before the store can publish its file.
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct CheckedProfile(#[serde(deserialize_with = "validated")] pub Profile);

fn validated<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Profile, D::Error> {
    let profile = Profile::deserialize(de)?;
    profile.validate().map_err(serde::de::Error::custom)?;
    Ok(profile)
}

pub struct DeletedMacro {
    pub sequence: Sequence,
    pub keys: KeyMap,
}

#[derive(Default)]
pub struct Recorder {
    pub active: bool,
    pub selected: usize,
    pub last: Option<Instant>,
    pub started: Option<Instant>,
    pub held: Vec<MacroEvent>,
}

#[derive(Default)]
pub struct Tester {
    pub clicks: u32,
    pub rapid: u32,
    pub previous: Option<(gpui::MouseButton, Instant)>,
    pub interval: Option<u128>,
    pub upward: u32,
    pub downward: u32,
    pub hz: Option<u32>,
    pub presses: [u32; 5],
    pub doubles: [u32; 5],
    pub holds_ms: [u128; 5],
    pub releases: [u32; 5],
    pub down_at: [Option<Instant>; 5],
    pub last_down: [Option<Instant>; 5],
    pub pressed: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Dpi(usize),
    StageColor(usize),
    FireInterval,
    FireCount,
    Repeat(usize),
    BlockPress(usize),
    BlockHold(usize),
    Low,
    Full,
}

pub fn color_text([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}
pub fn parse_color(input: &str) -> Option<[u8; 3]> {
    let raw = input.strip_prefix('#').unwrap_or(input);
    if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(raw, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_dangling_references_before_import() {
        let mut p = Profile::default();
        p.keys[2] = Some(Action::Macro { slot: 0, mode: 0 });
        assert!(serde_json::from_str::<CheckedProfile>(&serde_json::to_string(&p).unwrap()).is_err());
        assert_eq!(parse_color("#aA009f"), Some([170, 0, 159]));
        for bad in ["1", "+00aff", "aaéeff", "FFF1234"] {
            assert_eq!(parse_color(bad), None)
        }
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;
    fn seq(name: &str, key: u8) -> Sequence {
        let e = MacroEvent {
            delay_ms: 10,
            kind: protocol::MACRO_KEYBOARD,
            down: true,
            button: key,
        };
        Sequence {
            name: name.into(),
            events: vec![e, MacroEvent { down: false, ..e }],
        }
    }
    #[test]
    fn revert_keeps_edited_library_copy_and_restores_restart_mapping() {
        let original = seq("A", 4);
        let mut baseline = Profile {
            sequences: vec![original.clone()],
            ..Default::default()
        };
        baseline.keys[1] = Some(Action::Macro { slot: 0, mode: 1 });
        let mut draft = baseline.clone();
        draft.sequences[0].events[0].button = 5;
        draft.sequences[0].events[1].button = 5;
        let mut library = lingbao_core::MacroLibrary {
            sequences: draft.sequences.clone(),
            uploaded: vec![original],
            ..Default::default()
        };
        draft.revert_to(&baseline, &mut library, baseline.keys).unwrap();
        assert!(draft.same_output(&baseline));
        assert_eq!(draft.sequences.len(), 2);
        assert_eq!(draft.sequences[0].events[0].button, 5);
        assert_eq!(library.uploaded[0].name, "A (2)");
        let restarted = Profile::from_mouse(baseline.config, baseline.keys, &library);
        assert!(restarted.same_output(&baseline));
    }
    #[test]
    fn undo_keeps_later_changes_and_recovers_assigned_macro() {
        let mut p = Profile {
            sequences: vec![seq("A", 4), seq("B", 5)],
            ..Default::default()
        };
        p.keys[1] = Some(Action::Macro { slot: 0, mode: 2 });
        p.keys[3] = Some(Action::Repeat { slot: 0, count: 4 });
        let deleted = p.remove_sequence(0);
        p.config.stages[0].x = Some(450);
        p.sequences.push(seq("A", 7));
        p.keys[1] = Some(Action::Media(0xe9));
        let restored = p.restore_sequence(deleted).unwrap();
        assert_eq!(p.sequences[restored].name, "A (2)");
        assert_eq!(p.sequences.len(), 3);
        assert_eq!(p.config.stages[0].x, Some(450));
        assert_eq!(p.keys[1], Some(Action::Media(0xe9)));
        assert_eq!(
            p.keys[3],
            Some(Action::Repeat {
                slot: restored as u8,
                count: 4
            })
        );
    }
    #[test]
    fn compaction_restart_unknown_guard_and_dirty_baseline() {
        let mut p = Profile {
            sequences: vec![seq("A", 4), seq("B", 5), seq("C", 6)],
            ..Default::default()
        };
        p.keys[1] = Some(Action::Macro { slot: 2, mode: 1 });
        p.keys[3] = Some(Action::Repeat { slot: 0, count: 3 });
        p.keys[4] = Some(Action::Macro { slot: 2, mode: 2 });
        let (plan, uploaded) = p.write_plan().unwrap();
        assert_eq!(uploaded, vec![p.sequences[2].clone(), p.sequences[0].clone()]);
        assert_eq!(plan.keys[1], Some(Action::Macro { slot: 0, mode: 1 }));
        assert_eq!(plan.keys[3], Some(Action::Repeat { slot: 1, count: 3 }));
        assert_eq!(plan.keys[4], Some(Action::Macro { slot: 0, mode: 2 }));
        let library = lingbao_core::MacroLibrary {
            sequences: p.sequences.clone(),
            uploaded,
            upload_pending: false,
        };
        let restored = Profile::from_mouse(plan.config, plan.keys, &library);
        assert_eq!(restored.keys, p.keys);
        assert!(restored.same_output(&p));
        let baseline = p.clone();
        p.sequences.push(seq("Unassigned", 7));
        assert!(p.same_output(&baseline));
        p.config.stages[0].x = Some(450);
        assert!(!p.same_output(&baseline));
        let baseline = p.clone();
        assert!(p.same_output(&baseline));
        let mut keys = protocol::DEFAULT_KEYS;
        keys[3] = Some(Action::Macro { slot: 9, mode: 2 });
        let mut unknown = Profile::from_mouse(DeviceConfig::captured(), keys, &library);
        unknown.config.stages[0].x = Some(450);
        let (plan, _) = unknown.write_plan().unwrap();
        assert_eq!(plan.keys[3], keys[3]);
        assert!(plan.macros.is_empty());
        unknown.keys[4] = Some(Action::Macro { slot: 0, mode: 0 });
        assert_eq!(
            unknown.write_plan().unwrap_err(),
            "Back button still runs a macro from the old app. Assign it again, then save."
        );
    }
}
