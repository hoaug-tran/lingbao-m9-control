// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use protocol::{KEY_DELAY_MS, POLLING_HZ};

impl Control {
    pub(super) fn performance(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let c = self.draft.config;
        let hz = |v: u16| {
            if v == POLLING_HZ[POLLING_HZ.len() - 1] {
                format!("{v} Hz")
            } else {
                v.to_string()
            }
        };
        let ms = |v: u8| {
            if v == KEY_DELAY_MS[KEY_DELAY_MS.len() - 1] {
                format!("{v} ms")
            } else {
                v.to_string()
            }
        };
        column().gap(px(PANEL_GAP)).child(section(tr("DPI stages"))).child(self.dpi(cx)).child(
            column()
                .child(setting(
                    p,
                    tr("Polling rate, wireless"),
                    tr("8000 Hz drains the battery faster"),
                    known(
                        p,
                        c.wireless_hz.is_some(),
                        options(cx, "wireless", &POLLING_HZ, c.wireless_hz, hz, |s, v| s.draft.config.wireless_hz = Some(v)),
                    ),
                ))
                .child(setting(
                    p,
                    tr("Polling rate, wired"),
                    "",
                    known(
                        p,
                        c.wired_hz.is_some(),
                        options(cx, "wired", &POLLING_HZ, c.wired_hz, hz, |s, v| s.draft.config.wired_hz = Some(v)),
                    ),
                ))
                .child(setting(
                    p,
                    tr("Lift-off distance"),
                    tr("Lift higher than this and the cursor stops"),
                    known(
                        p,
                        c.lift_off_mm.is_some(),
                        options(
                            cx,
                            "lod",
                            &[1, 2],
                            c.lift_off_mm,
                            |v| format!("{v} mm"),
                            |s, v| s.draft.config.lift_off_mm = Some(v),
                        ),
                    ),
                ))
                .child(setting(
                    p,
                    tr("Button delay"),
                    tr("Raise it if a button double clicks"),
                    known(
                        p,
                        c.key_delay_ms.is_some(),
                        options(cx, "key-delay", &KEY_DELAY_MS, c.key_delay_ms, ms, |s, v| s.draft.config.key_delay_ms = Some(v)),
                    ),
                ))
                .child(setting(
                    p,
                    "Motion Sync",
                    tr("Syncs the sensor with every report"),
                    known(
                        p,
                        c.motion_sync.is_some(),
                        self.toggle(cx, "motion", "Motion Sync", c.motion_sync.unwrap_or(false), |s, v| {
                            s.draft.config.motion_sync = Some(v)
                        }),
                    ),
                ))
                .child(setting(
                    p,
                    tr("Angle snapping"),
                    tr("Best left off for shooters"),
                    known(
                        p,
                        c.linear_calibration.is_some(),
                        self.toggle(cx, "linear", tr("Angle snapping"), c.linear_calibration.unwrap_or(false), |s, v| {
                            s.draft.config.linear_calibration = Some(v)
                        }),
                    ),
                )),
        )
    }
}
