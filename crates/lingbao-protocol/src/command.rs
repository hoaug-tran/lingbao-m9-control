// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::ProtocolError;

pub const BATTERY_LEN: usize = 6;
pub const DESCRIPTOR_LEN: usize = 34;
pub const CONFIG_LEN: usize = 74;
pub const CONFIG_STRIDE: usize = 96;
pub const MAP_LIMIT: usize = 512;
pub const WIRELESS_CHUNK: usize = 24;
pub const WIRED_CHUNK: usize = 56;
pub const SENSOR_M9_PRO_MAX: u16 = 0x3395;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    /// The vendor brackets every write sequence with `Begin` and `End`.
    Begin = 0x01,
    End = 0x02,
    Descriptor = 0x03,
    ReadConfig = 0x05,
    WriteConfig = 0x06,
    ReferenceMap = 0x07,
    ReadMap = 0x08,
    WriteMap = 0x09,
    WriteMacros = 0x15,
    Battery = 0x1a,
    Link = 0xaa,
}

impl Command {
    pub fn is_read(self) -> bool {
        match self {
            Self::Battery | Self::Descriptor | Self::ReadConfig | Self::ReferenceMap | Self::ReadMap | Self::Link => true,
            Self::Begin | Self::End | Self::WriteConfig | Self::WriteMap | Self::WriteMacros => false,
        }
    }

    pub(crate) fn check_range(self, offset: u16, len: usize) -> Result<(), ProtocolError> {
        let start = usize::from(offset);
        let valid = match self {
            Self::Begin | Self::End | Self::Link => start == 0 && len == 0,
            Self::Battery => start == 0 && len == BATTERY_LEN,
            Self::Descriptor => len > 0 && start + len <= DESCRIPTOR_LEN,
            Self::ReadConfig => len > 0 && start / CONFIG_STRIDE <= u8::MAX as usize && (start % CONFIG_STRIDE) + len <= CONFIG_LEN,
            Self::WriteConfig => len > 0 && start + len <= CONFIG_LEN,
            Self::WriteMacros => len > 0 && start + len <= usize::from(u16::MAX),
            Self::ReferenceMap | Self::ReadMap | Self::WriteMap => len > 0 && start + len <= MAP_LIMIT,
        };
        if !valid || len > WIRED_CHUNK {
            return Err(ProtocolError::Length);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Descriptor {
    pub map_len: usize,
    pub macro_bytes: usize,
    pub sensor: u16,
}

impl Descriptor {
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() != DESCRIPTOR_LEN {
            return Err(ProtocolError::Length);
        }
        let map_len = 3 * usize::from(bytes[5]);
        if !(1..=MAP_LIMIT).contains(&map_len) {
            return Err(ProtocolError::Invalid("button count"));
        }
        Ok(Self {
            map_len,
            macro_bytes: usize::from(bytes[6]) * 128,
            sensor: u16::from_le_bytes([bytes[9], bytes[10]]),
        })
    }
}
