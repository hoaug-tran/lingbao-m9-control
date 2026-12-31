// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::{ConfigChange, DeviceError, FakeTransport, Session, Snapshot, monitor::Monitor};
use std::{
    panic,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender},
    thread,
    time::{Duration, Instant},
};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const SETTINGS_INTERVAL: Duration = Duration::from_secs(60);

pub enum DeviceCommand {
    Refresh,
    Apply(ConfigChange),
    Shutdown,
}

pub enum DeviceEvent {
    Updated(Box<Snapshot>),
    Applied(Result<(), DeviceError>),
    Restarted,
}

pub fn spawn_worker(backups: PathBuf, preview: Option<Snapshot>) -> (Sender<DeviceCommand>, Receiver<DeviceEvent>) {
    let (commands, requests) = mpsc::channel();
    // Leave room for an apply result and its refreshed snapshot when the UI is busy.
    let (events, updates) = mpsc::sync_channel(2);
    let startup = events.clone();
    if let Err(error) = thread::Builder::new().name("lingbao-device".into()).spawn(move || {
        while panic::catch_unwind(|| run(&requests, &events, &backups, preview.as_ref())).is_err() {
            if events.send(DeviceEvent::Restarted).is_err() {
                break;
            }
            thread::sleep(POLL_INTERVAL);
        }
    }) {
        let mut snapshot = Snapshot::default();
        snapshot.warn(lingbao_i18n::trf!("Could not read the mouse. Reopen the app. ({})", error));
        let _ = startup.send(DeviceEvent::Updated(Box::new(snapshot)));
    }
    (commands, updates)
}

fn run(requests: &Receiver<DeviceCommand>, events: &SyncSender<DeviceEvent>, backups: &Path, preview: Option<&Snapshot>) {
    let mut monitor = None;
    let mut replay = preview.and_then(|snapshot| {
        let fake = FakeTransport {
            raw: snapshot.raw.clone()?,
            battery: snapshot.battery?,
            vendor_running: snapshot.vendor_running,
            macros: Vec::new(),
            received: Vec::new(),
        };
        Some(Session::new(fake, snapshot.kind?, backups.to_owned()))
    });
    let mut refresh = true;
    let mut last_refresh = Instant::now();
    loop {
        if refresh {
            last_refresh = Instant::now();
        }
        let snapshot = if let Some(original) = preview {
            let mut snapshot = original.clone();
            if let Some(session) = &mut replay {
                snapshot.config = None;
                snapshot.keys = None;
                snapshot.battery = None;
                if let Err(error) = session
                    .battery()
                    .and_then(|battery| {
                        snapshot.battery = Some(battery);
                        session.settings()
                    })
                    .and_then(|raw| snapshot.set_settings(raw))
                {
                    snapshot.warn(error);
                }
            }
            snapshot
        } else {
            match sample(&mut monitor, backups, refresh) {
                Ok(snapshot) => snapshot,
                Err(error) => {
                    monitor = None;
                    let mut snapshot = Snapshot::default();
                    snapshot.warn(error);
                    snapshot
                }
            }
        };
        if events.send(DeviceEvent::Updated(Box::new(snapshot))).is_err() {
            break;
        }
        refresh = match requests.recv_timeout(POLL_INTERVAL) {
            Ok(DeviceCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(DeviceCommand::Refresh) => true,
            Err(RecvTimeoutError::Timeout) => last_refresh.elapsed() >= SETTINGS_INTERVAL,
            Ok(DeviceCommand::Apply(change)) => {
                let result = match &mut replay {
                    Some(session) => session.apply(change),
                    None if preview.is_some() => Err(DeviceError::Disconnected),
                    None => monitor.as_mut().map_or(Err(DeviceError::Disconnected), |active| active.apply(change)),
                };
                if events.send(DeviceEvent::Applied(result)).is_err() {
                    break;
                }
                true
            }
        };
    }
}

fn sample(monitor: &mut Option<Monitor>, backups: &Path, refresh: bool) -> Result<Snapshot, DeviceError> {
    match monitor {
        Some(active) => active,
        None => monitor.insert(Monitor::new(backups.to_owned())?),
    }
    .sample(refresh)
}
