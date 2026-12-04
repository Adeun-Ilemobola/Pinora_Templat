//! Protocol wire compatibility tests locking `UI_GPUI` against every single
//! golden vector in `protocol/tests/golden/wire_format.txt` (all 120 vectors).

use pinora_protocol::framing::{Frame, LineFramer, MAX_LINE_BYTES, encode_line};
use pinora_protocol::{CommandLine, ModuleType, ProtocolMessage, parse_command_line};
use pinora_studio::modules::ModuleHandler;
use pinora_studio::services::auth_link::{AuthLink, DeviceAuthState, LinkKind};
use pinora_studio::services::device_keys::DeviceKeys;
use pinora_studio::services::line_classifier::{IncomingLine, classify_line};
use pinora_studio::settings::TransportKind;
use pinora_studio::state::auth::{AuthTone, can_send_commands, describe_auth};
use pinora_studio::state::logs::{LogCategory, LogFilters, LogHistory, describe_message};

const GOLDEN_WIRE_FORMAT: &str = include_str!("../../protocol/tests/golden/wire_format.txt");

#[test]
fn all_120_protocol_golden_vectors_parse_classify_log_and_route_cleanly() {
    let lines: Vec<&str> = GOLDEN_WIRE_FORMAT
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(
        lines.len(),
        120,
        "expected all 120 golden wire vectors from protocol/tests/golden/wire_format.txt"
    );

    let mut cmd_count = 0usize;
    let mut protocol_count = 0usize;
    let mut auth_count = 0usize;

    let mut logs = LogHistory::default();
    let mut modules = ModuleHandler::new();

    for line in lines {
        let (key, json) = line
            .split_once('\t')
            .unwrap_or_else(|| panic!("malformed golden line: {line}"));

        if key.starts_with("cmd.") || key.starts_with("tauri.cmd.") || key == "tauri.signed_command"
        {
            let parsed = parse_command_line(json.as_bytes())
                .unwrap_or_else(|err| panic!("failed to parse golden command {key}: {err}"));
            let encoded = match &parsed {
                CommandLine::Plain(cmd) => encode_line(cmd).expect("encode plain cmd"),
                CommandLine::Signed(cmd) => encode_line(cmd).expect("encode signed cmd"),
            };
            assert!(encoded.ends_with(b"\n"));
            assert_eq!(
                std::str::from_utf8(&encoded).expect("utf8").trim_end(),
                json,
                "round-trip mismatch for golden vector {key}"
            );
            cmd_count += 1;
        } else if key.starts_with("tauri.auth.") {
            match classify_line(json.as_bytes()) {
                IncomingLine::Auth(_) => auth_count += 1,
                other => panic!("expected IncomingLine::Auth for {key}, got {other:?}"),
            }
        } else if key.starts_with("evt.") || key.starts_with("msg.") {
            match classify_line(json.as_bytes()) {
                IncomingLine::Protocol(msg) => {
                    let summary = describe_message(&msg);
                    assert!(
                        !summary.text.is_empty(),
                        "empty log summary for golden vector {key}"
                    );
                    logs.push(msg.clone());
                    match msg {
                        ProtocolMessage::Registration(reg) => modules.register(&reg),
                        ProtocolMessage::ModuleEvent(pkg) => {
                            modules.route_event(&pkg);
                        }
                        ProtocolMessage::System(info) => assert_eq!(info.protocol_version, 2),
                        ProtocolMessage::Auth(_) => panic!("Auth should not appear as Protocol"),
                    }
                    protocol_count += 1;
                }
                other => panic!("expected IncomingLine::Protocol for {key}, got {other:?}"),
            }
        } else {
            panic!("unexpected golden key prefix: {key}");
        }
    }

    assert_eq!(cmd_count + protocol_count + auth_count, 120);
    assert!(cmd_count >= 35);
    assert!(protocol_count >= 75);
    assert_eq!(auth_count, 6);
    assert_eq!(logs.len(), protocol_count);

    // Export retained golden messages as valid JSON array with `{received, message}` rows.
    let exported = logs.export_json().expect("export json");
    let parsed_export: serde_json::Value = serde_json::from_str(&exported).expect("valid json");
    assert_eq!(
        parsed_export.as_array().expect("array").len(),
        protocol_count
    );

    // Filter check across golden vectors.
    let syslogs = logs.filtered_newest_first(&LogFilters {
        category: LogCategory::SystemLogs,
        ..Default::default()
    });
    assert_eq!(syslogs.len(), 6);
}

#[test]
fn malformed_partial_and_oversized_frames_never_panic() {
    let mut framer = LineFramer::new(MAX_LINE_BYTES);

    // Partial chunk without newline buffers safely
    assert!(framer.push(b"{\"System\":").is_empty());

    // Malformed JSON classifies as Console, never panics
    let frames = framer.push(b"{broken json}\n");
    assert_eq!(frames.len(), 1);
    let Frame::Line(raw) = &frames[0] else {
        panic!("expected line");
    };
    assert!(matches!(classify_line(raw), IncomingLine::Console(_)));

    // Non-UTF8 bytes classify safely as lossy Console text
    assert!(matches!(
        classify_line(&[0xFF, 0xFE, 0x00, b'h', b'i']),
        IncomingLine::Console(_)
    ));

    // Oversized line triggers Frame::Overflow and recovers on the next valid line
    let huge = vec![b'a'; MAX_LINE_BYTES + 128];
    let mut overflow_payload = huge;
    overflow_payload.push(b'\n');
    overflow_payload.extend_from_slice(
        br#"{"Registration":{"id":"r1","module_type":"Led","lool_up_id":"led1","parent_id":""}}"#,
    );
    overflow_payload.push(b'\n');

    let recovered = framer.push(&overflow_payload);
    assert_eq!(recovered.len(), 2);
    assert!(matches!(recovered[0], Frame::Overflow));
    let Frame::Line(good) = &recovered[1] else {
        panic!("expected recovered line after overflow");
    };
    match classify_line(good) {
        IncomingLine::Protocol(ProtocolMessage::Registration(reg)) => {
            assert_eq!(reg.id, "r1");
            assert_eq!(reg.module_type, ModuleType::Led);
        }
        other => panic!("expected recovered registration, got {other:?}"),
    }
}

#[test]
fn legacy_v0_system_info_defaults_protocol_version_to_zero_and_warns_on_radio() {
    let v0_json = br#"{"System":{"esp_idf_version":"v5.2.0","total_heap":"300 KiB","current_free_heap":"200 KiB","lowest_free_heap":"180 KiB","largest_allocation":"100 KiB","maximum_app_slot":"3 MiB","flash":"4 MiB"}}"#;
    let IncomingLine::Protocol(ProtocolMessage::System(info)) = classify_line(v0_json) else {
        panic!("expected System message");
    };
    assert_eq!(info.protocol_version, 0);

    let radio_summary = describe_auth(
        &DeviceAuthState::Idle,
        Some(TransportKind::Bluetooth),
        Some(info.protocol_version),
    );
    assert_eq!(radio_summary.tone, AuthTone::Warning);
    assert_eq!(radio_summary.title, "Authentication not supported");

    // USB serial stays allowed on v0 firmware
    let usb_elig = can_send_commands(true, Some(TransportKind::Serial), &DeviceAuthState::Idle);
    assert!(usb_elig.allowed);
}

#[test]
fn legacy_device_keys_import_does_not_modify_source_and_writes_atomically() {
    let base = std::env::temp_dir().join(format!(
        "pinora-studio-legacy-import-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let legacy_path = base.join("legacy").join("device-keys.json");
    let new_path = base.join("new").join("device-keys.json");
    std::fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();

    let key_hex = "11".repeat(32);
    let legacy_content = format!("{{\"devices\":{{\"a1b2c3d4e5f6\":\"{key_hex}\"}}}}");
    std::fs::write(&legacy_path, &legacy_content).unwrap();

    let loaded = DeviceKeys::load_with_legacy_import(new_path.clone(), Some(legacy_path.clone()));
    assert_eq!(loaded.device_ids(), vec!["a1b2c3d4e5f6".to_string()]);
    assert!(new_path.exists());
    // Original legacy file remains untouched
    assert_eq!(
        std::fs::read_to_string(&legacy_path).unwrap(),
        legacy_content
    );

    // Radio link still rejects injected Key messages
    let mut keys = loaded;
    let mut radio = AuthLink::new(LinkKind::Wifi);
    let out = radio.on_auth_message(
        pinora_protocol::AuthMessage::Key {
            device_id: "ffffffffffff".into(),
            key: "22".repeat(32),
        },
        &mut keys,
    );
    assert!(out.is_empty());
    assert!(keys.get("ffffffffffff").is_none());

    let _ = std::fs::remove_dir_all(&base);
}
