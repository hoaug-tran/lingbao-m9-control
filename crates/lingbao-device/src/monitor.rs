// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{ConfigChange, DeviceError, Link, LinkKind, RawSettings, Session, VENDOR_ID, hid::Hid, links, vendor_running};
use hidapi::HidApi;
use lingbao_protocol::{BatteryStatus, DeviceConfig, KeyMap, ProtocolError};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub kind: Option<LinkKind>,
    pub receiver_present: bool,
    pub vendor_running: bool,
    pub battery: Option<BatteryStatus>,
    pub config: Option<DeviceConfig>,
    pub keys: Option<KeyMap>,
    pub error: Option<String>,
    pub raw: Option<RawSettings>,
}

impl Snapshot {
    pub fn set_settings(&mut self, raw: RawSettings) -> Result<(), DeviceError> {
        let (config, keys) = self.raw.insert(raw).decode()?;
        self.config = Some(config);
        self.keys = Some(keys);
        if keys.iter().any(Option::is_none) {
            self.warn(ProtocolError::Unsupported);
        }
        Ok(())
    }

    pub(crate) fn warn(&mut self, message: impl ToString) {
        let text = self.error.get_or_insert_default();
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&message.to_string());
    }
}

/// A one-shot, read-only poll for the example probe.
pub fn probe() -> Result<Snapshot, DeviceError> {
    Monitor::new(PathBuf::new())?.sample(true)
}

pub(crate) struct Monitor {
    api: HidApi,
    backups: PathBuf,
    active: Option<Connection>,
}

struct Connection {
    link: Link,
    session: Session<Hid>,
    settings: Option<RawSettings>,
}

impl Monitor {
    pub(crate) fn new(backups: PathBuf) -> Result<Self, DeviceError> {
        Ok(Self {
            api: HidApi::new()?,
            backups,
            active: None,
        })
    }

    pub(crate) fn apply(&mut self, change: ConfigChange) -> Result<(), DeviceError> {
        let connection = self.active.as_mut().ok_or(DeviceError::Disconnected)?;
        connection.settings = None;
        connection.session.apply(change)
    }

    pub(crate) fn sample(&mut self, refresh: bool) -> Result<Snapshot, DeviceError> {
        self.api.reset_devices()?;
        self.api.add_devices(VENDOR_ID, 0)?;
        let available = links(&self.api);
        let mut snapshot = Snapshot {
            kind: available.first().map(|link| link.kind),
            receiver_present: available.iter().any(|link| link.kind == LinkKind::Wireless),
            ..Default::default()
        };
        match vendor_running() {
            Ok(running) => snapshot.vendor_running = running,
            Err(error) => snapshot.warn(DeviceError::VendorCheck(error)),
        }
        let mut failure = DeviceError::NotFound;
        for link in available {
            let mut connection = if let Some(active) = self.active.take_if(|active| active.link == link) {
                active
            } else {
                match self.api.open_path(&link.path) {
                    Ok(handle) => Connection {
                        session: Session::new(Hid(handle, link.kind), link.kind, self.backups.clone()),
                        link,
                        settings: None,
                    },
                    Err(error) => {
                        failure = error.into();
                        continue;
                    }
                }
            };
            match connection.session.battery() {
                Ok(battery) => snapshot.battery = Some(battery),
                Err(error) => {
                    failure = error;
                    continue;
                }
            }
            snapshot.kind = Some(connection.link.kind);
            let raw = match connection.settings.take() {
                Some(cached) if !refresh => Ok(cached),
                _ => connection.session.settings(),
            };
            if let Err(error) = raw.and_then(|data| snapshot.set_settings(data)) {
                snapshot.warn(error);
            } else {
                connection.settings = snapshot.raw.clone();
            }
            self.active = Some(connection);
            return Ok(snapshot);
        }
        self.active = None;
        snapshot.warn(failure);
        Ok(snapshot)
    }
}
