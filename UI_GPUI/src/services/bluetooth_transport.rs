//! Dedicated Bluetooth Classic SPP transport implementation.
//!
//! Encapsulates Bluetooth-specific outgoing COM port verification, fixed SPP
//! framing/handshake rules (no DTR/RTS reset pulse, mandatory protocol v2 HMAC
//! session), and clean shutdown on drop.

use std::sync::{Arc, Mutex, mpsc};

use pinora_protocol::IncomingCommand;

use crate::services::TransportEvent;
use crate::services::auth_link::DeviceAuthState;
use crate::services::bluetooth_ports::{PortInfo, list_bluetooth_ports};
use crate::services::device_keys::DeviceKeys;
use crate::services::serial_transport::{ComKind, SerialTransport};

/// Default virtual COM baud rate used when opening Windows Classic SPP ports.
pub const BLUETOOTH_SPP_BAUD: u32 = 115_200;

/// Self-contained Bluetooth Classic SPP transport connection.
pub struct BluetoothTransport {
    link: SerialTransport,
}

impl BluetoothTransport {
    /// Lists paired outgoing Bluetooth Classic SPP COM ports (cached with 10 s TTL).
    pub fn discover_ports(force_refresh: bool) -> Result<Vec<PortInfo>, String> {
        list_bluetooth_ports(force_refresh)
    }

    /// Validates that `port_name` is a paired outgoing Bluetooth COM port and opens
    /// the SPP link without toggling DTR/RTS.
    pub fn connect(
        port_name: &str,
        session_gen: u64,
        keys: Arc<Mutex<DeviceKeys>>,
        events: mpsc::Sender<TransportEvent>,
    ) -> Result<(Self, DeviceAuthState), String> {
        let trimmed = port_name.trim();
        if trimmed.is_empty() {
            return Err("Select a paired outgoing Bluetooth COM port before connecting.".into());
        }

        let available = Self::discover_ports(false)?;
        if !available
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(trimmed))
        {
            return Err(format!(
                "{trimmed} is not a paired outgoing Bluetooth COM port"
            ));
        }

        let (link, auth) = SerialTransport::open(
            trimmed,
            BLUETOOTH_SPP_BAUD,
            ComKind::BluetoothSpp,
            session_gen,
            keys,
            events,
        )
        .map_err(|err| format!("Bluetooth SPP connection failed: {err}"))?;

        Ok((Self { link }, auth))
    }

    pub fn port_name(&self) -> &str {
        self.link.port_name()
    }

    /// Signs (protocol v2 HMAC) and transmits a command over the active SPP link.
    pub fn send_command(&self, command: &IncomingCommand) -> Result<(), String> {
        self.link.send_command(command)
    }
}
