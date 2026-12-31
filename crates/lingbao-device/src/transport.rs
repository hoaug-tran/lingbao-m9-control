// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::DeviceError;
use lingbao_protocol::Report;
use std::time::Duration;

pub trait Transport {
    fn exchange(&mut self, request: &Report, timeout: Duration) -> Result<Report, DeviceError>;

    fn writable(&self) -> bool {
        false
    }

    fn vendor_running(&self) -> std::io::Result<bool> {
        crate::vendor_running()
    }
}
