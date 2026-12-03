//! Protocol v2 mutual authentication & command signing for one transport link.
//!
//! Pure logic (no I/O) directly backed by `pinora_protocol::auth::ClientSession`
//! and `pinora_protocol::framing::encode_line`.

use pinora_protocol::auth::{AuthStatus, ClientSession, NONCE_BYTES};
use pinora_protocol::framing::encode_line;
use pinora_protocol::{
    AuthMessage, IncomingCommand, ModuleCommand, SYSTEM_COMMAND_ID, SystemCommand,
};

use crate::services::device_keys::DeviceKeys;

/// Generates a fresh 128-bit handshake nonce from the OS CSPRNG.
pub fn random_nonce() -> Result<[u8; NONCE_BYTES], String> {
    let mut nonce = [0u8; NONCE_BYTES];
    getrandom::getrandom(&mut nonce).map_err(|error| error.to_string())?;
    Ok(nonce)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    UsbSerial,
    Bluetooth,
    Wifi,
    Simulated,
}

/// Outcome of a USB serial key-provisioning or key-clearing command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingEvent {
    Paired { device_id: String },
    KeyCleared { device_id: String },
    PairingFailed { reason: String },
}

/// Unified desktop authentication state shown to UI components (never contains a key).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DeviceAuthState {
    #[default]
    Idle,
    Pending,
    Authenticated {
        device_id: String,
    },
    Unprovisioned {
        device_id: String,
    },
    NoKey {
        device_id: String,
    },
    DeviceRejected {
        device_id: String,
    },
    Failed {
        reason: String,
    },
    Paired {
        device_id: String,
    },
    KeyCleared {
        device_id: String,
    },
    PairingFailed {
        reason: String,
    },
}

impl From<AuthStatus> for DeviceAuthState {
    fn from(status: AuthStatus) -> Self {
        match status {
            AuthStatus::Idle => Self::Idle,
            AuthStatus::Pending => Self::Pending,
            AuthStatus::Authenticated { device_id } => Self::Authenticated { device_id },
            AuthStatus::Unprovisioned { device_id } => Self::Unprovisioned { device_id },
            AuthStatus::NoKey { device_id } => Self::NoKey { device_id },
            AuthStatus::DeviceRejected { device_id } => Self::DeviceRejected { device_id },
            AuthStatus::Failed { reason } => Self::Failed { reason },
        }
    }
}

impl From<PairingEvent> for DeviceAuthState {
    fn from(event: PairingEvent) -> Self {
        match event {
            PairingEvent::Paired { device_id } => Self::Paired { device_id },
            PairingEvent::KeyCleared { device_id } => Self::KeyCleared { device_id },
            PairingEvent::PairingFailed { reason } => Self::PairingFailed { reason },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuthOutcome {
    /// Complete `\n`-terminated wire frame to write back to the device.
    Reply(Vec<u8>),
    /// Updated authentication or pairing state to surface to the session.
    State(DeviceAuthState),
}

fn system_command(command: SystemCommand) -> IncomingCommand {
    IncomingCommand {
        id: SYSTEM_COMMAND_ID.to_string(),
        command: ModuleCommand::System(command),
    }
}

/// Builds the protocol v1/v2 `Rediscover` system command.
pub fn rediscover_command() -> IncomingCommand {
    system_command(SystemCommand::Rediscover {})
}

/// Per-connection authentication wrapper over `ClientSession`.
#[derive(Debug)]
pub struct AuthLink {
    kind: LinkKind,
    session: ClientSession,
}

impl AuthLink {
    pub fn new(kind: LinkKind) -> Self {
        Self {
            kind,
            session: ClientSession::new(),
        }
    }

    pub fn kind(&self) -> LinkKind {
        self.kind
    }

    pub fn status(&self) -> DeviceAuthState {
        self.session.status().into()
    }

    /// Starts the protocol v2 handshake on radio/simulated links; `None` on USB serial.
    pub fn begin(&mut self, nonce: [u8; NONCE_BYTES]) -> Option<Vec<u8>> {
        (self.kind != LinkKind::UsbSerial)
            .then(|| encode_line(&self.session.begin(nonce)).ok())
            .flatten()
    }

    /// Encodes `ProvisionKey` (accepted over USB serial links only).
    pub fn provision_line(&self) -> Result<Vec<u8>, String> {
        self.require_usb()?;
        encode_line(&system_command(SystemCommand::ProvisionKey {}))
            .map_err(|error| error.to_string())
    }

    /// Encodes `ClearKey` (accepted over USB serial links only).
    pub fn clear_line(&self) -> Result<Vec<u8>, String> {
        self.require_usb()?;
        encode_line(&system_command(SystemCommand::ClearKey {})).map_err(|error| error.to_string())
    }

    fn require_usb(&self) -> Result<(), String> {
        if self.kind == LinkKind::UsbSerial {
            Ok(())
        } else {
            Err("Pairing is possible only over a USB serial connection".into())
        }
    }

    /// Handles one `ProtocolMessage::Auth` received from the device.
    pub fn on_auth_message(
        &mut self,
        message: AuthMessage,
        keys: &mut DeviceKeys,
    ) -> Vec<AuthOutcome> {
        match (&message, self.kind) {
            (AuthMessage::Key { device_id, key }, LinkKind::UsbSerial) => {
                let stored = pinora_protocol::auth::Key::from_hex(key)
                    .ok_or_else(|| "the device sent a malformed key".to_string())
                    .and_then(|key| keys.insert(device_id, &key));
                let event = match stored {
                    Ok(()) => PairingEvent::Paired {
                        device_id: device_id.clone(),
                    },
                    Err(reason) => PairingEvent::PairingFailed { reason },
                };
                vec![AuthOutcome::State(event.into())]
            }
            (AuthMessage::KeyCleared { device_id }, LinkKind::UsbSerial) => {
                let event = match keys.remove(device_id) {
                    Ok(_) => PairingEvent::KeyCleared {
                        device_id: device_id.clone(),
                    },
                    Err(reason) => PairingEvent::PairingFailed { reason },
                };
                vec![AuthOutcome::State(event.into())]
            }
            (
                AuthMessage::Result {
                    authenticated: false,
                    reason,
                },
                LinkKind::UsbSerial,
            ) => vec![AuthOutcome::State(
                PairingEvent::PairingFailed {
                    reason: reason.clone(),
                }
                .into(),
            )],
            (_, LinkKind::UsbSerial) => Vec::new(),
            (AuthMessage::Key { .. } | AuthMessage::KeyCleared { .. }, _) => {
                log::warn!("Ignoring a key message received over a non-USB link");
                Vec::new()
            }
            _ => {
                let before = self.session.status();
                let reply = self
                    .session
                    .on_message(&message, |device_id| keys.get(device_id));
                let after = self.session.status();
                let mut outcomes: Vec<AuthOutcome> = reply
                    .and_then(|cmd| encode_line(&cmd).ok())
                    .map(AuthOutcome::Reply)
                    .into_iter()
                    .collect();
                if after != before {
                    outcomes.push(AuthOutcome::State(after.into()));
                }
                outcomes
            }
        }
    }

    /// Encodes a UI-originated typed [`IncomingCommand`], signing it when the link
    /// is authenticated and enforcing the shared 8 KiB wire limit.
    pub fn prepare_outgoing(&mut self, command: &IncomingCommand) -> Result<Vec<u8>, String> {
        if let ModuleCommand::System(system_command) = &command.command
            && !matches!(system_command, SystemCommand::Rediscover {})
        {
            return Err("This system command is reserved for the session service".into());
        }
        match self.session.sign(command) {
            Some(signed) => encode_line(&signed).map_err(|error| error.to_string()),
            None => encode_line(command).map_err(|error| error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinora_protocol::auth::{Decision, DeviceSession, KEY_BYTES, Key};
    use pinora_protocol::{CommandLine, LedCommandPayload, parse_command_line};

    const DEVICE: &str = "a1b2c3d4e5f6";

    fn sample_key() -> Key {
        Key::from_bytes([3; KEY_BYTES])
    }

    fn device_reply(device: &mut DeviceSession, line: &[u8], key: Option<&Key>) -> AuthMessage {
        let trimmed = std::str::from_utf8(line).expect("utf8").trim_end();
        let parsed = parse_command_line(trimmed.as_bytes()).expect("parse cmd");
        match device.handle(parsed, key, || [8; NONCE_BYTES]) {
            Decision::Reply(msg) => msg,
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn bluetooth_link_authenticates_and_signs_commands() {
        let mut keys = DeviceKeys::default();
        keys.insert(DEVICE, &sample_key()).expect("insert");
        let mut link = AuthLink::new(LinkKind::Bluetooth);
        let mut device = DeviceSession::new(DEVICE);

        let begin = link.begin([1; NONCE_BYTES]).expect("begin");
        let challenge = device_reply(&mut device, &begin, Some(&sample_key()));
        let outcomes = link.on_auth_message(challenge, &mut keys);
        let Some(AuthOutcome::Reply(response)) = outcomes.first().cloned() else {
            panic!("expected AuthResponse reply, got {outcomes:?}");
        };
        let result = device_reply(&mut device, &response, Some(&sample_key()));
        assert_eq!(
            link.on_auth_message(result, &mut keys),
            vec![AuthOutcome::State(DeviceAuthState::Authenticated {
                device_id: DEVICE.into()
            })]
        );

        let cmd = IncomingCommand {
            id: "led-1".into(),
            command: ModuleCommand::Led(LedCommandPayload::Toggle {}),
        };
        let wire = link.prepare_outgoing(&cmd).expect("encode signed");
        let parsed = parse_command_line(
            std::str::from_utf8(&wire)
                .expect("utf8")
                .trim_end()
                .as_bytes(),
        )
        .expect("parse");
        assert!(matches!(parsed, CommandLine::Signed(_)));
        assert!(matches!(
            device.handle(parsed, Some(&sample_key()), || unreachable!()),
            Decision::Forward(_)
        ));
    }

    #[test]
    fn radio_links_reject_keys_and_reserved_system_commands() {
        let mut keys = DeviceKeys::default();
        let mut link = AuthLink::new(LinkKind::Bluetooth);
        assert!(link.provision_line().is_err());
        assert!(link.clear_line().is_err());
        let outcomes = link.on_auth_message(
            AuthMessage::Key {
                device_id: DEVICE.into(),
                key: sample_key().to_hex(),
            },
            &mut keys,
        );
        assert!(outcomes.is_empty());
        assert!(keys.get(DEVICE).is_none());

        assert!(link.prepare_outgoing(&rediscover_command()).is_ok());
        assert!(
            link.prepare_outgoing(&system_command(SystemCommand::ProvisionKey {}))
                .is_err()
        );
        assert!(
            link.prepare_outgoing(&system_command(SystemCommand::ClearKey {}))
                .is_err()
        );
    }

    #[test]
    fn oversized_command_is_rejected_before_writing() {
        let mut link = AuthLink::new(LinkKind::UsbSerial);
        let oversized = IncomingCommand {
            id: "x".repeat(pinora_protocol::framing::MAX_LINE_BYTES),
            command: ModuleCommand::Led(LedCommandPayload::Toggle {}),
        };
        let err = link.prepare_outgoing(&oversized).unwrap_err();
        assert!(err.contains("exceeds"), "{err}");
    }
}
