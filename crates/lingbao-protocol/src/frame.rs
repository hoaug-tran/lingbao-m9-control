// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{Command, ProtocolError};

pub const REPORT_LEN: usize = 64;
pub type Report = [u8; REPORT_LEN];
const REPORT_ID: u8 = 4;
const OPCODE: usize = 3;
const LENGTH: usize = 4;
const OFFSET: usize = 5;
const STATUS: usize = 7;
const PAYLOAD: usize = 8;

pub struct Frame;

impl Frame {
    pub fn request(cmd: Command, len: u8, offset: u16, data: &[u8]) -> Result<Report, ProtocolError> {
        cmd.check_range(offset, len.into())?;
        if data.len() != if cmd.is_read() { 0 } else { usize::from(len) } {
            return Err(ProtocolError::Length);
        }
        let mut report = [0; REPORT_LEN];
        report[0] = REPORT_ID;
        report[OPCODE] = cmd as u8;
        report[LENGTH] = len;
        report[OFFSET..STATUS].copy_from_slice(&offset.to_le_bytes());
        report[PAYLOAD..PAYLOAD + data.len()].copy_from_slice(data);
        let sum: u16 = report[OPCODE..].iter().copied().map(u16::from).sum();
        report[1..OPCODE].copy_from_slice(&sum.to_le_bytes());
        Ok(report)
    }

    pub fn parse(cmd: Command, reply: &[u8]) -> Result<&[u8], ProtocolError> {
        if reply.len() != REPORT_LEN {
            return Err(ProtocolError::Length);
        }
        if reply[0] != REPORT_ID || reply[OPCODE] != cmd as u8 {
            return Err(ProtocolError::UnexpectedFrame);
        }
        Self::check_status(reply[STATUS])?;
        let len = usize::from(reply[LENGTH]);
        cmd.check_range(u16::from_le_bytes([reply[OFFSET], reply[OFFSET + 1]]), len)?;
        Ok(&reply[PAYLOAD..PAYLOAD + len])
    }

    fn check_status(status: u8) -> Result<(), ProtocolError> {
        match status {
            0 => Ok(()),
            0xff | 0xfe => Err(ProtocolError::Unreachable),
            status => Err(ProtocolError::Status(status)),
        }
    }

    /// Wired replies echo the request sum, including for nonempty read replies.
    pub fn reply<'a>(request: &Report, reply: &'a [u8]) -> Result<&'a [u8], ProtocolError> {
        if reply.get(..STATUS) != Some(&request[..STATUS]) {
            return Err(ProtocolError::UnexpectedFrame);
        }
        Self::parse(Self::command(request)?, reply)
    }

    /// PID 22A0 omits the checksum and length on its fixed-size battery reply.
    pub fn wireless_reply<'a>(request: &Report, reply: &'a [u8]) -> Result<&'a [u8], ProtocolError> {
        if reply.get(..STATUS) == Some(&[REPORT_ID, 0, 0, Command::Battery as u8, 0, 0, 0]) && Self::read_request(request)? == Command::Battery {
            if reply.len() != REPORT_LEN {
                return Err(ProtocolError::Length);
            }
            Self::check_status(reply[STATUS])?;
            return Ok(&reply[PAYLOAD..PAYLOAD + crate::BATTERY_LEN]);
        }
        Self::reply(request, reply)
    }

    pub fn command(report: &Report) -> Result<Command, ProtocolError> {
        use Command::*;
        [
            Begin,
            End,
            Battery,
            Descriptor,
            ReadConfig,
            ReferenceMap,
            ReadMap,
            Link,
            WriteConfig,
            WriteMap,
            WriteMacros,
        ]
        .into_iter()
        .find(|cmd| *cmd as u8 == report[OPCODE])
        .ok_or(ProtocolError::Unsupported)
    }

    /// Accepts only a request this codec could have built: known command, valid range, zero padding.
    pub fn canonical(report: &Report) -> Result<Command, ProtocolError> {
        let cmd = Self::command(report)?;
        let len = usize::from(report[LENGTH]);
        let data = if cmd.is_read() {
            &[][..]
        } else {
            report.get(PAYLOAD..PAYLOAD + len).ok_or(ProtocolError::Length)?
        };
        if *report != Self::request(cmd, report[LENGTH], Self::offset(report), data)? {
            return Err(ProtocolError::Unsupported);
        }
        Ok(cmd)
    }

    pub fn read_request(report: &Report) -> Result<Command, ProtocolError> {
        let cmd = Self::command(report)?;
        if !cmd.is_read() || *report != Self::request(cmd, report[LENGTH], Self::offset(report), &[])? {
            return Err(ProtocolError::Unsupported);
        }
        Ok(cmd)
    }

    pub fn offset(report: &Report) -> u16 {
        u16::from_le_bytes([report[OFFSET], report[OFFSET + 1]])
    }

    pub fn payload(report: &mut Report) -> Result<&mut [u8], ProtocolError> {
        let len = usize::from(report[LENGTH]);
        report.get_mut(PAYLOAD..PAYLOAD + len).ok_or(ProtocolError::Length)
    }
}
