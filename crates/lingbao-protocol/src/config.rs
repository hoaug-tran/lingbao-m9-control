// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{CONFIG_LEN, ProtocolError};
use serde::{Deserialize, Serialize};

pub const POLLING_HZ: [u16; 5] = [500, 1000, 2000, 4000, 8000];
pub const SLEEP_SECONDS: [u16; 7] = [0, 180, 240, 300, 600, 900, 1200];
pub const KEY_DELAY_MS: [u8; 6] = [1, 2, 4, 6, 8, 10];
pub const DPI_MIN: u16 = 50;
pub const DPI_MAX: u16 = 26_000;
pub const STAGE_COUNT: usize = 6;
const RATE_BASE: u8 = 2;
const WIRELESS_RATE: usize = 10;
const WIRED_RATE: usize = 11;
const ACTIVE: usize = 12;
const LIFT_OFF: usize = 13;
const STAGES: usize = 14;
const STAGE_LEN: usize = 9;
const SLEEP: usize = 68;
const KEY_DELAY: usize = 70;
const MOTION_SYNC: usize = 71;
const LINEAR_CALIBRATION: usize = 72;

/// Settings captured from a real mouse. This is a sample, not the factory defaults.
pub const CAPTURED_BLOCK: [u8; CONFIG_LEN] = [
    0, 3, 4, 0, 0, 1, 255, 255, 255, 0, 2, 3, 2, 0, 1, 7, 0x90, 1, 0x90, 1, 255, 0, 0, 1, 0, 0x20, 3, 0x20, 3, 0, 0, 255, 1, 0, 0x40, 6, 0x40, 6, 255, 0, 255,
    1, 0, 0x80, 12, 0x80, 12, 0, 255, 0, 1, 0, 0, 25, 0, 25, 255, 255, 0, 1, 0, 0x90, 0x65, 0x90, 0x65, 0, 255, 255, 0, 0, 2, 0, 0, 0,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DpiStage {
    pub enabled: Option<bool>,
    pub x: Option<u16>,
    pub y: Option<u16>,
    pub rgb: [u8; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceConfig {
    pub wireless_hz: Option<u16>,
    pub wired_hz: Option<u16>,
    pub active_stage: Option<u8>,
    pub lift_off_mm: Option<u8>,
    pub stages: [DpiStage; STAGE_COUNT],
    pub sleep_seconds: Option<u16>,
    pub key_delay_ms: Option<u8>,
    pub motion_sync: Option<bool>,
    pub linear_calibration: Option<bool>,
    #[serde(default, skip_serializing, rename = "lighting", deserialize_with = "discard_lighting")]
    legacy_lighting: Option<()>,
}

fn discard_lighting<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<()>, D::Error> {
    let _ = serde::de::IgnoredAny::deserialize(de)?;
    Ok(None)
}

fn flag(value: u8) -> Option<bool> {
    (value <= 1).then_some(value == 1)
}

fn rate(code: u8) -> Option<u16> {
    POLLING_HZ.get(usize::from(code.checked_sub(RATE_BASE)?)).copied()
}

fn dpi(lo: u8, hi: u8) -> Option<u16> {
    let value = u16::from_le_bytes([lo, hi]);
    (DPI_MIN..=DPI_MAX).contains(&value).then_some(value)
}

impl DeviceConfig {
    pub fn captured() -> Self {
        Self::from_block(&CAPTURED_BLOCK)
    }

    pub fn decode(data: &[u8]) -> Result<Self, ProtocolError> {
        Ok(Self::from_block(data.try_into().map_err(|_| ProtocolError::Length)?))
    }

    fn from_block(block: &[u8; CONFIG_LEN]) -> Self {
        let sleep = u16::from_le_bytes([block[SLEEP], block[SLEEP + 1]]);
        Self {
            wireless_hz: rate(block[WIRELESS_RATE]),
            wired_hz: rate(block[WIRED_RATE]),
            active_stage: (usize::from(block[ACTIVE]) < STAGE_COUNT).then_some(block[ACTIVE]),
            lift_off_mm: flag(block[LIFT_OFF]).map(|high| 1 + u8::from(high)),
            stages: std::array::from_fn(|stage| {
                let b = &block[STAGES + stage * STAGE_LEN..];
                DpiStage {
                    enabled: flag(b[0]),
                    x: dpi(b[2], b[3]),
                    y: dpi(b[4], b[5]),
                    rgb: [b[6], b[7], b[8]],
                }
            }),
            sleep_seconds: SLEEP_SECONDS.contains(&sleep).then_some(sleep),
            key_delay_ms: KEY_DELAY_MS.contains(&block[KEY_DELAY]).then_some(block[KEY_DELAY]),
            motion_sync: flag(block[MOTION_SYNC]),
            linear_calibration: flag(block[LINEAR_CALIBRATION]),
            legacy_lighting: None,
        }
    }

    pub fn validate(&self) -> Result<(), ProtocolError> {
        if [self.wireless_hz, self.wired_hz].into_iter().flatten().any(|rate| !POLLING_HZ.contains(&rate)) {
            return Err(ProtocolError::Invalid("polling rate"));
        }
        if self.lift_off_mm.is_some_and(|v| !matches!(v, 1 | 2)) {
            return Err(ProtocolError::Invalid("lift-off distance"));
        }
        if self.sleep_seconds.is_some_and(|v| !SLEEP_SECONDS.contains(&v)) {
            return Err(ProtocolError::Invalid("sleep time"));
        }
        if self.key_delay_ms.is_some_and(|v| !KEY_DELAY_MS.contains(&v)) {
            return Err(ProtocolError::Invalid("button delay"));
        }
        if self.stages.iter().all(|s| s.enabled == Some(false))
            || self
                .active_stage
                .is_some_and(|i| self.stages.get(usize::from(i)).is_none_or(|s| s.enabled == Some(false)))
        {
            return Err(ProtocolError::Invalid("active DPI stage"));
        }
        if self.stages.iter().flat_map(|s| [s.x, s.y]).flatten().any(|v| !(DPI_MIN..=DPI_MAX).contains(&v)) {
            return Err(ProtocolError::Invalid("DPI"));
        }
        Ok(())
    }

    /// Merge into the original block. Never normalize opaque bytes or overwrite out-of-range fields.
    pub fn encode_into(&self, block: &mut [u8]) -> Result<(), ProtocolError> {
        let old = Self::decode(block)?;
        self.validate()?;
        let mut out: [u8; CONFIG_LEN] = (&*block).try_into().map_err(|_| ProtocolError::Length)?;
        for (index, hz) in [(WIRELESS_RATE, self.wireless_hz), (WIRED_RATE, self.wired_hz)] {
            if let Some(code) = POLLING_HZ.iter().position(|&v| Some(v) == hz) {
                out[index] = RATE_BASE + code as u8;
            }
        }
        if let Some(active) = self.active_stage {
            out[ACTIVE] = active;
        }
        if let Some(mm) = self.lift_off_mm {
            out[LIFT_OFF] = mm - 1;
        }
        for (stage, b) in self.stages.iter().zip(out[STAGES..SLEEP].as_chunks_mut::<STAGE_LEN>().0) {
            if let Some(enabled) = stage.enabled {
                b[0] = u8::from(enabled);
            }
            if let Some(x) = stage.x {
                b[2..4].copy_from_slice(&x.to_le_bytes());
            }
            if let Some(y) = stage.y {
                b[4..6].copy_from_slice(&y.to_le_bytes());
            }
            b[6..9].copy_from_slice(&stage.rgb);
        }
        if let Some(seconds) = self.sleep_seconds {
            out[SLEEP..SLEEP + 2].copy_from_slice(&seconds.to_le_bytes());
        }
        if let Some(delay) = self.key_delay_ms {
            out[KEY_DELAY] = delay;
        }
        if let Some(motion) = self.motion_sync {
            out[MOTION_SYNC] = u8::from(motion);
        }
        if let Some(linear) = self.linear_calibration {
            out[LINEAR_CALIBRATION] = u8::from(linear);
        }
        let merged = Self::from_block(&out);
        merged.validate()?;
        if !old.known_fields().eq(merged.known_fields()) {
            return Err(ProtocolError::Unsupported);
        }
        block.copy_from_slice(&out);
        Ok(())
    }

    fn known_fields(&self) -> impl Iterator<Item = bool> {
        [
            self.wireless_hz.is_some(),
            self.wired_hz.is_some(),
            self.active_stage.is_some(),
            self.lift_off_mm.is_some(),
            self.sleep_seconds.is_some(),
            self.key_delay_ms.is_some(),
            self.motion_sync.is_some(),
            self.linear_calibration.is_some(),
        ]
        .into_iter()
        .chain(self.stages.iter().flat_map(|s| [s.enabled.is_some(), s.x.is_some(), s.y.is_some()]))
    }
}
