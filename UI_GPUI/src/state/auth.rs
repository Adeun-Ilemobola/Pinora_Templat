//! Protocol v2 device authentication summaries and UI command gating.
//!
//! Matches legacy `UI/src/lib/auth.ts` behavior while adding explicit awareness
//! for the opt-in simulated device transport.

use crate::services::auth_link::DeviceAuthState;
use crate::settings::TransportKind;

/// First Pinora protocol version supporting mutual HMAC authentication.
pub const AUTH_PROTOCOL_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthTone {
    Ok,
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthSummary {
    pub tone: AuthTone,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEligibility {
    pub allowed: bool,
    pub reason: Option<String>,
}

/// Returns whether outbound module write commands should be enabled for the
/// current connection, transport kind, and authentication state.
///
/// Supplements backend enforcement; never blocks USB serial connections.
pub fn can_send_commands(
    connected: bool,
    transport: Option<TransportKind>,
    auth: &DeviceAuthState,
) -> CommandEligibility {
    if !connected {
        return CommandEligibility {
            allowed: false,
            reason: Some("Connect to a device to send commands.".into()),
        };
    }

    if transport == Some(TransportKind::Serial) {
        return CommandEligibility {
            allowed: true,
            reason: None,
        };
    }

    match auth {
        DeviceAuthState::Pending => CommandEligibility {
            allowed: false,
            reason: Some("Waiting for device authentication to finish.".into()),
        },
        DeviceAuthState::NoKey { .. } => CommandEligibility {
            allowed: false,
            reason: Some(
                "Read-only connection: pair this device over USB serial to send commands.".into(),
            ),
        },
        DeviceAuthState::DeviceRejected { .. } => CommandEligibility {
            allowed: false,
            reason: Some(
                "Device not recognized: re-pair over USB serial before sending commands.".into(),
            ),
        },
        DeviceAuthState::Failed { reason } => CommandEligibility {
            allowed: false,
            reason: Some(format!(
                "Authentication failed: {}",
                non_empty_reason(reason)
            )),
        },
        DeviceAuthState::Idle
        | DeviceAuthState::Authenticated { .. }
        | DeviceAuthState::Unprovisioned { .. }
        | DeviceAuthState::Paired { .. }
        | DeviceAuthState::KeyCleared { .. }
        | DeviceAuthState::PairingFailed { .. } => CommandEligibility {
            allowed: true,
            reason: None,
        },
    }
}

/// Produces the human-readable security summary shown in the Dashboard,
/// Sidebar, and StatusBar.
pub fn describe_auth(
    auth: &DeviceAuthState,
    transport: Option<TransportKind>,
    protocol_version: Option<u32>,
) -> AuthSummary {
    if transport != Some(TransportKind::Serial)
        && let Some(version) = protocol_version
        && version < AUTH_PROTOCOL_VERSION
    {
        return AuthSummary {
            tone: AuthTone::Warning,
            title: "Authentication not supported".into(),
            detail: format!(
                "This firmware speaks protocol v{version}; device authentication needs v{AUTH_PROTOCOL_VERSION}. Anyone in range can send it commands."
            ),
        };
    }

    match auth {
        DeviceAuthState::Idle => {
            if transport == Some(TransportKind::Serial) {
                AuthSummary {
                    tone: AuthTone::Info,
                    title: "USB serial".into(),
                    detail: "USB is trusted without a handshake. Pair this device here to require authentication over Bluetooth and Wi-Fi.".into(),
                }
            } else {
                AuthSummary {
                    tone: AuthTone::Info,
                    title: "Not authenticated".into(),
                    detail: "No authentication has run on this connection.".into(),
                }
            }
        }
        DeviceAuthState::Pending => AuthSummary {
            tone: AuthTone::Info,
            title: "Authenticating…".into(),
            detail: "Waiting for the device to answer the handshake.".into(),
        },
        DeviceAuthState::Authenticated { device_id } => AuthSummary {
            tone: AuthTone::Ok,
            title: "Authenticated".into(),
            detail: format!("Paired device {device_id}. Every command is signed."),
        },
        DeviceAuthState::Unprovisioned { device_id } => AuthSummary {
            tone: AuthTone::Warning,
            title: "Device not paired".into(),
            detail: format!(
                "Device {device_id} has no key, so any peer that connects can control it. Connect over USB serial and pair it."
            ),
        },
        DeviceAuthState::NoKey { device_id } => AuthSummary {
            tone: AuthTone::Warning,
            title: "Read-only".into(),
            detail: format!(
                "Device {device_id} requires authentication, but this desktop is not paired with it. Connect over USB serial and pair it to send commands."
            ),
        },
        DeviceAuthState::DeviceRejected { device_id } => AuthSummary {
            tone: AuthTone::Error,
            title: "Device not recognized".into(),
            detail: format!(
                "Device {device_id} did not prove it holds the paired key. No commands are signed for it. If its key was reset, pair it again over USB."
            ),
        },
        DeviceAuthState::Failed { reason } => AuthSummary {
            tone: AuthTone::Error,
            title: "Authentication failed".into(),
            detail: non_empty_reason(reason).into(),
        },
        DeviceAuthState::Paired { device_id } => AuthSummary {
            tone: AuthTone::Ok,
            title: "Paired".into(),
            detail: format!(
                "This desktop is paired with device {device_id}. Reconnect over Bluetooth or Wi-Fi to use it."
            ),
        },
        DeviceAuthState::KeyCleared { device_id } => AuthSummary {
            tone: AuthTone::Warning,
            title: "Key cleared".into(),
            detail: format!(
                "Device {device_id} no longer has a key: its commands are not authenticated."
            ),
        },
        DeviceAuthState::PairingFailed { reason } => AuthSummary {
            tone: AuthTone::Error,
            title: "Pairing failed".into(),
            detail: non_empty_reason(reason).into(),
        },
    }
}

fn non_empty_reason(reason: &str) -> &str {
    if reason.trim().is_empty() {
        "No reason given."
    } else {
        reason
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_serial_is_never_blocked_by_auth_when_connected() {
        let res = can_send_commands(
            true,
            Some(TransportKind::Serial),
            &DeviceAuthState::NoKey {
                device_id: "a1b2c3d4e5f6".into(),
            },
        );
        assert!(res.allowed);
        assert!(res.reason.is_none());
    }

    #[test]
    fn radio_links_gate_commands_on_auth_state() {
        for blocked in [
            DeviceAuthState::Pending,
            DeviceAuthState::NoKey {
                device_id: "a1b2c3d4e5f6".into(),
            },
            DeviceAuthState::DeviceRejected {
                device_id: "a1b2c3d4e5f6".into(),
            },
            DeviceAuthState::Failed {
                reason: "bad tag".into(),
            },
        ] {
            let res = can_send_commands(true, Some(TransportKind::Bluetooth), &blocked);
            assert!(!res.allowed, "{blocked:?} should block commands");
            assert!(res.reason.is_some());
        }

        for allowed in [
            DeviceAuthState::Idle,
            DeviceAuthState::Authenticated {
                device_id: "a1b2c3d4e5f6".into(),
            },
            DeviceAuthState::Unprovisioned {
                device_id: "a1b2c3d4e5f6".into(),
            },
        ] {
            let res = can_send_commands(true, Some(TransportKind::Wifi), &allowed);
            assert!(res.allowed, "{allowed:?} should allow commands");
        }
    }

    #[test]
    fn disconnected_always_blocks_commands() {
        let res = can_send_commands(false, Some(TransportKind::Serial), &DeviceAuthState::Idle);
        assert!(!res.allowed);
    }

    #[test]
    fn older_protocol_warns_on_radio_links_but_not_usb() {
        let bt = describe_auth(
            &DeviceAuthState::Idle,
            Some(TransportKind::Bluetooth),
            Some(1),
        );
        assert_eq!(bt.tone, AuthTone::Warning);
        assert_eq!(bt.title, "Authentication not supported");

        let usb = describe_auth(&DeviceAuthState::Idle, Some(TransportKind::Serial), Some(1));
        assert_eq!(usb.tone, AuthTone::Info);
        assert_eq!(usb.title, "USB serial");
    }

    #[test]
    fn authenticated_summary_names_device_id() {
        let summary = describe_auth(
            &DeviceAuthState::Authenticated {
                device_id: "aabbccddeeff".into(),
            },
            Some(TransportKind::Wifi),
            Some(2),
        );
        assert_eq!(summary.tone, AuthTone::Ok);
        assert!(summary.detail.contains("aabbccddeeff"));
    }
}
