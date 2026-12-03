//! Unified [`SessionManager`] owning at most one active hardware/simulated transport
//! and coordinating paired-device keys, command dispatch, and clean shutdown.

use std::sync::{Arc, Mutex, mpsc};

use pinora_protocol::IncomingCommand;

use crate::services::auth_link::{DeviceAuthState, rediscover_command};
use crate::services::bluetooth_ports::list_bluetooth_ports;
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
    active: Mutex<Option<ActiveTransport>>,
    keys: Arc<Mutex<DeviceKeys>>,
    events_tx: mpsc::Sender<TransportEvent>,
}

impl SessionManager {
    pub fn new(keys: DeviceKeys) -> (Self, mpsc::Receiver<TransportEvent>) {
        let (events_tx, events_rx) = mpsc::channel();
        (
            Self {
                active: Mutex::new(None),
                keys: Arc::new(Mutex::new(keys)),
                events_tx,
            },
            events_rx,
        )
    }

    /// Shuts down any active transport outside the session mutex so reader/accept
    /// thread joins never deadlock.
    pub fn disconnect(&self) {
        let previous = self.active.lock().ok().and_then(|mut guard| guard.take());
        drop(previous);
    }

    /// Opens a USB Serial port (with DTR/RTS reset pulse) and sends `Rediscover`.
    pub fn connect_serial(
        &self,
        port_name: &str,
        baud_rate: u32,
        session_gen: u64,
    ) -> Result<DeviceAuthState, String> {
        self.disconnect();
        let (transport, auth) = SerialTransport::open(
            port_name,
            baud_rate,
            ComKind::UsbSerial,
            session_gen,
            Arc::clone(&self.keys),
            self.events_tx.clone(),
        )
        .map_err(|err| err.to_string())?;

        if let Err(err) = transport.send_command(&rediscover_command()) {
            log::warn!("Rediscovery request after USB Serial connect failed: {err}");
        }
        self.install(ActiveTransport::Serial(transport))?;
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
        let available = list_bluetooth_ports(false)?;
        if !available
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(port_name))
        {
            return Err(format!(
                "{port_name} is not a paired outgoing Bluetooth COM port"
            ));
        }

        self.disconnect();
        let (transport, auth) = SerialTransport::open(
            port_name,
            115_200,
            ComKind::BluetoothSpp,
            session_gen,
            Arc::clone(&self.keys),
            self.events_tx.clone(),
        )
        .map_err(|err| format!("Bluetooth SPP connection failed: {err}"))?;

        if let Err(err) = transport.send_command(&rediscover_command()) {
            log::warn!("Rediscovery request after Bluetooth connect failed: {err}");
        }
        self.install(ActiveTransport::Serial(transport))?;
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
        self.disconnect();
        let wifi = WifiTransport::start(
            port,
            bind,
            session_gen,
            Arc::clone(&self.keys),
            self.events_tx.clone(),
        )?;
        let status = wifi.status();
        self.install(ActiveTransport::Wifi(wifi))?;
        Ok(status)
    }

    /// Connects the opt-in deterministic simulated ESP32 transport (always badged `Simulated`).
    pub fn connect_simulated(&self, session_gen: u64) -> Result<DeviceAuthState, String> {
        self.disconnect();
        let (mock, auth) =
            MockTransport::connect(session_gen, Arc::clone(&self.keys), self.events_tx.clone())?;
        mock.send_command(&rediscover_command())?;
        self.install(ActiveTransport::Simulated(Box::new(mock)))?;
        let _ = self.events_tx.send(TransportEvent {
            session_gen,
            payload: TransportEventPayload::Auth(auth.clone()),
        });
        Ok(auth)
    }

    /// Sends a typed [`IncomingCommand`] over whichever transport is currently active.
    pub fn send_command(&self, command: &IncomingCommand) -> Result<(), String> {
        let guard = self.active.lock().map_err(|e| e.to_string())?;
        match guard.as_ref() {
            Some(ActiveTransport::Serial(s)) => s.send_command(command),
            Some(ActiveTransport::Wifi(w)) => w.send_command(command),
            Some(ActiveTransport::Simulated(m)) => m.send_command(command),
            None => Err("No active device connection".into()),
        }
    }

    /// Sends `Rediscover` on the active transport (used after Wi-Fi peer connects).
    pub fn request_rediscovery(&self) -> Result<(), String> {
        self.send_command(&rediscover_command())
    }

    /// Requests device key provisioning over USB Serial only.
    pub fn provision_device_key(&self) -> Result<(), String> {
        let guard = self.active.lock().map_err(|e| e.to_string())?;
        match guard.as_ref() {
            Some(ActiveTransport::Serial(s)) => s.provision_device_key(),
            _ => Err("Connect to the device over USB serial to pair it".into()),
        }
    }

    /// Requests clearing the device key on the ESP32 over USB Serial only.
    pub fn clear_device_key(&self) -> Result<(), String> {
        let guard = self.active.lock().map_err(|e| e.to_string())?;
        match guard.as_ref() {
            Some(ActiveTransport::Serial(s)) => s.clear_device_key(),
            _ => Err("Connect to the device over USB serial to clear its key".into()),
        }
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

    pub fn wifi_status(&self) -> WifiListenerStatus {
        let Ok(guard) = self.active.lock() else {
            return WifiListenerStatus::stopped();
        };
        match guard.as_ref() {
            Some(ActiveTransport::Wifi(w)) => w.status(),
            _ => WifiListenerStatus::stopped(),
        }
    }

    fn install(&self, transport: ActiveTransport) -> Result<(), String> {
        let previous = {
            let mut guard = self.active.lock().map_err(|e| e.to_string())?;
            guard.replace(transport)
        };
        drop(previous);
        Ok(())
    }
}

impl Drop for SessionManager {
    fn drop(&mut self) {
        self.disconnect();
    }
}
