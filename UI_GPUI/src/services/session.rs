//! Unified [`SessionManager`] owning at most one active hardware/simulated transport
//! and coordinating paired-device keys, command dispatch, and clean shutdown.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use pinora_protocol::IncomingCommand;

use crate::services::auth_link::{DeviceAuthState, rediscover_command};
use crate::services::bluetooth_ports::{list_bluetooth_ports, list_serial_ports};
use crate::services::device_keys::DeviceKeys;
use crate::services::mock_transport::MockTransport;
use crate::services::serial_transport::{ComKind, SerialTransport};
use crate::services::wifi_transport::{WifiListenerStatus, WifiTransport};
use crate::services::{TransportEvent, TransportEventPayload};

enum ActiveTransport {
    Serial(SerialTransport),
    Wifi(WifiTransport),
    Simulated(Box<MockTransport>),
}

/// Thread-safe backend session controller shared by [`crate::state::AppState`]
/// and background connection workers.
pub struct SessionManager {
    generation: AtomicU64,
    transitions: Mutex<()>,
    active: Mutex<Option<(u64, ActiveTransport)>>,
    keys: Arc<Mutex<DeviceKeys>>,
    events_tx: mpsc::Sender<TransportEvent>,
}

impl SessionManager {
    pub fn new(keys: DeviceKeys) -> (Self, mpsc::Receiver<TransportEvent>) {
        let (events_tx, events_rx) = mpsc::channel();
        (
            Self {
                generation: AtomicU64::new(0),
                transitions: Mutex::new(()),
                active: Mutex::new(None),
                keys: Arc::new(Mutex::new(keys)),
                events_tx,
            },
            events_rx,
        )
    }

    /// Invalidates queued work immediately without waiting on port I/O.
    pub(crate) fn select_generation(&self, generation: u64) {
        self.generation.store(generation, Ordering::Release);
    }

    /// Serializes transport replacement and shutdown on the background worker.
    pub(crate) fn disconnect(&self, generation: u64) {
        if let Ok(_transition) = self.transitions.lock() {
            let _ = self.close_active(generation);
        }
    }

    /// Opens a USB Serial port (with DTR/RTS reset pulse) and sends `Rediscover`.
    pub fn connect_serial(
        &self,
        port_name: &str,
        baud_rate: u32,
        session_gen: u64,
    ) -> Result<DeviceAuthState, String> {
        let _transition = self.transitions.lock().map_err(|e| e.to_string())?;
        self.close_active(session_gen)?;
        if !list_serial_ports()?
            .iter()
            .any(|port| port.name.eq_ignore_ascii_case(port_name))
        {
            return Err(format!("{port_name} is not a detected USB serial port"));
        }
        self.ensure_current(session_gen)?;
        let (transport, auth) = SerialTransport::open(
            port_name,
            baud_rate,
            ComKind::UsbSerial,
            session_gen,
            Arc::clone(&self.keys),
            self.events_tx.clone(),
        )
        .map_err(|err| err.to_string())?;

        self.install(session_gen, ActiveTransport::Serial(transport))?;
        if let Err(err) = self.request_rediscovery(session_gen, None) {
            log::warn!("Rediscovery request after USB Serial connect failed: {err}");
        }
        let _ = self.events_tx.send(TransportEvent {
            session_gen,
            payload: TransportEventPayload::Auth(auth.clone()),
        });
        Ok(auth)
    }

    /// Opens a paired outgoing Bluetooth Classic SPP COM port (verifying it against
    /// outgoing SPP discovery, without DTR/RTS pulse), runs protocol v2 handshake,
    /// and sends `Rediscover`.
    pub fn connect_bluetooth(
        &self,
        port_name: &str,
        session_gen: u64,
    ) -> Result<DeviceAuthState, String> {
        let _transition = self.transitions.lock().map_err(|e| e.to_string())?;
        self.close_active(session_gen)?;
        let available = list_bluetooth_ports(false)?;
        if !available
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(port_name))
        {
            return Err(format!(
                "{port_name} is not a paired outgoing Bluetooth COM port"
            ));
        }

        self.ensure_current(session_gen)?;
        let (transport, auth) = SerialTransport::open(
            port_name,
            115_200,
            ComKind::BluetoothSpp,
            session_gen,
            Arc::clone(&self.keys),
            self.events_tx.clone(),
        )
        .map_err(|err| format!("Bluetooth SPP connection failed: {err}"))?;

        self.install(session_gen, ActiveTransport::Serial(transport))?;
        if let Err(err) = self.request_rediscovery(session_gen, None) {
            log::warn!("Rediscovery request after Bluetooth connect failed: {err}");
        }
        let _ = self.events_tx.send(TransportEvent {
            session_gen,
            payload: TransportEventPayload::Auth(auth.clone()),
        });
        Ok(auth)
    }

    /// Starts the authenticated Wi-Fi TCP listener on `(bind, port)`.
    pub fn start_wifi_listener(
        &self,
        port: u16,
        bind: Option<&str>,
        session_gen: u64,
    ) -> Result<WifiListenerStatus, String> {
        let _transition = self.transitions.lock().map_err(|e| e.to_string())?;
        self.close_active(session_gen)?;
        let wifi = WifiTransport::start(
            port,
            bind,
            session_gen,
            Arc::clone(&self.keys),
            self.events_tx.clone(),
        )?;
        let status = wifi.status();
        self.install(session_gen, ActiveTransport::Wifi(wifi))?;
        Ok(status)
    }

    /// Connects the opt-in deterministic simulated ESP32 transport (always badged `Simulated`).
    pub fn connect_simulated(&self, session_gen: u64) -> Result<DeviceAuthState, String> {
        let _transition = self.transitions.lock().map_err(|e| e.to_string())?;
        self.close_active(session_gen)?;
        let (mock, auth) =
            MockTransport::connect(session_gen, Arc::clone(&self.keys), self.events_tx.clone())?;
        self.install(session_gen, ActiveTransport::Simulated(Box::new(mock)))?;
        self.request_rediscovery(session_gen, None)?;
        let _ = self.events_tx.send(TransportEvent {
            session_gen,
            payload: TransportEventPayload::Auth(auth.clone()),
        });
        Ok(auth)
    }

    /// Sends only to the connection from which the command was queued.
    pub(crate) fn send_command(
        &self,
        generation: u64,
        wifi_peer: Option<u64>,
        command: &IncomingCommand,
    ) -> Result<(), String> {
        self.with_active(generation, |transport| match transport {
            ActiveTransport::Serial(serial) => serial.send_command(command),
            ActiveTransport::Wifi(wifi) => {
                let peer = wifi_peer.ok_or("No authenticated Wi-Fi device connected")?;
                wifi.send_command(peer, command)
            }
            ActiveTransport::Simulated(mock) => mock.send_command(command),
        })
    }

    /// Sends `Rediscover` on the active transport (used after Wi-Fi peer connects).
    pub(crate) fn request_rediscovery(
        &self,
        generation: u64,
        wifi_peer: Option<u64>,
    ) -> Result<(), String> {
        self.send_command(generation, wifi_peer, &rediscover_command())
    }

    /// Requests device key provisioning over USB Serial only.
    pub(crate) fn provision_device_key(&self, generation: u64) -> Result<(), String> {
        self.with_active(generation, |transport| match transport {
            ActiveTransport::Serial(s) => s.provision_device_key(),
            _ => Err("Connect to the device over USB serial to pair it".into()),
        })
    }

    /// Requests clearing the device key on the ESP32 over USB Serial only.
    pub(crate) fn clear_device_key(&self, generation: u64) -> Result<(), String> {
        self.with_active(generation, |transport| match transport {
            ActiveTransport::Serial(s) => s.clear_device_key(),
            _ => Err("Connect to the device over USB serial to clear its key".into()),
        })
    }

    /// Returns the IDs (never the secrets) of all paired devices known to this desktop.
    pub fn list_paired_devices(&self) -> Vec<String> {
        self.keys
            .lock()
            .map(|guard| guard.device_ids())
            .unwrap_or_default()
    }

    /// Forgets a paired device key locally on this desktop.
    pub fn forget_device_key(&self, device_id: &str) -> Result<bool, String> {
        self.keys
            .lock()
            .map_err(|e| e.to_string())?
            .remove(device_id)
    }

    fn ensure_current(&self, generation: u64) -> Result<(), String> {
        if self.generation.load(Ordering::Acquire) == generation {
            Ok(())
        } else {
            Err("The device connection changed before the operation completed".into())
        }
    }

    fn with_active(
        &self,
        generation: u64,
        action: impl FnOnce(&ActiveTransport) -> Result<(), String>,
    ) -> Result<(), String> {
        let guard = self.active.lock().map_err(|e| e.to_string())?;
        self.ensure_current(generation)?;
        let (_, transport) = guard
            .as_ref()
            .filter(|(installed, _)| *installed == generation)
            .ok_or("No active device connection")?;
        action(transport)
    }

    fn close_active(&self, generation: u64) -> Result<(), String> {
        let previous = {
            let mut guard = self.active.lock().map_err(|e| e.to_string())?;
            self.ensure_current(generation)?;
            guard.take()
        };
        // Port closure and thread joins can block. Leave the active slot unlocked.
        drop(previous);
        self.ensure_current(generation)
    }

    fn install(&self, generation: u64, transport: ActiveTransport) -> Result<(), String> {
        let previous = {
            let mut guard = self.active.lock().map_err(|e| e.to_string())?;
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
        let (session, _events) = SessionManager::new(DeviceKeys::default());
        session.select_generation(1);
        session.connect_simulated(1).unwrap();
        session.request_rediscovery(1, None).unwrap();

        session.select_generation(2);
        assert!(session.request_rediscovery(1, None).is_err());

        session.select_generation(3);
        session.connect_simulated(3).unwrap();
        session.disconnect(2);
        assert!(session.connect_simulated(1).is_err());
        assert!(session.provision_device_key(1).is_err());
        assert!(session.clear_device_key(1).is_err());
        session.request_rediscovery(3, None).unwrap();

        session.select_generation(4);
        session.disconnect(4);
        assert!(session.request_rediscovery(4, None).is_err());
    }
}
