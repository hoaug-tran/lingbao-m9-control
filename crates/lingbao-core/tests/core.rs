// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_core::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn sample(minute: u64, percent: u8, state: ChargeState) -> Reading {
    Reading {
        at: minute * 60,
        percent,
        state,
        cell: "Pin A".into(),
    }
}

fn series(minutes: u64, state: ChargeState, percent: impl Fn(u64) -> u8) -> History {
    let mut history = History::default();
    for minute in 0..=minutes {
        history.push(sample(minute, percent(minute), state));
    }
    history
}

#[test]
fn estimates_use_only_continuous_observations_in_the_current_direction() {
    let mut history = series(60, ChargeState::Idle, |m| 50 - (m / 6) as u8);
    let estimate_now = estimate(&history).unwrap();
    assert_eq!(estimate_now.hours_left, 4.0);
    assert_eq!(estimate_now.percent_per_hour, -10.0);
    history.push(sample(66, 39, ChargeState::Idle));
    assert!(estimate(&history).is_none());
    history.push(sample(65, 38, ChargeState::Idle));
    assert_eq!(history.runs().count(), 3);
    assert!(estimate(&history).is_none());
    let mut charging = series(9, ChargeState::Charging, |m| 40 + m as u8);
    assert!(estimate(&charging).is_none());
    charging.push(sample(10, 50, ChargeState::Charging));
    assert_eq!(estimate(&charging).unwrap().percent_per_hour, 60.0);
    charging.interrupt();
    assert!(estimate(&charging).is_none());
    charging.push(sample(11, 51, ChargeState::Charging));
    assert!(estimate(&charging).is_none());
    assert!(estimate(&series(20, ChargeState::Idle, |_| 50)).is_none());
    assert!(estimate(&series(20, ChargeState::Charging, |m| 50 - m as u8)).is_none());
}

#[test]
fn alerts_have_hysteresis_and_do_not_spam_when_charging() {
    let mut alerts = Alerts::new(20, 95);
    let mut observe = |percent, state| alerts.evaluate(&sample(0, percent, state));
    assert_eq!(observe(20, ChargeState::Idle), Some(Alert::Low));
    assert_eq!(observe(19, ChargeState::Idle), None);
    assert_eq!(observe(25, ChargeState::Charging), None);
    assert_eq!(observe(18, ChargeState::Idle), None);
    assert_eq!(observe(26, ChargeState::Charging), None);
    assert_eq!(observe(18, ChargeState::Charging), None);
    assert_eq!(observe(18, ChargeState::Idle), Some(Alert::Low));
    assert_eq!(observe(95, ChargeState::Charging), Some(Alert::Full));
    assert_eq!(observe(100, ChargeState::Full), None);
    assert_eq!(observe(94, ChargeState::Charging), None);
    assert_eq!(observe(96, ChargeState::Charging), None);
    assert_eq!(observe(89, ChargeState::Idle), None);
    assert_eq!(observe(98, ChargeState::Charging), Some(Alert::Full));
}

#[test]
fn cell_verdict_is_specific_to_the_cell_and_excludes_gaps_and_top_off() {
    let mut history = series(19, ChargeState::Charging, |_| 60);
    assert_eq!(cell_test(&history, "Pin A").verdict, Verdict::Collecting);
    history.push(sample(20, 60, ChargeState::Charging));
    let report = cell_test(&history, "Pin A");
    assert_eq!(report.verdict, Verdict::CheckContacts);
    assert_eq!(report.charging_secs, 1200);
    history.push(sample(21, 61, ChargeState::Charging));
    assert_eq!(cell_test(&history, "Pin A").verdict, Verdict::Charging);
    for minute in 22..=52 {
        let mut next = sample(minute, 95, ChargeState::Charging);
        next.cell = "Pin B".into();
        history.push(next);
    }
    assert_eq!(cell_test(&history, "Pin A").charged, 1);
    assert_eq!(cell_test(&history, "Pin B").verdict, Verdict::Collecting);
    history.push(sample(60, 42, ChargeState::Idle));
    history.push(sample(61, 41, ChargeState::Idle));
    assert_eq!(cell_test(&history, "Pin A").discharged, 1);
    let mut interrupted = series(10, ChargeState::Charging, |_| 32);
    interrupted.interrupt();
    for minute in 11..=21 {
        interrupted.push(sample(minute, 32, ChargeState::Charging));
    }
    assert_eq!(cell_test(&interrupted, "Pin A").verdict, Verdict::Collecting);
}

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/core-tests");
        fs::create_dir_all(&root).unwrap();
        let dir = root.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn settings_quarantine_corruption_and_keep_original_bytes() {
    let dir = TestDir::new();
    let path = dir.0.join("settings.json");
    for bad in ["{", r#"{"low":98,"full":99}"#] {
        fs::write(&path, bad).unwrap();
        let StoreError::Corrupt(aside) = Settings::load(&dir.0).unwrap_err() else {
            panic!("corruption should be visible");
        };
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(aside).unwrap(), bad);
        assert_eq!(Settings::load(&dir.0).unwrap(), Settings::default());
    }
    let mut settings = Settings {
        cell: "Pin dự phòng".into(),
        ..Settings::default()
    };
    settings.save(&dir.0).unwrap();
    settings.low = 15;
    settings.save(&dir.0).unwrap();
    assert_eq!(Settings::load(&dir.0).unwrap(), settings);
    settings.low = settings.full;
    assert!(settings.save(&dir.0).is_err());
    assert_eq!(Settings::load(&dir.0).unwrap().low, 15);
}

#[test]
fn profile_round_trip_refuses_invalid_names_collisions_and_broken_imports() {
    let dir = TestDir::new();
    let store = ProfileStore::new(&dir.0);
    for bad in ["", "  ", "../escape", "a:b", "x.", "aux.txt", "COM1", "LPT²", "x\n=", "=cmd", "a,b"] {
        assert!(!valid_name(bad));
        assert!(store.save(bad, &42).is_err());
    }
    let name = "Công việc";
    store.save(name, &42).unwrap();
    assert!(store.save(name, &0).is_err());
    assert_eq!(store.load::<u8>(name).unwrap(), 42);
    store.update(name, &43).unwrap();
    assert!(store.update("Missing", &43).is_err());
    assert_eq!(store.list().unwrap(), [name]);
    let export = dir.0.join("export.json");
    store.export::<u8>(name, &export).unwrap();
    assert!(store.export::<u8>(name, &export).is_err());
    let other = ProfileStore::new(dir.0.join("other"));
    assert_eq!(other.import::<u8>(&export).unwrap(), name);
    assert_eq!(other.load::<u8>(name).unwrap(), 43);
    assert!(other.import::<u8>(&export).is_err());
    for bad in [
        r#"{"version":1,"name":"..","data":3}"#,
        r#"{"version":1,"name":"A","data":256}"#,
        r#"{"version":2,"name":"A","data":3}"#,
        "not json",
    ] {
        fs::write(&export, bad).unwrap();
        assert!(other.import::<u8>(&export).is_err());
        assert_eq!(fs::read_to_string(&export).unwrap(), bad);
    }
    assert_eq!(other.list().unwrap(), [name]);
}

#[test]
fn persisted_history_preserves_disconnects_and_unknown_states_without_duplicates() {
    let dir = TestDir::new();
    let mut history = series(12, ChargeState::Idle, |m| 74 - m as u8);
    let at_end = history.last().unwrap().clone();
    assert!(!history.push(at_end));
    history.interrupt();
    history.push(sample(13, 61, ChargeState::Idle));
    history.push(sample(14, 60, ChargeState::Unknown(255)));
    history.save(&dir.0).unwrap();
    let loaded = History::load(&dir.0).unwrap();
    assert_eq!(loaded.readings(), history.readings());
    assert_eq!(loaded.runs().count(), 3);
    assert!(estimate(&loaded).is_none());
    fs::write(dir.0.join("battery.csv"), b"1,123,0,Pin A").unwrap();
    assert!(matches!(History::load(&dir.0), Err(StoreError::Corrupt(_))));
}

#[test]
fn log_survives_restart_and_diagnostics_distinguish_receiver_from_mouse() {
    let dir = TestDir::new();
    log_event(&dir.0, 12, "Mất kết nối · 43%").unwrap();
    log_event(&dir.0, 14, "Đã kết nối\nqua dây").unwrap();
    assert_eq!(recent_log(&dir.0).unwrap(), ["14\tĐã kết nối qua dây", "12\tMất kết nối · 43%"]);
    let mut snapshot = Snapshot {
        receiver: Some(true),
        drops: 1,
        ..Snapshot::default()
    };
    let unlinked = diagnose(&snapshot);
    assert!(unlinked.iter().any(|f| f.severity == Severity::Critical && f.title.contains("2.4 GHz")));
    snapshot.wired = true;
    snapshot.linked = true;
    assert!(!diagnose(&snapshot).iter().any(|f| f.severity == Severity::Critical));
}

#[test]
fn macro_library_round_trip_merges_conflicts_and_quarantines_corruption() {
    let dir = TestDir::new();
    let event = lingbao_protocol::MacroEvent {
        delay_ms: 5,
        kind: lingbao_protocol::MACRO_KEYBOARD,
        down: true,
        button: 4,
    };
    let seq = lingbao_core::Sequence {
        name: "Combo".into(),
        events: vec![event],
    };
    let mut library = lingbao_core::MacroLibrary::default();
    assert_eq!(library.merge(&seq).unwrap(), 0);
    assert_eq!(library.merge(&seq).unwrap(), 0);
    let mut other = seq.clone();
    other.events[0].button = 5;
    assert_eq!(library.merge(&other).unwrap(), 1);
    assert_eq!(library.sequences[1].name, "Combo (2)");
    library.uploaded = vec![seq];
    library.save(&dir.0).unwrap();
    assert_eq!(lingbao_core::MacroLibrary::load(&dir.0).unwrap(), library);
    std::fs::write(dir.0.join("macros.json"), b"broken").unwrap();
    assert!(matches!(lingbao_core::MacroLibrary::load(&dir.0), Err(StoreError::Corrupt(_))));
    assert!(!dir.0.join("macros.json").exists());
}

#[test]
fn old_profile_config_with_lighting_loads() {
    use lingbao_protocol::DeviceConfig;
    let config = DeviceConfig::captured();
    let mut json = serde_json::to_value(config).unwrap();
    json["lighting"] = serde_json::json!({"effect":3,"brightness":4,"speed":4,"rgb":[255,255,255]});
    assert_eq!(serde_json::from_value::<DeviceConfig>(json).unwrap(), config);
}

#[test]
fn interrupted_macro_upload_does_not_restore_stale_slots() {
    let dir = TestDir::new();
    let sequence = lingbao_core::Sequence {
        name: "Keep".into(),
        events: Vec::new(),
    };
    let library = lingbao_core::MacroLibrary {
        sequences: vec![sequence.clone()],
        uploaded: vec![sequence.clone()],
        upload_pending: true,
    };
    library.save(&dir.0).unwrap();
    let loaded = lingbao_core::MacroLibrary::load(&dir.0).unwrap();
    assert!(loaded.uploaded.is_empty());
    assert!(loaded.upload_pending);
    assert_eq!(loaded.sequences, vec![sequence]);
}
#[test]
fn charging_counter_preserves_recent_level_until_it_catches_up() {
    let mut history = History::default();
    history.push(sample(0, 83, ChargeState::Idle));
    history.push(Reading {
        at: 27,
        ..sample(0, 0, ChargeState::Charging)
    });
    for minute in 1..=13 {
        history.push(sample(minute, 0, ChargeState::Charging));
    }
    for minute in 14..=25 {
        history.push(sample(minute, (minute - 13) as u8 * 6, ChargeState::Charging));
    }
    let last = history.last().unwrap();
    assert_eq!(history.charge_trust(last), ChargeTrust::Previous(83));
    assert_eq!(history.charge_trust(last).percent(last.percent), 83);
    assert!(estimate(&history).is_none());
    assert_eq!(cell_test(&history, "Pin A"), CellTest::default());
    assert_eq!(cell_test(&history.since(60, "Pin A"), "Pin A"), CellTest::default());
    assert_eq!(history.trusted_runs().count(), 1);
    assert_eq!(Alerts::new(20, 60).evaluate_history(&history), None);
    let dir = TestDir::new();
    history.save(&dir.0).unwrap();
    history = History::load(&dir.0).unwrap();
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Previous(83));
    assert!(history.readings().iter().any(|r| r.state == ChargeState::Charging && r.percent == 0));
    history.push(sample(26, 83, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Trusted);
    assert_eq!(Alerts::new(20, 80).evaluate_history(&history), Some(Alert::Full));
    history.push(sample(27, 82, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Trusted);
    history.push(sample(28, 0, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::InitialZero { seconds: 0 });
}

#[test]
fn charging_without_recent_baseline_excludes_zero_and_respects_cell_and_time() {
    let mut history = History::default();
    history.push(sample(0, 83, ChargeState::Idle));
    history.push(sample(31, 0, ChargeState::Charging));
    for minute in 32..=61 {
        history.push(sample(minute, 0, ChargeState::Charging));
    }
    assert_eq!(
        history.charge_trust(history.last().unwrap()),
        ChargeTrust::InitialZero {
            seconds: ZERO_CHARGE_WARNING_SECS
        }
    );
    assert_eq!(cell_test(&history, "Pin A"), CellTest::default());
    assert!(estimate(&history).is_none());
    history.push(sample(62, 1, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Trusted);
    assert_eq!(cell_test(&history, "Pin A").charging_secs, 0);
    let mut other = sample(63, 0, ChargeState::Charging);
    other.cell = "Pin B".into();
    history.push(other);
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::InitialZero { seconds: 0 });
    let mut boundary = History::default();
    boundary.push(sample(0, 83, ChargeState::Idle));
    boundary.push(sample(30, 82, ChargeState::Charging));
    assert_eq!(boundary.charge_trust(boundary.last().unwrap()), ChargeTrust::Previous(83));
    boundary.push(sample(31, 82, ChargeState::Idle));
    boundary.push(sample(32, 80, ChargeState::Charging));
    assert_eq!(boundary.charge_trust(boundary.last().unwrap()), ChargeTrust::Previous(82));
}

#[test]
fn legacy_cells_load_exactly_and_unused_accidental_defaults_are_removed() {
    let dir = TestDir::new();
    fs::write(dir.0.join("settings.json"), r#"{"cell":"Pin A"}"#).unwrap();
    let loaded = Settings::load(&dir.0).unwrap();
    assert_eq!(loaded.cells, ["Pin A"]);
    let mut old = Settings {
        cell: "Pin A".into(),
        cells: vec!["Battery A".into(), "Battery B".into(), "Pin A".into()],
        ..Settings::default()
    };
    let mut history = History::default();
    history.push(sample(0, 80, ChargeState::Idle));
    old.remove_unused_default_cells(&history);
    assert_eq!(old.cells, ["Pin A"]);
    old.cells.push("Battery B".into());
    old.cell_tests.insert("Battery B".into(), 0);
    old.remove_unused_default_cells(&history);
    assert_eq!(old.cells, ["Pin A", "Battery B"]);
    assert_eq!(Settings::load(&dir.0.join("missing")).unwrap().cells, ["Battery A", "Battery B"]);
}

#[test]
fn suspend_title_names_only_the_enabled_power_source() {
    for (ac, dc, title) in [
        (true, false, "Windows cuts power to USB when plugged in"),
        (false, true, "Windows cuts power to USB on battery"),
        (true, true, "Windows cuts power to USB"),
    ] {
        let findings = diagnose(&Snapshot {
            suspend_ac: Some(ac),
            suspend_dc: Some(dc),
            ..Snapshot::default()
        });
        assert!(findings.iter().any(|finding| finding.title == title));
    }
}
#[test]
fn charging_trust_survives_gaps_reconnects_and_unsaved_observations() {
    let mut history = History::default();
    history.push(sample(0, 83, ChargeState::Idle));
    let plugged = sample(1, 0, ChargeState::Charging);
    assert_eq!(history.charge_trust(&plugged), ChargeTrust::Previous(83));
    history.push(plugged);
    history.interrupt();
    history.push(sample(45, 20, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Previous(83));
    assert_eq!(history.trusted_runs().count(), 1);
    assert!(history.since(120, "Pin A").readings().is_empty());
    history.push(sample(46, 83, ChargeState::Charging));
    for minute in 47..=56 {
        history.push(sample(minute, 83 + (minute - 46) as u8, ChargeState::Charging));
    }
    assert_eq!(estimate(&history).unwrap().percent_per_hour, 60.0);
    assert_eq!(cell_test(&history.since(45 * 60, "Pin A"), "Pin A").charged, 10);
    history.interrupt();
    assert!(estimate(&history).is_none());
    history.push(sample(57, 94, ChargeState::Charging));
    assert!(estimate(&history).is_none());
}

#[test]
fn full_reading_is_a_trusted_baseline_for_next_charge() {
    let mut history = History::default();
    history.push(sample(0, 95, ChargeState::Full));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Trusted);
    history.push(sample(1, 0, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Previous(95));
    assert!(estimate(&history).is_none());
    assert_eq!(cell_test(&history, "Pin A"), CellTest::default());
    history.push(sample(2, 95, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Trusted);
    history.push(sample(3, 96, ChargeState::Full));
    history.push(sample(4, 0, ChargeState::Charging));
    assert_eq!(history.charge_trust(history.last().unwrap()), ChargeTrust::Previous(96));
}
