// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! LingBao M9 Pro Max, as documented in docs/protocol.md. No device I/O.
mod battery;
mod command;
mod config;
mod frame;
mod keymap;
mod macros;

pub use battery::*;
pub use command::*;
pub use config::*;
pub use frame::*;
pub use keymap::*;
pub use macros::*;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    #[error("{}", lingbao_i18n::tr("The mouse is not responding. Check its switch and wake it."))]
    Unreachable,
    #[error("{}", lingbao_i18n::tr("Unexpected data from the mouse. Try reconnecting it."))]
    UnexpectedFrame,
    #[error("{}", lingbao_i18n::tr("At least one button must stay left click."))]
    LeftClick,
    #[error("{}", lingbao_i18n::trf!("The macros exceed the {} bytes the mouse can hold. Delete some steps or unassign a macro.", .0))]
    MacroBudget(usize),
    #[error("{}", lingbao_i18n::trf!("The mouse reported error {}. Try reconnecting it.", format!("{:#04X}", .0)))]
    Status(u8),
    #[error("{}", lingbao_i18n::tr("The data has the wrong length. Try reading it again."))]
    Length,
    #[error("{}", lingbao_i18n::trf!("The {} value is not valid. Check your settings.", lingbao_i18n::tr(.0)))]
    Invalid(&'static str),
    #[error("{}", lingbao_i18n::tr("These settings are not supported. The mouse was left unchanged."))]
    Unsupported,
}
