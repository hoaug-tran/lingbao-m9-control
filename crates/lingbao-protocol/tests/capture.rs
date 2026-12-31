// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_protocol::*;

#[test]
fn receiver_battery_has_no_echoed_length_or_sum() {
    let request = Frame::request(Command::Battery, 6, 0, &[]).unwrap();
    let mut reply = [0; REPORT_LEN];
    reply[..9].copy_from_slice(&[4, 0, 0, 0x1a, 0, 0, 0, 0, 0x60]);
    let data = Frame::wireless_reply(&request, &reply).unwrap();
    assert_eq!(BatteryStatus::decode(data).unwrap().percent, 96);
    assert!(Frame::reply(&request, &reply).is_err());
    assert!(Frame::wireless_reply(&request, &reply[..63]).is_err());
    for field in [0, 1, 2, 3, 4, 5, 6, 7] {
        reply[field] ^= 1;
        assert!(Frame::wireless_reply(&request, &reply).is_err());
        reply[field] ^= 1;
    }
}

#[test]
fn battery_vectors() {
    let packet = Frame::request(Command::Battery, 6, 0, &[]).unwrap();
    assert_eq!(&packet[..5], &[4, 0x20, 0, 0x1a, 6]);
    let mut reply = packet;
    reply[8..14].copy_from_slice(&[0x2b, 1, 0, 0, 0, 0]);
    reply[14..].fill(0xab);
    let data = Frame::parse(Command::Battery, &reply).unwrap();
    assert_eq!(
        BatteryStatus::decode(data),
        Ok(BatteryStatus {
            percent: 43,
            state: ChargeState::Charging
        })
    );
    assert!(BatteryStatus::decode(&[101, 1, 0, 0, 0, 0]).is_err());
    assert!(BatteryStatus::decode(&[0; 6]).is_err());
    assert_eq!(BatteryStatus::decode(&[0, 1, 0, 0, 0, 0]).unwrap().percent, 0);
    assert!(Frame::parse(Command::Battery, &reply[..63]).is_err());
    for status in [0xff, 0xfe] {
        reply[7] = status;
        assert_eq!(Frame::parse(Command::Battery, &reply), Err(ProtocolError::Unreachable));
    }
}

#[test]
fn config_round_trip() {
    // Captured in two replies. The tail of the second one repeats old bytes and is left out.
    let hex =
        "000304000001ffffff0002030200010790019001ff00000100200320030000ff010040064006ff00ff0100800c800c00ff00010000190019ffff0001009065906500ffff000002000000";
    let mut block: Vec<_> = (0..hex.len()).step_by(2).map(|n| u8::from_str_radix(&hex[n..n + 2], 16).unwrap()).collect();
    let mut config = DeviceConfig::decode(&block).unwrap();
    assert_eq!(config, DeviceConfig::captured());
    assert_eq!(config.stages[4].x, Some(6400));
    assert_eq!(config.stages[5].y, Some(26000));
    assert_eq!(config.sleep_seconds, Some(0));
    let original = block.clone();
    config.encode_into(&mut block).unwrap();
    assert_eq!(block, original);
    config.stages[0].x = Some(500);
    config.sleep_seconds = Some(300);
    config.encode_into(&mut block).unwrap();
    assert_eq!(&block[15..20], &[7, 244, 1, 144, 1]);
    assert_eq!(&block[68..70], &[44, 1]);
    assert_eq!(DeviceConfig::decode(&block).unwrap(), config);
}

#[test]
fn reject_stale_chunks_and_invalid_requests() {
    let request = Frame::request(Command::ReadConfig, 18, 56, &[]).unwrap();
    let earlier = Frame::request(Command::ReadConfig, 56, 0, &[]).unwrap();
    assert!(Frame::reply(&request, &earlier).is_err());
    assert!(Frame::request(Command::ReadConfig, 57, 0, &[]).is_err());
    assert!(Frame::request(Command::Battery, 6, 0, &[1]).is_err());
    assert!(Frame::request(Command::WriteConfig, 24, 0, &[1; 23]).is_err());
}

#[test]
fn hid_gate_rejects_control_write_and_noncanonical_reads() {
    for opcode in [0x01, 0x02, 0x06, 0x09, 0x0b, 0x12, 0x15, 0x17, 0x1c, 0x27, 0xff] {
        let mut request = [0; REPORT_LEN];
        request[..4].copy_from_slice(&[4, opcode, 0, opcode]);
        assert!(Frame::read_request(&request).is_err());
    }
    for cmd in [Command::WriteConfig, Command::WriteMap] {
        let request = Frame::request(cmd, 3, 0, &[0; 3]).unwrap();
        assert!(Frame::read_request(&request).is_err());
    }
    let mut request = Frame::request(Command::Battery, 6, 0, &[]).unwrap();
    assert_eq!(Frame::read_request(&request), Ok(Command::Battery));
    request[63] = 1;
    request[1] += 1;
    assert!(Frame::read_request(&request).is_err());
}

#[test]
fn unknown_values_stay_opaque_when_editing_another_setting() {
    let mut block = CAPTURED_BLOCK;
    block[10] = 0xff;
    let mut settings = DeviceConfig::decode(&block).unwrap();
    assert_eq!(settings.wireless_hz, None);
    settings.motion_sync = Some(true);
    settings.encode_into(&mut block).unwrap();
    assert_eq!(block[10], 0xff);
    assert_eq!(block[71], 1);
    let original = block;
    settings.wireless_hz = Some(500);
    assert_eq!(settings.encode_into(&mut block), Err(ProtocolError::Unsupported));
    assert_eq!(block, original);
}

#[test]
fn offline_macro_stream_bounds_and_event_layout() {
    let event = MacroEvent {
        delay_ms: 500,
        kind: MACRO_KEYBOARD,
        down: true,
        button: 4,
    };
    let records = [vec![event]];
    let bytes = encode_macros(&records, 26).unwrap();
    assert_eq!(&bytes[..6], &[0xaa, 0x55, 26, 0, 1, 0]);
    assert_eq!(&bytes[16..], &[18, 0, 1, 0, 0, 0, 0xf4, 1, 0x8a, 4]);
    assert_eq!(decode_macros(&bytes).unwrap(), records);
    assert!(encode_macros(&records, 25).is_err());
    for end in 0..bytes.len() {
        assert!(decode_macros(&bytes[..end]).is_err());
    }
    for index in [4, 16, 18] {
        let mut invalid = bytes.clone();
        invalid[index..index + 2].fill(0xff);
        assert!(decode_macros(&invalid).is_err());
    }
}

#[test]
fn lighting_is_opaque_and_legacy_profile_config_still_loads() {
    let mut raw = CAPTURED_BLOCK;
    raw[1..10].copy_from_slice(&[251, 252, 253, 254, 255, 21, 22, 23, 24]);
    let before = raw;
    let mut config = DeviceConfig::decode(&raw).unwrap();
    config.motion_sync = Some(true);
    config.encode_into(&mut raw).unwrap();
    assert_eq!(&raw[1..10], &before[1..10]);
    for modifier in 0..=15 {
        for key in (4..=0x31).chain(0x33..=0x63) {
            let action = Action::Keyboard { modifier, key };
            assert_eq!(Action::decode(action.encode().unwrap()), Some(action));
        }
    }
    assert!(Action::Keyboard { modifier: 15, key: 0 }.validate().is_ok());
    assert!(Action::Keyboard { modifier: 0, key: 0 }.validate().is_err());
    assert_eq!(Action::decode([0x20, 0x10, 0x16]), Some(Action::Office(0x16)));
}

#[test]
fn old_opaque_events_preserve_bytes_and_zero_movement() {
    let records = vec![vec![
        MacroEvent {
            delay_ms: 11,
            kind: 3,
            down: true,
            button: 0,
        },
        MacroEvent {
            delay_ms: 0,
            kind: MACRO_VERTICAL,
            down: false,
            button: 0,
        },
    ]];
    let bytes = encode_macros(&records, 3072).unwrap();
    assert_eq!(decode_macros(&bytes).unwrap(), records);
    assert!(
        MacroEvent {
            delay_ms: 0,
            kind: 0x80,
            down: false,
            button: 1
        }
        .validate()
        .is_err()
    );
}
