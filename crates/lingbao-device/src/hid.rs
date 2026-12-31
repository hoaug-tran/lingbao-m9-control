// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{DeviceError, LinkKind, Transport};
use hidapi::HidDevice;
use lingbao_protocol::{Frame, ProtocolError, REPORT_LEN, Report};
use std::time::{Duration, Instant};

const MAX_UNRELATED: usize = 32;

pub(crate) struct Hid(pub HidDevice, pub LinkKind);

impl Transport for Hid {
    fn writable(&self) -> bool {
        true
    }

    fn exchange(&mut self, request: &Report, timeout: Duration) -> Result<Report, DeviceError> {
        // Only canonical, zero-padded known commands can ever reach the device.
        Frame::canonical(request)?;
        let mut reply = [0; REPORT_LEN];
        // A late identical response has no sequence number. Discard already queued reports.
        for i in 0..MAX_UNRELATED {
            if self.0.read_timeout(&mut reply, 0)? == 0 {
                break;
            }
            if i + 1 == MAX_UNRELATED {
                return Err(ProtocolError::UnexpectedFrame.into());
            }
        }
        if self.0.write(request)? != REPORT_LEN {
            return Err(DeviceError::Disconnected);
        }
        let start = Instant::now();
        for _ in 0..MAX_UNRELATED {
            let remaining = timeout.saturating_sub(start.elapsed()).as_millis();
            if remaining == 0 {
                break;
            }
            let len = self.0.read_timeout(&mut reply, i32::try_from(remaining).unwrap_or(i32::MAX))?;
            if len == 0 {
                break;
            }
            match self.1.reply(request, &reply[..len]) {
                Ok(_) => return Ok(reply),
                Err(ProtocolError::UnexpectedFrame | ProtocolError::Length) => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(DeviceError::Timeout)
    }
}
