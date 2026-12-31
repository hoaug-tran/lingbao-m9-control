// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{ChargeState, History};

const STALL_SECS: u64 = 20 * 60;
const TOP_OFF_PERCENT: u8 = 95;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Verdict {
    #[default]
    Collecting,
    Charging,
    CheckContacts,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CellTest {
    pub charged: u32,
    pub discharged: u32,
    pub charging_secs: u64,
    pub discharging_secs: u64,
    pub verdict: Verdict,
}

pub fn cell_test(history: &History, cell: &str) -> CellTest {
    let mut report = CellTest::default();
    for run in history.trusted_runs() {
        let (Some(first), Some(last)) = (run.first(), run.last()) else {
            continue;
        };
        if first.cell != cell {
            continue;
        }
        let elapsed = last.at - first.at;
        match first.state {
            ChargeState::Idle => {
                report.discharging_secs += elapsed;
                report.discharged += u32::from(first.percent.saturating_sub(last.percent));
            }
            ChargeState::Charging => {
                report.charging_secs += elapsed;
                report.charged += u32::from(last.percent.saturating_sub(first.percent));
                // A taper near full and a pause in observations prove nothing about contact.
                let mut baseline = first;
                for sample in &run[1..] {
                    if sample.percent > baseline.percent {
                        report.verdict = Verdict::Charging;
                        baseline = sample;
                    } else if sample.percent >= TOP_OFF_PERCENT || baseline.percent >= TOP_OFF_PERCENT {
                        baseline = sample;
                    } else if sample.at - baseline.at >= STALL_SECS {
                        report.verdict = Verdict::CheckContacts;
                    }
                }
            }
            ChargeState::Full | ChargeState::Unknown(_) => (),
        }
    }
    report
}
