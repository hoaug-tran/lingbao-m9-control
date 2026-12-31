// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! One owner for the HID session.
mod discovery;
mod fake;
mod hid;
mod monitor;
mod session;
mod transport;
mod worker;
mod writer;

pub use discovery::*;
pub use fake::*;
pub use monitor::*;
pub use session::*;
pub use transport::*;
pub use worker::*;

use lingbao_protocol::{DeviceConfig, KeyMap, MacroEvent, ProtocolError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigChange {
    pub config: DeviceConfig,
    pub keys: KeyMap,
    pub macros: Vec<Vec<MacroEvent>>,
}

#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error("{}", lingbao_i18n::trf!("Could not access the mouse. Close other apps and try again. ({})", .0))]
    Hid(#[from] hidapi::HidError),
    #[error("{}", lingbao_i18n::tr("The mouse took too long to respond. Try again."))]
    Timeout,
    #[error("{}", lingbao_i18n::tr("Disconnected. Wake the mouse or plug the receiver in again."))]
    Disconnected,
    #[error("{}", lingbao_i18n::tr("No mouse or receiver found. Check the USB port."))]
    NotFound,
    #[error("{}", lingbao_i18n::tr("Read only. Save your changes to a profile on this PC."))]
    ReadOnly,
    #[error("{}", lingbao_i18n::tr("Close the LingBao app before saving to the mouse."))]
    VendorRunning,
    #[error("{}", lingbao_i18n::trf!("Could not check for the LingBao app. Reopen this app. ({})", .0))]
    VendorCheck(std::io::Error),
    #[error("{}", lingbao_i18n::trf!("Could not create a backup. Check permissions and free disk space. ({})", .0))]
    Backup(std::io::Error),
    #[error(
        "{}",
        lingbao_i18n::tr("The data read back does not match. The previous settings were restored. Check the connection.")
    )]
    VerifyFailed,
    #[error("{}", lingbao_i18n::tr("The data read back does not match."))]
    Mismatch,
    #[error("{}", lingbao_i18n::trf!("Saving stopped. The settings could not be confirmed after this error: {} Check the connection and the backup.", .0))]
    Interrupted(Box<Self>),
    #[error("{}", lingbao_i18n::trf!("The macros on the mouse may have changed. Check the buttons before using them. {}", .0))]
    MacroUncertain(Box<Self>),
    #[error("{}", lingbao_i18n::trf!("Could not confirm the restore after this error: {}. Check the connection and the backup. ({})", .cause, .rollback))]
    RecoveryFailed { cause: Box<Self>, rollback: Box<Self> },
}
