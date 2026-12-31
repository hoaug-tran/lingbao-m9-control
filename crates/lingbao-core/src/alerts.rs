// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{ChargeState, History, Reading};

pub(crate) const HYSTERESIS: u8 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Alert {
    Low,
    Full,
}

#[derive(Clone, Debug)]
pub struct Alerts {
    low: u8,
    full: u8,
    low_sent: bool,
    full_sent: bool,
    cell: String,
}

impl Alerts {
    pub fn new(low: u8, full: u8) -> Self {
        Self {
            low,
            full,
            low_sent: false,
            full_sent: false,
            cell: String::new(),
        }
    }

    pub fn evaluate_history(&mut self, history: &History) -> Option<Alert> {
        let reading = history.last()?;
        history.charge_trust(reading).is_trusted().then(|| self.evaluate(reading)).flatten()
    }

    pub fn evaluate(&mut self, reading: &Reading) -> Option<Alert> {
        let percent = reading.percent;
        if percent > 100 || matches!(reading.state, ChargeState::Unknown(_)) {
            return None;
        }
        if self.cell != reading.cell {
            self.cell.clone_from(&reading.cell);
            self.low_sent = false;
            self.full_sent = false;
        }
        if percent > self.low.saturating_add(HYSTERESIS) {
            self.low_sent = false;
        }
        if percent < self.full.saturating_sub(HYSTERESIS) {
            self.full_sent = false;
        }
        if !self.low_sent && percent <= self.low && reading.state == ChargeState::Idle {
            self.low_sent = true;
            return Some(Alert::Low);
        }
        if !self.full_sent && percent >= self.full && reading.state != ChargeState::Idle {
            self.full_sent = true;
            return Some(Alert::Full);
        }
        None
    }
}
