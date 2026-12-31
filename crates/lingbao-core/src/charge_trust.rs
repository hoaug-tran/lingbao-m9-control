// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{ChargeState, History, Reading};
use std::collections::BTreeMap;

pub const RECENT_READING_SECS: u64 = 30 * 60;
pub const ZERO_CHARGE_WARNING_SECS: u64 = 30 * 60;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChargeTrust {
    Trusted,
    Previous(u8),
    InitialZero { seconds: u64 },
}

impl ChargeTrust {
    pub fn is_trusted(self) -> bool {
        self == Self::Trusted
    }

    pub fn percent(self, reported: u8) -> u8 {
        match self {
            Self::Previous(previous) => previous,
            _ => reported,
        }
    }
}

#[derive(Default)]
struct Cell {
    previous: Option<(u64, u8)>,
    charging: bool,
    floor: Option<u8>,
    zero_start: Option<u64>,
}

impl History {
    pub fn charge_readings(&self) -> impl Iterator<Item = (&Reading, ChargeTrust)> {
        classify(self.readings().iter())
    }

    pub fn charge_trust(&self, reading: &Reading) -> ChargeTrust {
        self.charge_readings()
            .find(|(row, _)| *row == reading)
            .map(|(_, trust)| trust)
            .unwrap_or_else(|| {
                classify(self.readings().iter().chain([reading]))
                    .last()
                    .map_or(ChargeTrust::Trusted, |(_, trust)| trust)
            })
    }

    pub fn trusted_runs(&self) -> impl DoubleEndedIterator<Item = &[Reading]> {
        let trusted = self.charge_readings().map(|(_, trust)| trust.is_trusted()).collect::<Vec<_>>();
        let mut offset = 0;
        let mut runs = Vec::new();
        for run in self.runs() {
            let mut start = None;
            for (index, &valid) in trusted[offset..offset + run.len()].iter().enumerate() {
                if valid {
                    start.get_or_insert(index);
                } else if let Some(from) = start.take() {
                    runs.push(&run[from..index]);
                }
            }
            if let Some(from) = start {
                runs.push(&run[from..]);
            }
            offset += run.len();
        }
        runs.into_iter()
    }
}

fn classify<'a>(readings: impl Iterator<Item = &'a Reading>) -> impl Iterator<Item = (&'a Reading, ChargeTrust)> {
    let mut cells = BTreeMap::<&str, Cell>::new();
    readings.map(move |reading| {
        let cell = cells.entry(&reading.cell).or_default();
        let charging = reading.state == ChargeState::Charging;
        if !charging {
            cell.charging = false;
            cell.floor = None;
            cell.zero_start = None;
            if matches!(reading.state, ChargeState::Idle | ChargeState::Full) {
                cell.previous = Some((reading.at, reading.percent));
            }
            return (reading, ChargeTrust::Trusted);
        }
        if !cell.charging {
            cell.floor = cell
                .previous
                .filter(|&(at, percent)| reading.at.checked_sub(at).is_some_and(|age| age <= RECENT_READING_SECS) && reading.percent < percent)
                .map(|(_, percent)| percent);
            cell.zero_start = (reading.percent == 0).then_some(reading.at);
            cell.charging = true;
        }
        let trust = if let Some(previous) = cell.floor {
            if reading.percent < previous {
                ChargeTrust::Previous(previous)
            } else {
                cell.floor = None;
                cell.zero_start = None;
                ChargeTrust::Trusted
            }
        } else if reading.percent == 0 {
            let start = *cell.zero_start.get_or_insert(reading.at);
            ChargeTrust::InitialZero {
                seconds: reading.at.saturating_sub(start),
            }
        } else {
            cell.zero_start = None;
            ChargeTrust::Trusted
        };
        (reading, trust)
    })
}
