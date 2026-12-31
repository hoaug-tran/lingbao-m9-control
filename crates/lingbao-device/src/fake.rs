// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{DeviceError, RawSettings, Transport};
use lingbao_protocol::{BatteryStatus, CONFIG_STRIDE, ChargeState, Command, Frame, ProtocolError, Report};
use std::time::Duration;

/// In-memory replay only. It has no HID handles or fallback to physical hardware.
pub struct FakeTransport {
    pub raw: RawSettings,
    pub battery: BatteryStatus,
    pub vendor_running: bool,
    pub macros: Vec<u8>,
    pub received: Vec<Report>,
}

impl Transport for FakeTransport {
    fn writable(&self) -> bool {
        true
    }

    fn vendor_running(&self) -> std::io::Result<bool> {
        Ok(self.vendor_running)
    }

    fn exchange(&mut self, request: &Report, _timeout: Duration) -> Result<Report, DeviceError> {
        let cmd = Frame::command(request)?;
        self.received.push(*request);
        let mut reply = *request;
        let data = Frame::payload(&mut reply)?;
        let mut offset = usize::from(Frame::offset(request));
        if cmd.is_read() {
            Frame::read_request(request)?;
        } else if Frame::request(cmd, data.len() as u8, Frame::offset(request), data)? != *request {
            return Err(ProtocolError::UnexpectedFrame.into());
        }
        match cmd {
            Command::Battery => {
                data[0] = self.battery.percent;
                data[1] = match self.battery.state {
                    ChargeState::Idle => 0,
                    ChargeState::Charging => 1,
                    ChargeState::Full => 2,
                    ChargeState::Unknown(raw) => raw,
                };
                // A valid 0% idle sample must differ from the all-zero "no mouse" sentinel.
                if data.iter().all(|&byte| byte == 0) {
                    data[5] = 0x90;
                }
            }
            Command::ReadConfig if data.len() == 1 && offset == 0 => data[0] = self.raw.selector,
            Command::WriteMacros => {
                let end = offset + data.len();
                let budget = lingbao_protocol::Descriptor::decode(&self.raw.descriptor)?.macro_bytes;
                if end > budget {
                    return Err(ProtocolError::MacroBudget(budget).into());
                }
                if offset == 0 {
                    self.macros.clear();
                }
                if self.macros.len() != offset {
                    return Err(ProtocolError::Length.into());
                }
                self.macros.extend_from_slice(data);
            }
            Command::Begin | Command::End => (),
            Command::Link => return Err(ProtocolError::Unsupported.into()),
            _ => {
                let block = match cmd {
                    Command::Descriptor => &mut self.raw.descriptor,
                    Command::ReadConfig | Command::WriteConfig => {
                        offset = offset
                            .checked_sub(usize::from(self.raw.selector) * CONFIG_STRIDE)
                            .ok_or(ProtocolError::Length)?;
                        &mut self.raw.config
                    }
                    Command::ReferenceMap => &mut self.raw.reference,
                    Command::ReadMap | Command::WriteMap => &mut self.raw.current,
                    _ => return Err(ProtocolError::Unsupported.into()),
                };
                let chunk = block.get_mut(offset..offset + data.len()).ok_or(ProtocolError::Length)?;
                if cmd.is_read() {
                    data.copy_from_slice(chunk);
                } else {
                    chunk.copy_from_slice(data);
                }
            }
        }
        Ok(reply)
    }
}

impl FakeTransport {
    pub fn captured() -> Self {
        let mut descriptor = vec![0; lingbao_protocol::DESCRIPTOR_LEN];
        descriptor[..11].copy_from_slice(&[0xaa, 0x55, 0, 0, 1, 12, 24, 0, 1, 0x95, 0x33]);
        let mut keys = lingbao_protocol::DEFAULT_KEYS
            .iter()
            .flatten()
            .flat_map(|a| a.encode().unwrap_or_default())
            .collect::<Vec<_>>();
        keys.resize(36, 0);
        Self {
            raw: RawSettings {
                descriptor,
                selector: 0,
                config: lingbao_protocol::CAPTURED_BLOCK.to_vec(),
                reference: keys.clone(),
                current: keys,
            },
            battery: BatteryStatus {
                percent: 95,
                state: ChargeState::Idle,
            },
            vendor_running: false,
            macros: Vec::new(),
            received: Vec::new(),
        }
    }
}
