//! Single-pass line classifier shared by USB Serial, Bluetooth SPP, Wi-Fi TCP,
//! and Simulated transports.
//!
//! Unlike the legacy Tauri backend (which parsed `ProtocolMessage`, discarded it,
//! forwarded a JSON string over IPC, and re-parsed it in Zod), native Pinora Studio
//! parses each wire line once directly into typed `pinora_protocol` values.

use pinora_protocol::{AuthMessage, ProtocolMessage};

/// Classification of one framed wire line.
#[derive(Debug, Clone, PartialEq)]
pub enum IncomingLine {
    /// Valid protocol message (`Registration`, `ModuleEvent`, `System`).
    Protocol(ProtocolMessage),
    /// Protocol v2 authentication message — handled strictly in transport/auth services
    /// and never routed into UI protocol logs.
    Auth(AuthMessage),
    /// Non-protocol output (ESP-IDF console text, partial/malformed JSON, unknown shape).
    Console(String),
}

/// Classifies one complete wire line (with or without trailing newline).
/// Invalid UTF-8 sequences are replaced lossily so bad serial bytes never panic.
pub fn classify_line(line: &[u8]) -> IncomingLine {
    let text = String::from_utf8_lossy(line).into_owned();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return IncomingLine::Console(text);
    }
    match serde_json::from_str::<ProtocolMessage>(trimmed) {
        Ok(ProtocolMessage::Auth(auth)) => IncomingLine::Auth(auth),
        Ok(message) => IncomingLine::Protocol(message),
        Err(_) => IncomingLine::Console(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinora_protocol::{LedEvent, ModuleEvent};

    #[test]
    fn valid_protocol_lines_parse_directly_to_typed_messages() {
        let reg =
            r#"{"Registration":{"id":"u","module_type":"Led","lool_up_id":"led1","parent_id":""}}"#;
        assert!(matches!(
            classify_line(reg.as_bytes()),
            IncomingLine::Protocol(ProtocolMessage::Registration(_))
        ));

        let led = r#"  {"ModuleEvent":{"event":{"Led":{"Brightness":{"level":80}}},"id":"u"}}  "#;
        match classify_line(led.as_bytes()) {
            IncomingLine::Protocol(ProtocolMessage::ModuleEvent(pkg)) => {
                assert_eq!(pkg.id, "u");
                assert_eq!(
                    pkg.event,
                    ModuleEvent::Led(LedEvent::Brightness { level: 80 })
                );
            }
            other => panic!("expected Led event, got {other:?}"),
        }
    }

    #[test]
    fn auth_messages_stay_separate_from_protocol_logs() {
        let key_line = r#"{"Auth":{"Key":{"device_id":"a1b2c3d4e5f6","key":"11"}}}"#;
        assert!(matches!(
            classify_line(key_line.as_bytes()),
            IncomingLine::Auth(AuthMessage::Key { .. })
        ));
    }

    #[test]
    fn console_and_malformed_lines_classify_safely() {
        for bad in [
            b"I (1234) Firmware: booted" as &[u8],
            b"{}",
            b"{\"Foo\":1}",
            b"[1,2,3]",
            b"null",
            b"",
            &[0xff, 0xfe, b'\n'],
        ] {
            assert!(
                matches!(classify_line(bad), IncomingLine::Console(_)),
                "expected Console for {:?}",
                bad
            );
        }
    }
}
