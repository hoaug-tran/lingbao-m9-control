// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{DeviceError, LinkKind, Transport};
use lingbao_protocol::{
    BATTERY_LEN, BatteryStatus, CONFIG_LEN, CONFIG_STRIDE, Command, DESCRIPTOR_LEN, Descriptor, DeviceConfig, Frame, KeyMap, ProtocolError, Report,
    SENSOR_M9_PRO_MAX, WIRED_CHUNK, WIRELESS_CHUNK, decode_keys,
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};

const READ_ATTEMPTS: usize = 3;
const WIRED_TIMEOUT: Duration = Duration::from_secs(1);
const WIRELESS_TIMEOUT: Duration = Duration::from_millis(500);

impl LinkKind {
    pub(crate) fn reply<'a>(self, request: &Report, reply: &'a [u8]) -> Result<&'a [u8], ProtocolError> {
        match self {
            Self::Wired => Frame::reply(request, reply),
            Self::Wireless => Frame::wireless_reply(request, reply),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSettings {
    pub descriptor: Vec<u8>,
    pub selector: u8,
    pub config: Vec<u8>,
    pub reference: Vec<u8>,
    pub current: Vec<u8>,
}

impl RawSettings {
    pub fn decode(&self) -> Result<(DeviceConfig, KeyMap), DeviceError> {
        let descriptor = Descriptor::decode(&self.descriptor)?;
        if descriptor.sensor != SENSOR_M9_PRO_MAX || self.reference.len() != descriptor.map_len {
            return Err(ProtocolError::Unsupported.into());
        }
        Ok((DeviceConfig::decode(&self.config)?, decode_keys(&self.reference, &self.current)?))
    }
}

pub struct Session<T> {
    pub(crate) transport: T,
    pub(crate) kind: LinkKind,
    pub(crate) backups: PathBuf,
    pub(crate) backed_up: bool,
}

impl<T: Transport> Session<T> {
    pub fn new(transport: T, kind: LinkKind, backups: PathBuf) -> Self {
        Self {
            transport,
            kind,
            backups,
            backed_up: false,
        }
    }

    pub fn into_transport(self) -> T {
        self.transport
    }

    pub(crate) fn chunk_limit(&self) -> usize {
        match self.kind {
            LinkKind::Wired => WIRED_CHUNK,
            LinkKind::Wireless => WIRELESS_CHUNK,
        }
    }

    pub(crate) fn timeout(&self) -> Duration {
        match self.kind {
            LinkKind::Wired => WIRED_TIMEOUT,
            LinkKind::Wireless => WIRELESS_TIMEOUT,
        }
    }

    fn read(&mut self, cmd: Command, start: usize, len: usize) -> Result<Vec<u8>, DeviceError> {
        let mut out = vec![0; len];
        let limit = self.chunk_limit();
        for (i, chunk) in out.chunks_mut(limit).enumerate() {
            let offset = u16::try_from(start + i * limit).map_err(|_| ProtocolError::Length)?;
            let request = Frame::request(cmd, chunk.len() as u8, offset, &[])?;
            for attempt in 1..=READ_ATTEMPTS {
                let result = self.transport.exchange(&request, self.timeout()).and_then(|reply| {
                    chunk.copy_from_slice(self.kind.reply(&request, &reply)?);
                    Ok(())
                });
                match result {
                    Ok(()) => break,
                    Err(DeviceError::Timeout) if attempt == READ_ATTEMPTS => {
                        return Err(DeviceError::Disconnected);
                    }
                    Err(DeviceError::Timeout | DeviceError::Protocol(_)) if attempt < READ_ATTEMPTS => {
                        continue;
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(out)
    }

    pub fn battery(&mut self) -> Result<BatteryStatus, DeviceError> {
        Ok(BatteryStatus::decode(&self.read(Command::Battery, 0, BATTERY_LEN)?)?)
    }

    fn config_block(&mut self) -> Result<(u8, Vec<u8>), DeviceError> {
        let selector = self.read(Command::ReadConfig, 0, 1)?[0];
        let block = self.read(Command::ReadConfig, usize::from(selector) * CONFIG_STRIDE, CONFIG_LEN)?;
        if block.iter().all(|&byte| byte == 0) {
            return Err(ProtocolError::Unreachable.into());
        }
        Ok((selector, block))
    }

    pub fn config(&mut self) -> Result<DeviceConfig, DeviceError> {
        Ok(DeviceConfig::decode(&self.config_block()?.1)?)
    }

    pub fn settings(&mut self) -> Result<RawSettings, DeviceError> {
        let descriptor = self.read(Command::Descriptor, 0, DESCRIPTOR_LEN)?;
        let info = Descriptor::decode(&descriptor)?;
        if info.sensor != SENSOR_M9_PRO_MAX {
            return Err(ProtocolError::Unsupported.into());
        }
        let reference = self.read(Command::ReferenceMap, 0, info.map_len)?;
        let current = self.read(Command::ReadMap, 0, info.map_len)?;
        let (selector, config) = self.config_block()?;
        Ok(RawSettings {
            descriptor,
            selector,
            config,
            reference,
            current,
        })
    }
}
