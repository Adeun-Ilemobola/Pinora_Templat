//! Strongly typed application-level commands dispatched into [`crate::state::AppState`].
//!
//! Keeps a clean separation between:
//! - Protocol wire commands (`pinora_protocol::{IncomingCommand, ModuleCommand}`)
//! - Application commands ([`AppCommand`]) coordinated by `AppState` and [`crate::services::Service`]

use pinora_protocol::IncomingCommand;

use crate::services::{ConnectionRequest, SecurityCommand};

/// Strongly typed application-level command enum processed by [`crate::state::AppState::dispatch`].
#[derive(Debug, Clone)]
pub enum AppCommand {
    /// Open or start a device communication transport via [`crate::services::Service`].
    Connect(ConnectionRequest),
    /// Close the active transport and reset per-session state.
    Disconnect,
    /// Queue a strongly typed protocol command onto the FIFO outbound channel.
    SendDeviceCommand(IncomingCommand),
    /// Run a protocol v2 security / paired-key store operation.
    Security(SecurityCommand),
    /// Refresh USB Serial and Bluetooth Classic SPP port inventories off the UI thread.
    RefreshPorts { force_bluetooth: bool },
    /// Clear bounded protocol log history.
    ClearLogs,
    /// Clear bounded raw device console history.
    ClearConsole,
    /// Clear accumulated LiDAR scan measurements for the given module ID across
    /// all visualization modes without sending hardware commands.
    ClearLidarScan { module_id: String },
}
