// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_device::*;
use lingbao_protocol::*;
use std::{collections::VecDeque, fs, path::PathBuf, time::Duration};

fn backup_dir(name: &str) -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join(format!("{name}-{}", std::process::id()))
}

fn mouse() -> FakeTransport {
    // Capture lines 6, 8, 10, 16, 18, 20.
    let keys = vec![
        0x10, 1, 0, 0x10, 2, 0, 0x10, 4, 0, 0x10, 8, 0, 0x10, 16, 0, 0x13, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0x57, 0x61, 0x72, 0x6e,
    ];
    FakeTransport {
        raw: RawSettings {
            descriptor: vec![
                0xaa, 0x55, 0, 0, 1, 12, 24, 0, 1, 0x95, 0x33, 0x32, 0x90, 0x65, 0x64, 0, 1, 6, 1, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            selector: 0,
            config: CAPTURED_BLOCK.to_vec(),
            reference: keys.clone(),
            current: keys,
        },
        battery: BatteryStatus {
            percent: 54,
            state: ChargeState::Charging,
        },
        vendor_running: false,
        macros: Vec::new(),
        received: Vec::new(),
    }
}

fn change() -> ConfigChange {
    let mut config = DeviceConfig::captured();
    config.sleep_seconds = Some(300);
    let mut keys = DEFAULT_KEYS;
    keys[4] = Some(Action::Media(0xe9));
    ConfigChange {
        config,
        keys,
        macros: Vec::new(),
    }
}

#[derive(Default)]
struct Replies(VecDeque<Result<Report, DeviceError>>);

impl Transport for Replies {
    fn exchange(&mut self, _: &Report, _: Duration) -> Result<Report, DeviceError> {
        self.0.pop_front().expect("too many attempts")
    }
}

#[test]
fn rejects_stale_wrong_status_and_unlinked_reports() {
    let stale = Frame::request(Command::ReadConfig, 18, 56, &[]).unwrap();
    let empty = Frame::request(Command::Battery, 6, 0, &[]).unwrap();
    let mut bad = empty;
    bad[7] = 0xfe;
    let mut good = empty;
    good[8] = 54;
    let replies = Replies([Ok(stale), Ok(bad), Ok(good), Ok(empty)].into());
    let mut session = Session::new(replies, LinkKind::Wireless, PathBuf::new());
    assert_eq!(session.battery().unwrap().percent, 54);
    assert!(matches!(session.battery(), Err(DeviceError::Protocol(ProtocolError::Unreachable))));
}

#[test]
fn disconnect_after_three_timeouts() {
    let replies = Replies((0..3).map(|_| Err(DeviceError::Timeout)).collect());
    let mut session = Session::new(replies, LinkKind::Wireless, PathBuf::new());
    assert!(matches!(session.battery(), Err(DeviceError::Disconnected)));
    assert!(session.into_transport().0.is_empty());
}

#[derive(PartialEq)]
enum Fault {
    None,
    /// The first read after the write still answers with the old data.
    Stale,
    Mismatch,
    RepeatedMismatch,
    BadStatus,
    Unplug,
    VendorStarted,
}

struct Recorder {
    fake: FakeTransport,
    dir: PathBuf,
    fault: Fault,
    writes: Vec<(Command, u16, usize)>,
}

impl Recorder {
    fn open(name: &str, fault: Fault) -> Session<Self> {
        let dir = backup_dir(name);
        let recorder = Self {
            fake: mouse(),
            dir: dir.clone(),
            fault,
            writes: Vec::new(),
        };
        Session::new(recorder, LinkKind::Wireless, dir)
    }
}

impl Transport for Recorder {
    fn writable(&self) -> bool {
        true
    }
    fn vendor_running(&self) -> std::io::Result<bool> {
        Ok(self.fault == Fault::VendorStarted && !self.writes.is_empty())
    }
    fn exchange(&mut self, request: &Report, timeout: Duration) -> Result<Report, DeviceError> {
        let cmd = Frame::command(request)?;
        let len = Frame::parse(cmd, request)?.len();
        assert!(len <= WIRELESS_CHUNK);
        if matches!(cmd, Command::WriteConfig | Command::WriteMap) {
            let files: Vec<_> = fs::read_dir(&self.dir).unwrap().collect();
            assert_eq!(files.len(), 1);
            let file = files[0].as_ref().unwrap().path();
            assert_eq!(file.extension().unwrap(), "json");
            let backup: RawSettings = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            assert_eq!(backup, mouse().raw);
            self.writes.push((cmd, Frame::offset(request), len));
            if self.fault == Fault::Unplug && self.writes.len() > 1 {
                return Err(DeviceError::Disconnected);
            }
        }
        let mut reply = self.fake.exchange(request, timeout)?;
        if cmd == Command::ReadConfig && self.fault == Fault::Stale {
            let old = mouse().exchange(request, timeout)?;
            if old != reply {
                self.fault = Fault::None;
                return Ok(old);
            }
        }
        if cmd == Command::WriteConfig {
            match self.fault {
                Fault::Mismatch | Fault::RepeatedMismatch if Frame::offset(request) == 0 => {
                    self.fake.raw.config[2] ^= 1;
                    if self.fault == Fault::Mismatch {
                        self.fault = Fault::None;
                    }
                }
                Fault::BadStatus if self.writes.len() == 4 => reply[7] = 1,
                _ => (),
            }
        }
        Ok(reply)
    }
}

#[test]
fn backs_up_once_before_first_write_and_preserves_unmapped_data() {
    let mut session = Recorder::open("backup", Fault::None);
    session.apply(change()).unwrap();
    let mut second = change();
    second.keys[4] = Some(Action::Media(0xea));
    session.apply(second.clone()).unwrap();
    session.apply(second).unwrap();
    let recorder = session.into_transport();
    use Command::{WriteConfig, WriteMap};
    assert_eq!(
        recorder.writes,
        [
            (WriteConfig, 0, 24),
            (WriteConfig, 24, 24),
            (WriteConfig, 48, 24),
            (WriteConfig, 72, 2),
            (WriteMap, 0, 24),
            (WriteMap, 24, 12),
            (WriteMap, 0, 24),
            (WriteMap, 24, 12),
        ]
    );
    let mut expected = mouse().raw;
    expected.config[68..70].copy_from_slice(&300_u16.to_le_bytes());
    expected.current[12..15].copy_from_slice(&[0x30, 0xea, 0]);
    assert_eq!(recorder.fake.raw, expected);
    fs::remove_dir_all(recorder.dir).unwrap();
}

#[test]
fn a_late_answer_after_a_write_is_read_again() {
    let mut session = Recorder::open("stale", Fault::Stale);
    session.apply(change()).unwrap();
    let recorder = session.into_transport();
    assert!(recorder.fault == Fault::None);
    assert_eq!(recorder.writes.len(), 6);
    fs::remove_dir_all(recorder.dir).unwrap();
}

#[test]
fn mismatch_restores_and_rechecks_both_blocks() {
    let mut session = Recorder::open("rollback", Fault::Mismatch);
    assert!(matches!(session.apply(change()), Err(DeviceError::VerifyFailed)));
    let recorder = session.into_transport();
    assert_eq!(recorder.fake.raw, mouse().raw);
    fs::remove_dir_all(recorder.dir).unwrap();
}

#[test]
fn rejected_ack_restores_only_the_changed_block() {
    let mut session = Recorder::open("ack", Fault::BadStatus);
    assert!(matches!(session.apply(change()), Err(DeviceError::Protocol(ProtocolError::Status(1)))));
    let recorder = session.into_transport();
    assert!(recorder.writes.iter().all(|(cmd, ..)| *cmd == Command::WriteConfig));
    assert_eq!(recorder.fake.raw, mouse().raw);
    fs::remove_dir_all(recorder.dir).unwrap();
}

#[test]
fn failed_rollback_reports_both_errors_without_looping() {
    let mut session = Recorder::open("recovery", Fault::RepeatedMismatch);
    assert!(matches!(session.apply(change()),
        Err(DeviceError::RecoveryFailed { cause, rollback })
        if matches!((&*cause, &*rollback), (DeviceError::Mismatch, DeviceError::Mismatch))));
    let recorder = session.into_transport();
    assert_eq!(recorder.writes.len(), 12);
    fs::remove_dir_all(recorder.dir).unwrap();
}

#[test]
fn unplug_or_vendor_start_mid_write_never_reports_recovery() {
    for (name, fault, attempts) in [("unplug", Fault::Unplug, 2), ("vendor", Fault::VendorStarted, 1)] {
        let mut session = Recorder::open(name, fault);
        assert!(matches!(session.apply(change()), Err(DeviceError::Interrupted(_))));
        let recorder = session.into_transport();
        assert_eq!(recorder.writes.len(), attempts);
        fs::remove_dir_all(recorder.dir).unwrap();
    }
}

#[test]
fn vendor_read_only_and_backup_failure_prevent_writes() {
    let mut fake = mouse();
    fake.vendor_running = true;
    let dir = backup_dir("vendor-active");
    let mut session = Session::new(fake, LinkKind::Wired, dir.clone());
    assert!(matches!(session.apply(change()), Err(DeviceError::VendorRunning)));
    assert!(!dir.exists());
    let mut read_only = Session::new(Replies::default(), LinkKind::Wired, dir.clone());
    assert!(matches!(read_only.apply(change()), Err(DeviceError::ReadOnly)));
    fs::File::create_new(&dir).unwrap();
    let mut session = Session::new(mouse(), LinkKind::Wired, dir.clone());
    assert!(matches!(session.apply(change()), Err(DeviceError::Backup(_))));
    assert_eq!(session.into_transport().raw, mouse().raw);
    fs::remove_file(dir).unwrap();
}

#[test]
fn unknown_banks_and_new_macro_references_are_never_written() {
    let dir = backup_dir("unverified");
    let mut fake = mouse();
    fake.raw.selector = 1;
    let mut session = Session::new(fake, LinkKind::Wireless, dir.clone());
    assert!(matches!(session.apply(change()), Err(DeviceError::Protocol(ProtocolError::Unsupported))));
    let mut edit = change();
    edit.keys[1] = Some(Action::Macro { slot: 0, mode: 0 });
    let mut session = Session::new(mouse(), LinkKind::Wireless, dir.clone());
    assert!(matches!(session.apply(edit), Err(DeviceError::Protocol(ProtocolError::Unsupported))));
    assert!(!dir.exists());
}

#[test]
fn disconnected_preview_stays_offline() {
    let dir = backup_dir("offline");
    let (commands, events) = spawn_worker(dir.clone(), Some(Snapshot::default()));
    let receive = || events.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(matches!(receive(),DeviceEvent::Updated(s) if s.battery.is_none() && s.kind.is_none()));
    commands.send(DeviceCommand::Apply(change())).unwrap();
    assert!(matches!(receive(), DeviceEvent::Applied(Err(DeviceError::Disconnected))));
    assert!(!dir.exists());
    commands.send(DeviceCommand::Shutdown).unwrap();
}

#[test]
fn preview_worker_refreshes_after_apply_and_shuts_down() {
    let fake = mouse();
    let snapshot = Snapshot {
        kind: Some(LinkKind::Wireless),
        receiver_present: true,
        battery: Some(fake.battery),
        raw: Some(fake.raw),
        ..Default::default()
    };
    let dir = backup_dir("preview");
    let (commands, events) = spawn_worker(dir.clone(), Some(snapshot));
    let receive = || events.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(matches!(receive(),DeviceEvent::Updated(s) if s.config==Some(DeviceConfig::captured())));
    commands.send(DeviceCommand::Apply(change())).unwrap();
    assert!(matches!(receive(), DeviceEvent::Applied(Ok(()))));
    assert!(matches!(receive(),DeviceEvent::Updated(s) if s.config==Some(change().config) && s.keys==Some(change().keys)));
    commands.send(DeviceCommand::Refresh).unwrap();
    assert!(matches!(receive(),DeviceEvent::Updated(s) if s.battery==Some(fake.battery)));
    commands.send(DeviceCommand::Shutdown).unwrap();
    assert!(matches!(
        events.recv_timeout(Duration::from_secs(2)),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
    ));
    fs::remove_dir_all(dir).unwrap();
}
#[derive(Default)]
struct UploadRecorder {
    fake: Option<FakeTransport>,
    fail_macro: bool,
}
impl Transport for UploadRecorder {
    fn writable(&self) -> bool {
        true
    }
    fn vendor_running(&self) -> std::io::Result<bool> {
        Ok(false)
    }
    fn exchange(&mut self, request: &Report, timeout: Duration) -> Result<Report, DeviceError> {
        let fake = self.fake.as_mut().unwrap();
        if self.fail_macro && Frame::command(request)? == Command::WriteMacros {
            fake.received.push(*request);
            return Err(DeviceError::Timeout);
        }
        fake.exchange(request, timeout)
    }
}
fn macro_records() -> Vec<Vec<MacroEvent>> {
    let down = MacroEvent {
        delay_ms: 10,
        kind: MACRO_KEYBOARD,
        down: true,
        button: 4,
    };
    vec![(0..20).flat_map(|_| [down, MacroEvent { down: false, ..down }]).collect()]
}

#[test]
fn macro_upload_precedes_config_and_map_for_both_chunk_limits() {
    for (name, kind, limit) in [
        ("macro-wired", LinkKind::Wired, WIRED_CHUNK),
        ("macro-wireless", LinkKind::Wireless, WIRELESS_CHUNK),
    ] {
        let dir = backup_dir(name);
        let records = macro_records();
        let mut edit = change();
        edit.config.stages[2].x = Some(1650);
        edit.config.stages[2].y = Some(1650);
        edit.keys[4] = Some(Action::Macro { slot: 0, mode: 1 });
        edit.macros = records.clone();
        let mut session = Session::new(mouse(), kind, dir.clone());
        session.apply(edit.clone()).unwrap();
        // A macro edit must upload again even when config and map already match.
        session.apply(edit).unwrap();
        let fake = session.into_transport();
        assert_eq!(decode_macros(&fake.macros).unwrap(), records);
        assert_eq!(&fake.raw.current[12..15], &[0x70, 0, 1]);
        assert_eq!(&fake.raw.config[1..10], &mouse().raw.config[1..10]);
        let writes = fake.received.iter().filter(|r| !Frame::command(r).unwrap().is_read()).collect::<Vec<_>>();
        assert_eq!(Frame::command(writes[0]).unwrap(), Command::Begin);
        let chunks = writes
            .iter()
            .skip(1)
            .take_while(|r| Frame::command(r).unwrap() == Command::WriteMacros)
            .collect::<Vec<_>>();
        assert!(chunks.len() > 1);
        let mut bytes = Vec::new();
        for (i, r) in chunks.iter().enumerate() {
            assert_eq!(Frame::offset(r) as usize, i * limit);
            let data = Frame::parse(Command::WriteMacros, **r).unwrap();
            assert!(data.len() <= limit);
            bytes.extend_from_slice(data);
        }
        assert_eq!(decode_macros(&bytes).unwrap(), records);
        assert_eq!(Frame::command(writes[chunks.len() + 1]).unwrap(), Command::End);
        assert_eq!(Frame::command(writes[chunks.len() + 2]).unwrap(), Command::Begin);
        let map_index = writes.iter().position(|r| Frame::command(r).unwrap() == Command::WriteMap).unwrap();
        assert!(map_index > chunks.len() + 2);
        assert_eq!(
            writes.iter().filter(|r| Frame::command(r).unwrap() == Command::WriteMacros).count(),
            chunks.len() * 2
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
#[test]
fn unknown_macro_is_preserved_during_dpi_only_write() {
    let mut fake = mouse();
    fake.raw.current[9..12].copy_from_slice(&[0x70, 7, 2]);
    let (config, keys) = fake.raw.decode().unwrap();
    let mut config = config;
    config.stages[0].x = Some(450);
    let edit = ConfigChange {
        config,
        keys,
        macros: Vec::new(),
    };
    let dir = backup_dir("unknown-macro");
    let mut session = Session::new(fake, LinkKind::Wireless, dir.clone());
    session.apply(edit).unwrap();
    assert_eq!(&session.into_transport().raw.current[9..12], &[0x70, 7, 2]);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn budget_invalid_events_slots_and_left_click_fail_before_begin() {
    let base = change();
    let mut invalid = Vec::new();
    let mut budget = base.clone();
    budget.macros = vec![vec![macro_records()[0][0]; MAX_EVENTS]; 4];
    budget.keys[1] = Some(Action::Macro { slot: 0, mode: 0 });
    invalid.push(budget);
    let mut slot = base.clone();
    slot.macros = macro_records();
    slot.keys[1] = Some(Action::Macro { slot: 1, mode: 0 });
    invalid.push(slot);
    let mut event = base.clone();
    event.macros = vec![vec![MacroEvent {
        kind: 0xff,
        ..macro_records()[0][0]
    }]];
    invalid.push(event);
    let mut left = base;
    left.keys[0] = Some(Action::Mouse(2));
    invalid.push(left);
    for (i, edit) in invalid.into_iter().enumerate() {
        let dir = backup_dir(&format!("preflight-{i}"));
        let mut session = Session::new(mouse(), LinkKind::Wireless, dir.clone());
        let error = session.apply(edit).unwrap_err();
        if i == 0 {
            assert!(error.to_string().contains("3072"));
        }
        assert!(session.into_transport().received.iter().all(|r| Frame::command(r).unwrap().is_read()));
        assert!(!dir.exists());
    }
}
#[test]
fn failed_macro_upload_never_writes_map_or_retries() {
    let dir = backup_dir("macro-failed");
    let mut edit = change();
    edit.macros = macro_records();
    edit.keys[1] = Some(Action::Macro { slot: 0, mode: 0 });
    let recorder = UploadRecorder {
        fake: Some(mouse()),
        fail_macro: true,
    };
    let mut session = Session::new(recorder, LinkKind::Wireless, dir.clone());
    assert!(matches!(session.apply(edit), Err(DeviceError::MacroUncertain(cause)) if matches!(*cause,DeviceError::Timeout)));
    let fake = session.into_transport().fake.unwrap();
    let commands = fake.received.iter().map(|r| Frame::command(r).unwrap()).collect::<Vec<_>>();
    assert_eq!(commands.iter().filter(|c| **c == Command::WriteMacros).count(), 1);
    assert!(!commands.contains(&Command::WriteMap));
    assert!(!commands.contains(&Command::WriteConfig));
    assert_eq!(fake.raw, mouse().raw);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn active_stage_write_changes_only_stage_byte() {
    let fake = mouse();
    let before = fake.raw.clone();
    let (mut config, keys) = before.decode().unwrap();
    config.active_stage = Some(3);
    let dir = backup_dir("tray-stage-only");
    let mut session = Session::new(fake, LinkKind::Wireless, dir.clone());
    session
        .apply(ConfigChange {
            config,
            keys,
            macros: Vec::new(),
        })
        .unwrap();
    let actual = session.into_transport();
    assert_eq!(actual.raw.current, before.current);
    assert!(actual.macros.is_empty());
    assert_eq!(
        actual
            .raw
            .config
            .iter()
            .zip(&before.config)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect::<Vec<_>>(),
        vec![12]
    );
    fs::remove_dir_all(dir).unwrap();
}
