// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{BATTERY_LEN, ProtocolError};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ChargeState {
    Idle,
    Charging,
    Full,
    Unknown(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BatteryStatus {
    pub percent: u8,
    pub state: ChargeState,
}

impl BatteryStatus {
    pub fn decode(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() != BATTERY_LEN {
            return Err(ProtocolError::Length);
        }
        if data == [0; BATTERY_LEN] {
            return Err(ProtocolError::Unreachable);
        }
        if data[0] > 100 {
            return Err(ProtocolError::Invalid("battery percentage"));
        }
        Ok(Self {
            percent: data[0],
            state: match data[1] {
                0 => ChargeState::Idle,
                1 => ChargeState::Charging,
                2 => ChargeState::Full,
                raw => ChargeState::Unknown(raw),
            },
        })
    }
}
