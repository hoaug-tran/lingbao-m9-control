// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Battery analysis, local storage and diagnostics. No device or UI handles.
mod alerts;
mod cell_test;
mod charge_trust;
mod diagnostics;
mod estimate;
mod history;
mod macros;
mod profile;
mod settings;
mod store;

pub use alerts::{Alert, Alerts};
pub use cell_test::{CellTest, Verdict, cell_test};
pub use charge_trust::{ChargeTrust, RECENT_READING_SECS, ZERO_CHARGE_WARNING_SECS};
pub use diagnostics::{Finding, Severity, Snapshot, diagnose};
pub use estimate::{Estimate, estimate};
pub use history::{History, MAX_GAP_SECS, Reading};
pub use lingbao_protocol::ChargeState;
pub use macros::{MAX_LIBRARY_MACROS, MacroLibrary, Sequence};
pub use profile::ProfileStore;
pub use settings::{MAX_CELLS, MouseColor, Settings, ThemeChoice};
pub use store::{StoreError, log_event, recent_log, save_crash, valid_name};
