// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{ChargeState, History};

const HOUR_SECS: u64 = 3600;
const MIN_SPAN_SECS: u64 = 10 * 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub hours_left: f64,
    /// Positive when charging, negative while discharging.
    pub percent_per_hour: f64,
}

pub fn estimate(history: &History) -> Option<Estimate> {
    let run = history.current_run()?;
    let last = run.last()?;
    let from = run.partition_point(|r| last.at - r.at > HOUR_SECS);
    let first = run.get(from)?;
    let elapsed = last.at - first.at;
    if elapsed < MIN_SPAN_SECS {
        return None;
    }
    let delta = f64::from(last.percent) - f64::from(first.percent);
    let remaining = match last.state {
        ChargeState::Idle if delta < 0.0 => last.percent,
        ChargeState::Charging if delta > 0.0 => 100 - last.percent,
        _ => return None,
    };
    let percent_per_hour = delta * HOUR_SECS as f64 / elapsed as f64;
    Some(Estimate {
        hours_left: f64::from(remaining) / percent_per_hour.abs(),
        percent_per_hour,
    })
}
