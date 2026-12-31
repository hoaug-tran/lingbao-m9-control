// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{MOUSE_BUTTONS, ProtocolError, known_key};
use serde::{Deserialize, Serialize};

pub const MAX_EVENTS: usize = 250;
pub const MACRO_MOUSE: u8 = 0x01;
pub const MACRO_HORIZONTAL: u8 = 0x04;
pub const MACRO_VERTICAL: u8 = 0x05;
pub const MACRO_MODIFIER: u8 = 0x09;
pub const MACRO_KEYBOARD: u8 = 0x0a;
const DOWN: u8 = 0x80;
const EVENT_BYTES: usize = 4;
const HEADER_BYTES: usize = 16;
const RECORD_HEADER: usize = 4;
const MARKER: [u8; 2] = [0xaa, 0x55];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroEvent {
    pub delay_ms: u16,
    pub kind: u8,
    pub down: bool,
    pub button: u8,
}

impl MacroEvent {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        let valid = match self.kind {
            MACRO_MOUSE => MOUSE_BUTTONS.contains(&self.button),
            MACRO_HORIZONTAL | MACRO_VERTICAL => true,
            MACRO_MODIFIER => self.button.is_power_of_two(),
            MACRO_KEYBOARD => known_key(self.button),
            // Keep opaque wheel/movement records from old libraries byte-for-byte.
            _ => self.kind > 0 && self.kind < 0x80,
        };
        if valid { Ok(()) } else { Err(ProtocolError::Invalid("macro event")) }
    }

    pub fn encode(&self) -> Result<[u8; EVENT_BYTES], ProtocolError> {
        self.validate()?;
        let [lo, hi] = self.delay_ms.to_le_bytes();
        Ok([lo, hi, self.kind | if self.down { DOWN } else { 0 }, self.button])
    }

    pub fn decode(bytes: [u8; EVENT_BYTES]) -> Result<Self, ProtocolError> {
        let [lo, hi, flags, button] = bytes;
        let event = Self {
            delay_ms: u16::from_le_bytes([lo, hi]),
            kind: flags & !DOWN,
            down: flags & DOWN != 0,
            button,
        };
        event.validate()?;
        Ok(event)
    }
}

/// Vendor stream layout. Reserved header and record bytes are zero-filled.
pub fn encode_macros(records: &[Vec<MacroEvent>], budget: usize) -> Result<Vec<u8>, ProtocolError> {
    if records.is_empty() {
        return Ok(Vec::new());
    }
    if records.len() > usize::from(u8::MAX) + 1 || records.iter().any(|record| record.is_empty() || record.len() > MAX_EVENTS) {
        return Err(ProtocolError::Length);
    }
    let table_end = HEADER_BYTES + records.len() * 2;
    let size = table_end + records.len() * RECORD_HEADER + records.iter().map(Vec::len).sum::<usize>() * EVENT_BYTES;
    if size > budget || size > usize::from(u16::MAX) {
        return Err(ProtocolError::MacroBudget(budget));
    }
    let mut bytes = vec![0; table_end];
    bytes[..2].copy_from_slice(&MARKER);
    bytes[2..4].copy_from_slice(&(size as u16).to_le_bytes());
    bytes[4..6].copy_from_slice(&(records.len() as u16).to_le_bytes());
    for (i, record) in records.iter().enumerate() {
        let offset = bytes.len() as u16;
        let pos = HEADER_BYTES + i * 2;
        bytes[pos..pos + 2].copy_from_slice(&offset.to_le_bytes());
        bytes.extend((record.len() as u16).to_le_bytes());
        bytes.extend([0, 0]);
        for event in record {
            bytes.extend(event.encode()?);
        }
    }
    Ok(bytes)
}

pub fn decode_macros(data: &[u8]) -> Result<Vec<Vec<MacroEvent>>, ProtocolError> {
    let word = |i| u16::from_le_bytes([data[i], data[i + 1]]) as usize;
    if data.len() < HEADER_BYTES || data[..2] != MARKER || word(2) != data.len() {
        return Err(ProtocolError::Length);
    }
    let count = word(4);
    let mut cursor = HEADER_BYTES + count * 2;
    if count == 0 || count > usize::from(u8::MAX) + 1 || cursor > data.len() {
        return Err(ProtocolError::Length);
    }
    let mut records = Vec::with_capacity(count);
    for i in 0..count {
        if word(HEADER_BYTES + 2 * i) != cursor || cursor + RECORD_HEADER > data.len() {
            return Err(ProtocolError::Length);
        }
        let n = word(cursor);
        cursor += RECORD_HEADER;
        let end = cursor + n * EVENT_BYTES;
        if !(1..=MAX_EVENTS).contains(&n) || end > data.len() {
            return Err(ProtocolError::Length);
        }
        let mut events = Vec::with_capacity(n);
        for &chunk in data[cursor..end].as_chunks::<EVENT_BYTES>().0 {
            events.push(MacroEvent::decode(chunk)?);
        }
        records.push(events);
        cursor = end;
    }
    if cursor != data.len() {
        return Err(ProtocolError::Length);
    }
    Ok(records)
}
