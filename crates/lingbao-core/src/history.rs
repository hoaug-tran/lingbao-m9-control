// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::store::{self, StoreError};
use crate::{ChargeState, valid_name};
use std::fmt::Write;
use std::path::Path;

const MINUTE: u64 = 60;
pub const MAX_GAP_SECS: u64 = 5 * MINUTE;
const WEEK_SECS: u64 = 7 * 24 * 60 * MINUTE;
// Keep state changes between minute samples, but bound a noisy sensor.
const MAX_ROWS: usize = 4 * (WEEK_SECS / MINUTE) as usize;
const CSV_FILE: &str = "battery.csv";
const HEADER: &str = "unix_seconds,percent,state,cell,new_run";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reading {
    pub at: u64,
    pub percent: u8,
    pub state: ChargeState,
    pub cell: String,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    rows: Vec<Reading>,
    starts: Vec<usize>,
    interrupted: bool,
}

impl History {
    pub fn readings(&self) -> &[Reading] {
        &self.rows
    }

    pub fn last(&self) -> Option<&Reading> {
        self.rows.last()
    }

    /// Split both charts and calculations at the same observation boundaries.
    pub fn runs(&self) -> impl DoubleEndedIterator<Item = &[Reading]> {
        self.starts.iter().enumerate().map(|(i, &start)| {
            let end = self.starts.get(i + 1).copied().unwrap_or(self.rows.len());
            &self.rows[start..end]
        })
    }

    pub fn rename_cell(&mut self, old: &str, next: &str) {
        for row in &mut self.rows {
            if row.cell == old {
                row.cell = next.to_owned();
            }
        }
    }
    pub fn since(&self, at: u64, cell: &str) -> Self {
        let mut history = Self::default();
        for run in self.trusted_runs() {
            history.interrupt();
            for reading in run.iter().filter(|r| r.at >= at && r.cell == cell) {
                history.push(reading.clone());
            }
        }
        history
    }

    pub fn interrupt(&mut self) {
        self.interrupted = true;
    }

    pub(crate) fn current_run(&self) -> Option<&[Reading]> {
        if self.interrupted || self.last().is_some_and(|r| !self.charge_trust(r).is_trusted()) {
            None
        } else {
            self.trusted_runs().next_back()
        }
    }

    /// Keep one sample per minute and all changes. Returns whether to persist.
    pub fn push(&mut self, reading: Reading) -> bool {
        if reading.percent > 100 || !valid_name(&reading.cell) {
            return false;
        }
        let start = self.interrupted
            || self.last().is_none_or(|prev| {
                if prev.state != reading.state || prev.cell != reading.cell {
                    return true;
                }
                reading.at < prev.at || reading.at - prev.at > MAX_GAP_SECS
            });
        if !start && let Some(prev) = self.rows.last_mut() {
            if reading.percent == prev.percent && reading.at / MINUTE == prev.at / MINUTE {
                return false;
            }
            if reading.at == prev.at {
                *prev = reading;
                return true;
            }
        }
        if start {
            self.starts.push(self.rows.len());
        }
        self.interrupted = false;
        let oldest = reading.at.saturating_sub(WEEK_SECS);
        self.rows.push(reading);
        let expired = self.rows.iter().take_while(|r| r.at < oldest).count();
        let remove = expired.max(self.rows.len().saturating_sub(MAX_ROWS));
        if remove > 0 {
            self.rows.drain(..remove);
            self.starts.retain(|&start| start >= remove);
            for start in &mut self.starts {
                *start -= remove;
            }
            if self.starts.first() != Some(&0) {
                self.starts.insert(0, 0);
            }
        }
        true
    }

    pub fn save(&self, dir: &Path) -> Result<(), StoreError> {
        let mut csv = format!("{HEADER}\n");
        for run in self.runs() {
            for (index, row) in run.iter().enumerate() {
                let state = match row.state {
                    ChargeState::Idle => "idle".to_owned(),
                    ChargeState::Charging => "charging".to_owned(),
                    ChargeState::Full => "full".to_owned(),
                    ChargeState::Unknown(raw) => format!("unknown-{raw}"),
                };
                writeln!(csv, "{},{},{},{},{}", row.at, row.percent, state, row.cell, u8::from(index == 0)).map_err(|_| StoreError::Invalid)?;
            }
        }
        store::replace(&dir.join(CSV_FILE), csv.as_bytes())
    }

    pub fn load(dir: &Path) -> Result<Self, StoreError> {
        let path = dir.join(CSV_FILE);
        let Some(bytes) = store::read(&path)? else {
            return Ok(Self::default());
        };
        let Some(history) = Self::decode(&bytes) else {
            return Err(store::quarantine(&path));
        };
        Ok(history)
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let mut lines = std::str::from_utf8(bytes).ok()?.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut history = Self::default();
        for (i, line) in lines.enumerate() {
            if i >= MAX_ROWS {
                return None;
            }
            let mut cols = line.split(',');
            let at = cols.next()?.parse().ok()?;
            let percent = cols.next()?.parse().ok()?;
            let state = match cols.next()? {
                "idle" => ChargeState::Idle,
                "charging" => ChargeState::Charging,
                "full" => ChargeState::Full,
                code => ChargeState::Unknown(code.strip_prefix("unknown-")?.parse().ok()?),
            };
            let cell = cols.next()?.to_owned();
            match cols.next()? {
                "1" => history.interrupt(),
                "0" => (),
                _ => return None,
            }
            if cols.next().is_some() || !history.push(Reading { at, percent, state, cell }) {
                return None;
            }
        }
        Some(history)
    }
}
