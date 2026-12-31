// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{MAP_LIMIT, ProtocolError};
use serde::{Deserialize, Serialize};

pub const MOUSE_BUTTONS: [u8; 5] = [1, 2, 4, 8, 16];
pub const MEDIA_USAGES: [u16; 18] = [
    0x0183, 0x00cd, 0x00b7, 0x00b6, 0x00b5, 0x00ea, 0x00e9, 0x00e2, 0x0223, 0x0227, 0x0226, 0x0224, 0x0225, 0x022a, 0x0221, 0x0194, 0x0192, 0x018a,
];
pub const OFFICE_KEYS: [u8; 11] = [0x12, 0x11, 0x1d, 0x16, 0x06, 0x1b, 0x19, 0x09, 0x04, 0x2d, 0x2e];
pub const KEY_MODIFIERS: [u8; 5] = [0, 1, 2, 4, 8];
pub const BUTTON_COUNT: usize = 6;
pub type KeyMap = [Option<Action>; BUTTON_COUNT];
pub const DEFAULT_KEYS: KeyMap = [
    Some(Action::Mouse(1)),
    Some(Action::Mouse(2)),
    Some(Action::Mouse(4)),
    Some(Action::Mouse(8)),
    Some(Action::Mouse(16)),
    Some(Action::Dpi(3)),
];
const TRIPLE: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    Mouse(u8),
    Dpi(u8),
    Fire { ms: u8, count: u8 },
    Keyboard { modifier: u8, key: u8 },
    Office(u8),
    Media(u16),
    System(u8),
    Macro { slot: u8, mode: u8 },
    Repeat { slot: u8, count: u8 },
}

pub fn known_key(usage: u8) -> bool {
    matches!(usage, 0x04..=0x31 | 0x33..=0x63)
}

impl Action {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        let valid = match *self {
            Self::Mouse(mask) => MOUSE_BUTTONS.contains(&mask),
            Self::Dpi(n) => (1..=3).contains(&n),
            Self::Fire { ms, count } => ms != 0 && count != 0,
            Self::Keyboard { modifier, key } => modifier <= 0x0f && (known_key(key) || (key == 0 && modifier != 0)),
            Self::Office(key) => OFFICE_KEYS.contains(&key),
            Self::Media(usage) => MEDIA_USAGES.contains(&usage),
            Self::System(mask) => matches!(mask, 1 | 2 | 4),
            Self::Macro { mode, .. } => mode <= 3,
            Self::Repeat { count, .. } => count != 0,
        };
        if valid { Ok(()) } else { Err(ProtocolError::Invalid("button action")) }
    }

    pub fn decode(triple: [u8; TRIPLE]) -> Option<Self> {
        let action = match triple {
            [0x10, mask, 0] => Self::Mouse(mask),
            [0x13, n, 0] => Self::Dpi(n),
            [0x14, ms, count] => Self::Fire { ms, count },
            [0x20, 0x10, key] => Self::Office(key),
            [0x20, modifier, key] => Self::Keyboard { modifier, key },
            [0x30, lo, hi] => Self::Media(u16::from_le_bytes([lo, hi])),
            [0x40, n, 0] => Self::System(n),
            [0x70, slot, mode] => Self::Macro { slot, mode },
            [0x71, slot, count] => Self::Repeat { slot, count },
            _ => return None,
        };
        action.validate().ok().map(|_| action)
    }

    pub fn encode(self) -> Result<[u8; TRIPLE], ProtocolError> {
        self.validate()?;
        Ok(match self {
            Self::Mouse(mask) => [0x10, mask, 0],
            Self::Dpi(n) => [0x13, n, 0],
            Self::Fire { ms, count } => [0x14, ms, count],
            Self::Keyboard { modifier, key } => [0x20, modifier, key],
            Self::Office(key) => [0x20, 0x10, key],
            Self::Media(usage) => {
                let [lo, hi] = usage.to_le_bytes();
                [0x30, lo, hi]
            }
            Self::System(n) => [0x40, n, 0],
            Self::Macro { slot, mode } => [0x70, slot, mode],
            Self::Repeat { slot, count } => [0x71, slot, count],
        })
    }
}

fn slots(reference: &[u8], current: &[u8]) -> Result<[Option<usize>; BUTTON_COUNT], ProtocolError> {
    if reference.len() != current.len() || reference.is_empty() || reference.len() > MAP_LIMIT || !reference.len().is_multiple_of(TRIPLE) {
        return Err(ProtocolError::Length);
    }
    Ok(DEFAULT_KEYS.map(|default| {
        let bytes = default?.encode().ok()?;
        reference.as_chunks::<TRIPLE>().0.iter().position(|triple| *triple == bytes).map(|i| i * TRIPLE)
    }))
}

pub fn decode_keys(reference: &[u8], current: &[u8]) -> Result<KeyMap, ProtocolError> {
    Ok(slots(reference, current)?.map(|slot| {
        let index = slot?;
        Action::decode(current[index..index + TRIPLE].try_into().ok()?)
    }))
}

pub fn encode_keys(keys: &KeyMap, reference: &[u8], current: &mut [u8]) -> Result<(), ProtocolError> {
    if !keys.contains(&Some(Action::Mouse(1))) {
        return Err(ProtocolError::LeftClick);
    }
    let indexes = slots(reference, current)?;
    let mut edits = [None; BUTTON_COUNT];
    for ((key, slot), edit) in keys.iter().zip(indexes).zip(&mut edits) {
        if let Some(action) = key {
            let index = slot.ok_or(ProtocolError::Unsupported)?;
            let old = current[index..index + TRIPLE].try_into().map_err(|_| ProtocolError::Length)?;
            if Action::decode(old).is_none() {
                return Err(ProtocolError::Unsupported);
            }
            *edit = Some((index, action.encode()?));
        }
    }
    for (index, bytes) in edits.into_iter().flatten() {
        current[index..index + TRIPLE].copy_from_slice(&bytes);
    }
    Ok(())
}
