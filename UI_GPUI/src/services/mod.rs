//! Hardware transport, authentication, discovery, and central communication [`Service`].
//!
//! All blocking I/O runs on dedicated worker threads inside self-contained transport
//! implementations (`SerialTransport`, `BluetoothTransport`, `WifiTransport`,
//! `MockTransport`), orchestrated by [`Service`] and delivering typed
//! [`TransportEvent`]s so the GPUI foreground thread never blocks.

pub mod auth_link;
pub mod bluetooth_ports;
pub mod bluetooth_transport;
pub mod device_keys;
pub mod line_classifier;
pub mod mock_transport;
pub mod serial_transport;
pub mod service;
pub mod session;
pub mod wifi_transport;

pub use service::{ConnectOutcome, ConnectionRequest, SecurityCommand, Service, ServiceError};

use pinora_protocol::ProtocolMessage;

use crate::services::auth_link::DeviceAuthState;
use crate::settings::TransportKind;

/// Typed event pushed from background transport threads to [`crate::state::AppState`].
#[derive(Debug, Clone)]
pub struct TransportEvent {
    /// Monotonic session generation; stale events from prior sessions are discarded.
    pub session_gen: u64,
    pub payload: TransportEventPayload,
}

#[derive(Debug, Clone)]
pub enum TransportEventPayload {
    /// Validated Pinora wire message (`System`, `Registration`, or `ModuleEvent`).
    Protocol(ProtocolMessage),
    /// Non-protocol line received on COM/console stream.
    Console(String),
    /// Updated protocol v2 authentication or USB pairing state.
    Auth(DeviceAuthState),
    /// Wi-Fi TCP listener accepted and authenticated an ESP32 peer.
    WifiPeerConnected { peer: String, peer_id: u64 },
    /// Wi-Fi TCP peer disconnected; listener remains open.
    WifiPeerDisconnected { peer_id: u64 },
    /// Unexpected fatal transport drop (COM unplug / Bluetooth SPP drop).
    ConnectionLost {
        transport: TransportKind,
        reason: String,
    },
}
