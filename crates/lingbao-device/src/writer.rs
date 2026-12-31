// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{ConfigChange, DeviceError, RawSettings, Session, Transport};
use lingbao_protocol::{Action, Command, Frame, ProtocolError, encode_keys};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::{Duration, SystemTime},
};

const SUPPORTED_BANK: u8 = 0;
/// The mouse sometimes answers with the old data right after a write.
const SETTLE: [Duration; 3] = [Duration::from_millis(50), Duration::from_millis(150), Duration::from_millis(400)];

fn backup(path: &Path, settings: &RawSettings) -> io::Result<()> {
    fs::create_dir_all(path)?;
    let id = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
    let destination = path.join(format!("{id}-{}.json", std::process::id()));
    let temp = destination.with_extension("tmp");
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        file.write_all(&serde_json::to_vec(settings)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, &destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

impl<T: Transport> Session<T> {
    fn authorize(&self) -> Result<(), DeviceError> {
        if !self.transport.writable() {
            return Err(DeviceError::ReadOnly);
        }
        if self.transport.vendor_running().map_err(DeviceError::VendorCheck)? {
            return Err(DeviceError::VendorRunning);
        }
        Ok(())
    }

    pub fn apply(&mut self, change: ConfigChange) -> Result<(), DeviceError> {
        self.authorize()?;
        let old = self.settings()?;
        let (_, keys) = old.decode()?;
        if old.selector != SUPPORTED_BANK || old.config.first() != Some(&SUPPORTED_BANK) {
            return Err(ProtocolError::Unsupported.into());
        }
        let records = &change.macros;
        for (key, previous) in change.keys.iter().zip(keys) {
            if let Some(Action::Macro { slot, .. } | Action::Repeat { slot, .. }) = key {
                if records.is_empty() {
                    if *key != previous {
                        return Err(ProtocolError::Unsupported.into());
                    }
                } else if usize::from(*slot) >= records.len() {
                    return Err(ProtocolError::Invalid("macro slot").into());
                }
            }
        }
        let budget = lingbao_protocol::Descriptor::decode(&old.descriptor)?.macro_bytes;
        let stream = lingbao_protocol::encode_macros(records, budget)?;
        let mut next = old.clone();
        change.config.encode_into(&mut next.config)?;
        encode_keys(&change.keys, &next.reference, &mut next.current)?;
        if old == next && stream.is_empty() {
            return Ok(());
        }
        if !self.backed_up {
            backup(&self.backups, &old).map_err(DeviceError::Backup)?;
            self.backed_up = true;
        }
        if !stream.is_empty() {
            self.send(Command::Begin, 0, &[]).map_err(|e| DeviceError::MacroUncertain(Box::new(e)))?;
            let uploaded = (|| {
                let limit = self.chunk_limit();
                for (i, chunk) in stream.chunks(limit).enumerate() {
                    self.send(Command::WriteMacros, (i * limit) as u16, chunk)?;
                }
                Ok(())
            })();
            let closed = self.send(Command::End, 0, &[]);
            uploaded.and(closed).map_err(|e| DeviceError::MacroUncertain(Box::new(e)))?;
        }
        self.write_with_rollback(&old, &next)
            .map_err(|e| if stream.is_empty() { e } else { DeviceError::MacroUncertain(Box::new(e)) })
    }

    fn write_with_rollback(&mut self, old: &RawSettings, next: &RawSettings) -> Result<(), DeviceError> {
        if let Err(cause) = self.write_verify(old, next) {
            // Do not retry an uncertain transfer or write through a lost link.
            let current = match cause {
                DeviceError::Mismatch => Ok(next.clone()),
                DeviceError::Protocol(ProtocolError::Status(_) | ProtocolError::UnexpectedFrame) => self.read_back(old),
                _ => return Err(DeviceError::Interrupted(Box::new(cause))),
            };
            if let Err(rollback) = current.and_then(|observed| self.write_verify(&observed, old)) {
                return Err(DeviceError::RecoveryFailed {
                    cause: Box::new(cause),
                    rollback: Box::new(rollback),
                });
            }
            return Err(match cause {
                DeviceError::Mismatch => DeviceError::VerifyFailed,
                other => other,
            });
        }
        Ok(())
    }

    fn send(&mut self, cmd: Command, offset: u16, data: &[u8]) -> Result<(), DeviceError> {
        self.authorize()?;
        let request = Frame::request(cmd, data.len() as u8, offset, data)?;
        // Never retry a write after timeout. It may already have executed.
        let reply = self.transport.exchange(&request, self.timeout())?;
        Frame::reply(&request, &reply)?;
        Ok(())
    }

    fn write_blocks(&mut self, from: &RawSettings, to: &RawSettings) -> Result<(), DeviceError> {
        for (cmd, before, after) in [
            (Command::WriteConfig, &from.config, &to.config),
            (Command::WriteMap, &from.current, &to.current),
        ] {
            if before == after {
                continue;
            }
            let limit = self.chunk_limit();
            for (i, chunk) in after.chunks(limit).enumerate() {
                let offset = u16::try_from(i * limit).map_err(|_| ProtocolError::Length)?;
                self.send(cmd, offset, chunk)?;
            }
        }
        Ok(())
    }

    fn write_verify(&mut self, from: &RawSettings, to: &RawSettings) -> Result<(), DeviceError> {
        self.send(Command::Begin, 0, &[])?;
        let written = self.write_blocks(from, to);
        // Close the sequence even after a failed block; the first error is the one to report.
        let closed = self.send(Command::End, 0, &[]);
        written.and(closed)?;
        for wait in SETTLE {
            if &self.read_back(to)? == to {
                return Ok(());
            }
            std::thread::sleep(wait);
        }
        if &self.read_back(to)? == to { Ok(()) } else { Err(DeviceError::Mismatch) }
    }

    fn read_back(&mut self, expected: &RawSettings) -> Result<RawSettings, DeviceError> {
        let actual = self.settings()?;
        if actual.descriptor != expected.descriptor || actual.selector != expected.selector || actual.reference != expected.reference {
            return Err(DeviceError::Disconnected);
        }
        Ok(actual)
    }
}
