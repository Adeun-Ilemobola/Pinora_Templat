//! Central enum-driven communication [`Service`] managing all desktop ↔ ESP32 transports.
//!
//! Callers interact exclusively through [`Service`] using strongly typed requests
//! ([`ConnectionRequest`], [`SecurityCommand`], [`IncomingCommand`]) and receive
//! typed [`TransportEvent`]s without coupling to Bluetooth, Wi-Fi, USB Serial, or
//! Simulated transport internals.
//!
//! Concurrency & safety invariants preserved from CANOPY / POLISH:
//! - Generation-tagged session ownership prevents stale background workers from
//!   closing or writing to a replacement transport.
//! - Transport transitions serialize on `transitions`; blocking port closes and
//!   thread joins always execute outside the `active` mutex.
//! - USB Serial and Bluetooth SPP enforce COM transport identity against live
//!   discovery before opening a port.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use pinora_protocol::IncomingCommand;

use crate::services::auth_link::{DeviceAuthState, rediscover_command};
use crate::services::bluetooth_ports::{PortInfo, list_serial_ports};
use crate::services::bluetooth_transport::BluetoothTransport;
use crate::services::device_keys::DeviceKeys;
use crate::services::mock_transport::MockTransport;
use crate::services::serial_transport::{ComKind, SerialTransport};
use crate::services::wifi_transport::{WifiListenerStatus, WifiTransport};
use crate::services::{TransportEvent, TransportEventPayload};
use crate::settings::TransportKind;

/// Strongly typed request to establish a device communication session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionRequest {
    Serial { port_name: String, baud_rate: u32 },
    Bluetooth { port_name: String },
    Wifi { port: u16, bind: Option<String> },
    Simulated,
}

impl ConnectionRequest {
    pub const fn transport_kind(&self) -> TransportKind {
        match self {
            Self::Serial { .. } => TransportKind::Serial,
            Self::Bluetooth { .. } => TransportKind::Bluetooth,
            Self::Wifi { .. } => TransportKind::Wifi,
            Self::Simulated => TransportKind::Simulated,
        }
    }

    /// Human-readable target label displayed while connecting or active.
    pub fn target_label(&self) -> String {
        match self {
            Self::Serial {
                port_name,
                baud_rate,
            } => format!("{} @ {baud_rate}", port_name.trim()),
            Self::Bluetooth { port_name } => format!("{} (Bluetooth SPP)", port_name.trim()),
            Self::Wifi { port, bind } => {
                let addr = bind
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("0.0.0.0");
                format!("{addr}:{port}")
            }
            Self::Simulated => "Simulated ESP32".into(),
        }
    }
}

/// Strongly typed outcome returned by [`Service::connect`].
#[derive(Debug, Clone)]
pub enum ConnectOutcome {
    /// Transport connected immediately (USB Serial, Bluetooth SPP, or Simulated).
    Connected { auth: DeviceAuthState },
    /// Wi-Fi TCP listener bound and waiting for an authenticated ESP32 peer.
    Listening { status: WifiListenerStatus },
}

/// Strongly typed security/key-management operations executed by [`Service`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityCommand {
    /// Provision or retrieve the device's protocol v2 shared key (USB Serial only).
    ProvisionKey,
    /// Clear the device's stored protocol v2 shared key (USB Serial only).
    ClearKey,
    /// Remove a paired device key from this desktop's local key store.
    ForgetDevice { device_id: String },
}

/// Structured errors returned by [`Service`] operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    InvalidRequest(String),
    NotConnected,
    StaleSession,
    UnsupportedForTransport(String),
    Transport(String),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest(msg)
            | Self::UnsupportedForTransport(msg)
            | Self::Transport(msg) => f.write_str(msg),
            Self::NotConnected => f.write_str("No active device connection"),
            Self::StaleSession => {
                f.write_str("The device connection changed before the operation completed")
            }
        }
    }
}

impl std::error::Error for ServiceError {}

/// Enum-based container managing every concrete communication implementation.
///
/// Adding a new communication backend (e.g., BLE, WebSocket, CAN) requires adding a
/// self-contained transport struct and one variant here.
enum CommunicationTransport {
    UsbSerial(SerialTransport),
    Bluetooth(BluetoothTransport),
    Wifi(WifiTransport),
    Simulated(Box<MockTransport>),
}

impl CommunicationTransport {
    const fn kind(&self) -> TransportKind {
        match self {
            Self::UsbSerial(_) => TransportKind::Serial,
            Self::Bluetooth(_) => TransportKind::Bluetooth,
            Self::Wifi(_) => TransportKind::Wifi,
            Self::Simulated(_) => TransportKind::Simulated,
        }
    }

    fn send_command(
        &self,
        wifi_peer: Option<u64>,
        command: &IncomingCommand,
    ) -> Result<(), ServiceError> {
        match self {
            Self::UsbSerial(serial) => serial
                .send_command(command)
                .map_err(ServiceError::Transport),
            Self::Bluetooth(bt) => bt.send_command(command).map_err(ServiceError::Transport),
            Self::Wifi(wifi) => {
                let peer = wifi_peer.ok_or_else(|| {
                    ServiceError::Transport("No authenticated Wi-Fi device connected".into())
                })?;
                wifi.send_command(peer, command)
                    .map_err(ServiceError::Transport)
            }
            Self::Simulated(mock) => mock.send_command(command).map_err(ServiceError::Transport),
        }
    }

    fn provision_device_key(&self) -> Result<(), ServiceError> {
        match self {
            Self::UsbSerial(serial) => serial
                .provision_device_key()
                .map_err(ServiceError::Transport),
            _ => Err(ServiceError::UnsupportedForTransport(
                "Connect to the device over USB serial to pair it".into(),
            )),
        }
    }

    fn clear_device_key(&self) -> Result<(), ServiceError> {
        match self {
            Self::UsbSerial(serial) => serial.clear_device_key().map_err(ServiceError::Transport),
            _ => Err(ServiceError::UnsupportedForTransport(
                "Connect to the device over USB serial to clear its key".into(),
            )),
        }
    }
}

/// Central desktop ↔ ESP32 communication service.
///
/// Exposed through both [`crate::state::AppState`] and [`crate::app::AppShell`] as
/// the unified communication boundary for connecting, disconnecting, sending
/// commands, draining incoming events, port discovery, and device key operations.
pub struct Service {
    generation: AtomicU64,
    transitions: Mutex<()>,
    active: Mutex<Option<(u64, CommunicationTransport)>>,
    keys: Arc<Mutex<DeviceKeys>>,
    events_tx: mpsc::Sender<TransportEvent>,
    events_rx: Mutex<mpsc::Receiver<TransportEvent>>,
}

impl Service {
    pub fn new(keys: DeviceKeys) -> Self {
        let (events_tx, events_rx) = mpsc::channel();
        Self {
            generation: AtomicU64::new(0),
            transitions: Mutex::new(()),
            active: Mutex::new(None),
            keys: Arc::new(Mutex::new(keys)),
            events_tx,
            events_rx: Mutex::new(events_rx),
        }
    }

    /// Invalidates queued work immediately without waiting on port I/O.
    pub fn select_generation(&self, generation: u64) {
        self.generation.store(generation, Ordering::Release);
    }

    /// Returns the currently installed transport kind, if any.
    pub fn active_transport_kind(&self) -> Option<TransportKind> {
        self.active
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|(_, t)| t.kind()))
    }

    /// Discovers available USB Serial ports and paired outgoing Bluetooth SPP ports.
    pub fn discover_ports(
        &self,
        force_bluetooth: bool,
    ) -> (Result<Vec<PortInfo>, String>, Result<Vec<PortInfo>, String>) {
        (
            list_serial_ports(),
            BluetoothTransport::discover_ports(force_bluetooth),
        )
    }

    /// Unified connection entrypoint delegating to the matching transport backend.
    pub fn connect(
        &self,
        request: ConnectionRequest,
        session_gen: u64,
    ) -> Result<ConnectOutcome, ServiceError> {
        let _transition = self
            .transitions
            .lock()
            .map_err(|e| ServiceError::Transport(e.to_string()))?;
        self.close_active(session_gen)?;

        match request {
            ConnectionRequest::Serial {
                port_name,
                baud_rate,
            } => {
                let trimmed = port_name.trim();
                if trimmed.is_empty() {
                    return Err(ServiceError::InvalidRequest(
                        "Select a serial port before connecting.".into(),
                    ));
                }
                if !list_serial_ports()
                    .map_err(ServiceError::Transport)?
                    .iter()
                    .any(|port| port.name.eq_ignore_ascii_case(trimmed))
                {
                    return Err(ServiceError::InvalidRequest(format!(
                        "{trimmed} is not a detected USB serial port"
                    )));
                }
                self.ensure_current(session_gen)?;
                let (transport, auth) = SerialTransport::open(
                    trimmed,
                    baud_rate,
                    ComKind::UsbSerial,
                    session_gen,
                    Arc::clone(&self.keys),
                    self.events_tx.clone(),
                )
                .map_err(|err| ServiceError::Transport(err.to_string()))?;

                self.install(session_gen, CommunicationTransport::UsbSerial(transport))?;
                if let Err(err) = self.request_rediscovery(session_gen, None) {
                    log::warn!("Rediscovery request after USB Serial connect failed: {err}");
                }
                let _ = self.events_tx.send(TransportEvent {
                    session_gen,
                    payload: TransportEventPayload::Auth(auth.clone()),
                });
                Ok(ConnectOutcome::Connected { auth })
            }
            ConnectionRequest::Bluetooth { port_name } => {
                self.ensure_current(session_gen)?;
                let (transport, auth) = BluetoothTransport::connect(
                    &port_name,
                    session_gen,
                    Arc::clone(&self.keys),
                    self.events_tx.clone(),
                )
                .map_err(ServiceError::Transport)?;

                self.install(session_gen, CommunicationTransport::Bluetooth(transport))?;
                if let Err(err) = self.request_rediscovery(session_gen, None) {
                    log::warn!("Rediscovery request after Bluetooth connect failed: {err}");
                }
                let _ = self.events_tx.send(TransportEvent {
                    session_gen,
                    payload: TransportEventPayload::Auth(auth.clone()),
                });
                Ok(ConnectOutcome::Connected { auth })
            }
            ConnectionRequest::Wifi { port, bind } => {
                let clean_bind = bind.as_deref().map(str::trim).filter(|s| !s.is_empty());
                let wifi = WifiTransport::start(
                    port,
                    clean_bind,
                    session_gen,
                    Arc::clone(&self.keys),
                    self.events_tx.clone(),
                )
                .map_err(ServiceError::Transport)?;
                let status = wifi.status();
                self.install(session_gen, CommunicationTransport::Wifi(wifi))?;
                Ok(ConnectOutcome::Listening { status })
            }
            ConnectionRequest::Simulated => {
                let (mock, auth) = MockTransport::connect(
                    session_gen,
                    Arc::clone(&self.keys),
                    self.events_tx.clone(),
                )
                .map_err(ServiceError::Transport)?;
                self.install(
                    session_gen,
                    CommunicationTransport::Simulated(Box::new(mock)),
                )?;
                self.request_rediscovery(session_gen, None)?;
                let _ = self.events_tx.send(TransportEvent {
                    session_gen,
                    payload: TransportEventPayload::Auth(auth.clone()),
                });
                Ok(ConnectOutcome::Connected { auth })
            }
        }
    }

    /// Serializes transport teardown on the background worker for the specified generation.
    pub fn disconnect(&self, generation: u64) {
        if let Ok(_transition) = self.transitions.lock() {
            let _ = self.close_active(generation);
        }
    }

    /// Sends a protocol command strictly to the session generation that queued it.
    pub fn send(
        &self,
        generation: u64,
        wifi_peer: Option<u64>,
        command: &IncomingCommand,
    ) -> Result<(), ServiceError> {
        self.with_active(generation, |transport| {
            transport.send_command(wifi_peer, command)
        })
    }

    /// Sends `SystemCommand::Rediscover` on the active transport.
    pub fn request_rediscovery(
        &self,
        generation: u64,
        wifi_peer: Option<u64>,
    ) -> Result<(), ServiceError> {
        self.send(generation, wifi_peer, &rediscover_command())
    }

    /// Drains up to `max_events` queued incoming [`TransportEvent`]s without blocking.
    pub fn drain_events(&self, max_events: usize) -> Vec<TransportEvent> {
        let mut batch = Vec::new();
        if let Ok(rx) = self.events_rx.lock() {
            while batch.len() < max_events {
                match rx.try_recv() {
                    Ok(ev) => batch.push(ev),
                    Err(_) => break,
                }
            }
        }
        batch
    }

    /// Executes a strongly typed device security / key-store command.
    pub fn execute_security(
        &self,
        generation: u64,
        command: SecurityCommand,
    ) -> Result<Vec<String>, ServiceError> {
        match command {
            SecurityCommand::ProvisionKey => {
                self.with_active(generation, |t| t.provision_device_key())?;
                Ok(self.list_paired_devices())
            }
            SecurityCommand::ClearKey => {
                self.with_active(generation, |t| t.clear_device_key())?;
                Ok(self.list_paired_devices())
            }
            SecurityCommand::ForgetDevice { device_id } => {
                self.keys
                    .lock()
                    .map_err(|e| ServiceError::Transport(e.to_string()))?
                    .remove(&device_id)
                    .map_err(ServiceError::Transport)?;
                Ok(self.list_paired_devices())
            }
        }
    }

    /// Returns the IDs (never raw keys) of all paired devices known to this desktop.
    pub fn list_paired_devices(&self) -> Vec<String> {
        self.keys
            .lock()
            .map(|guard| guard.device_ids())
            .unwrap_or_default()
    }

    fn ensure_current(&self, generation: u64) -> Result<(), ServiceError> {
        if self.generation.load(Ordering::Acquire) == generation {
            Ok(())
        } else {
            Err(ServiceError::StaleSession)
        }
    }

    fn with_active(
        &self,
        generation: u64,
        action: impl FnOnce(&CommunicationTransport) -> Result<(), ServiceError>,
    ) -> Result<(), ServiceError> {
        let guard = self
            .active
            .lock()
            .map_err(|e| ServiceError::Transport(e.to_string()))?;
        self.ensure_current(generation)?;
        let (_, transport) = guard
            .as_ref()
            .filter(|(installed, _)| *installed == generation)
            .ok_or(ServiceError::NotConnected)?;
        action(transport)
    }

    fn close_active(&self, generation: u64) -> Result<(), ServiceError> {
        let previous = {
            let mut guard = self
                .active
                .lock()
                .map_err(|e| ServiceError::Transport(e.to_string()))?;
            self.ensure_current(generation)?;
            guard.take()
        };
        // Port closure and thread joins can block; always drop outside the mutex.
        drop(previous);
        self.ensure_current(generation)
    }

    fn install(
        &self,
        generation: u64,
        transport: CommunicationTransport,
    ) -> Result<(), ServiceError> {
        let previous = {
            let mut guard = self
                .active
                .lock()
                .map_err(|e| ServiceError::Transport(e.to_string()))?;
            self.ensure_current(generation)?;
            guard.replace((generation, transport))
        };
        drop(previous);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_workers_cannot_command_or_close_the_replacement_transport() {
        let service = Service::new(DeviceKeys::default());
        service.select_generation(1);
        service.connect(ConnectionRequest::Simulated, 1).unwrap();
        assert_eq!(
            service.active_transport_kind(),
            Some(TransportKind::Simulated)
        );
        service.request_rediscovery(1, None).unwrap();

        service.select_generation(2);
        assert_eq!(
            service.request_rediscovery(1, None),
            Err(ServiceError::StaleSession)
        );

        service.select_generation(3);
        service.connect(ConnectionRequest::Simulated, 3).unwrap();
        service.disconnect(2);
        assert_eq!(
            service
                .connect(ConnectionRequest::Simulated, 1)
                .unwrap_err(),
            ServiceError::StaleSession
        );
        assert_eq!(
            service.execute_security(1, SecurityCommand::ProvisionKey),
            Err(ServiceError::StaleSession)
        );
        assert!(matches!(
            service.execute_security(3, SecurityCommand::ProvisionKey),
            Err(ServiceError::UnsupportedForTransport(_))
        ));
        service.request_rediscovery(3, None).unwrap();
        assert!(!service.drain_events(64).is_empty());

        service.select_generation(4);
        service.disconnect(4);
        assert_eq!(
            service.request_rediscovery(4, None),
            Err(ServiceError::NotConnected)
        );
        assert_eq!(service.active_transport_kind(), None);
    }
}
