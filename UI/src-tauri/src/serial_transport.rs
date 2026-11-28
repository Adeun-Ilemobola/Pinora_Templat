//! COM-port transport (USB serial or a paired Bluetooth SPP virtual port).
//!
//! One port is open at a time. A reader thread owns a cloned handle. Lines are framed
//! by the shared [`LineFramer`] (bounded at 8 KiB since Phase 2B; unbounded before,
//! PIN-TPL-016) and classified by [`crate::line_classifier`]: protocol messages go
//! out as `espState`, other lines as `espConsole` (Phase 1C), and authentication
//! messages are handled here and never forwarded (Phase 2B).
//!
//! Authentication (Phase 2B, PIN-TPL-003): writes go through one [`ComLink`], which
//! holds the port and its [`AuthLink`]. A Bluetooth link starts the handshake as soon
//! as the reader runs and then signs every command; a USB link never authenticates
//! but is the only one that can pair a device.

use serde::Serialize;
use tauri::AppHandle;

use serialport::SerialPort;
use std::fmt;
use std::io::{Read, Write};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread::JoinHandle;
use std::time::Duration;

use pinora_protocol::auth::AuthStatus;
use pinora_protocol::framing::{Frame, LineFramer, MAX_LINE_BYTES};

use crate::auth_link::{
    dispatch_outcomes, emit_auth_events, random_nonce, AuthLink, LinkKind, AUTH_EVENT,
};
use crate::device_keys::DeviceKeys;
use crate::events::{emit_serialized, EventSink};
use crate::line_classifier::{classify, ComLine, CONSOLE_EVENT, PROTOCOL_EVENT};

#[derive(Debug, Clone)]
pub(crate) enum TransportError {
    ConnectionFailed {
        message: String,
        raw_error: Option<String>,
    },
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::ConnectionFailed {
                message,
                raw_error: Some(raw),
            } => write!(f, "{message}: {raw}"),
            TransportError::ConnectionFailed {
                message,
                raw_error: None,
            } => f.write_str(message),
        }
    }
}

impl std::error::Error for TransportError {}

/// Returned to the frontend by `start_port` on success (serialized as `"Connected"`;
/// failures return the error message since Phase 3A).
#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) enum ConnectionType {
    Connected,
}

/// Which kind of COM port is open; only USB serial gets the DTR/RTS reset pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransportType {
    Serial,
    Bluetooth,
}

impl TransportType {
    /// The event that reports this transport's connection loss (contract C-07).
    /// `serialConnection` was added in Phase 2A (PIN-TPL-012); before that a USB
    /// disconnect was not reported at all.
    pub(crate) fn connection_event(self) -> &'static str {
        match self {
            TransportType::Serial => "serialConnection",
            TransportType::Bluetooth => "bluetoothConnection",
        }
    }

    fn link_kind(self) -> LinkKind {
        match self {
            TransportType::Serial => LinkKind::UsbSerial,
            TransportType::Bluetooth => LinkKind::Bluetooth,
        }
    }
}

/// The write half of the open COM port and its authentication state.
pub(crate) struct ComLink {
    writer: Box<dyn SerialPort>,
    pub(crate) auth: AuthLink,
}

impl ComLink {
    /// Writes one complete line (it must end with `\n`).
    pub(crate) fn write_line(&mut self, line: &str) -> std::io::Result<()> {
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()
    }
}

pub(crate) type LinkSlot = Arc<Mutex<Option<(u64, Arc<Mutex<ComLink>>)>>>;

/// Owned reader handle returned by [`AppState::take_active`] so callers can join
/// the reader thread without holding `Mutex<AppState>`.
pub(crate) struct ActiveReader {
    thread: Option<JoinHandle<()>>,
    running: Arc<AtomicBool>,
}

impl ActiveReader {
    pub(crate) fn shutdown(&mut self) {
        self.running.store(false, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        log::info!("Shutting down connection");
    }
}

impl Drop for ActiveReader {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.shutdown();
        }
    }
}

pub(crate) type PortPair = (Box<dyn SerialPort>, Box<dyn SerialPort>);

/// Opens and configures a serial/SPP port (including USB DTR/RTS reset pulse) without
/// holding `Mutex<AppState>`.
pub(crate) fn open_configured_port(
    name: &str,
    rate: u32,
    transport: TransportType,
) -> Result<PortPair, TransportError> {
    if name.is_empty() || rate == 0 {
        return Err(TransportError::ConnectionFailed {
            message: "Serial port name or rate is not set".to_string(),
            raw_error: None,
        });
    }
    let mut port = serialport::new(name, rate)
        .timeout(Duration::from_millis(10))
        .open()
        .map_err(|e| TransportError::ConnectionFailed {
            message: "Failed to open serial port".to_string(),
            raw_error: Some(e.to_string()),
        })?;
    if matches!(transport, TransportType::Serial) {
        // USB control-line sequencing can reset the board; SPP virtual ports skip it.
        port.write_data_terminal_ready(false)
            .map_err(|e| TransportError::ConnectionFailed {
                message: "Failed to set DTR".to_string(),
                raw_error: Some(e.to_string()),
            })?;
        port.write_request_to_send(true)
            .map_err(|e| TransportError::ConnectionFailed {
                message: "Failed to assert RTS".to_string(),
                raw_error: Some(e.to_string()),
            })?;
        std::thread::sleep(Duration::from_millis(100));
        port.write_request_to_send(false)
            .map_err(|e| TransportError::ConnectionFailed {
                message: "Failed to release RTS".to_string(),
                raw_error: Some(e.to_string()),
            })?;
    }
    let reader_port = port
        .try_clone()
        .map_err(|e| TransportError::ConnectionFailed {
            message: "Failed to clone serial port".to_string(),
            raw_error: Some(e.to_string()),
        })?;
    Ok((port, reader_port))
}

/// Clears `slot` only if it still holds connection `id`.
fn clear_slot_if_current(slot: &LinkSlot, id: u64) -> bool {
    let Ok(mut guard) = slot.lock() else {
        return false;
    };
    if guard.as_ref().map(|(current_id, _)| *current_id) == Some(id) {
        *guard = None;
        true
    } else {
        false
    }
}

/// Managed Tauri state for the COM-port connection.
pub(crate) struct AppState {
    active: Option<ActiveReader>,
    link_slot: LinkSlot,
    next_id: u64,
    keys: Arc<Mutex<DeviceKeys>>,
}

impl AppState {
    pub(crate) fn new(keys: Arc<Mutex<DeviceKeys>>) -> Self {
        Self {
            active: None,
            link_slot: Arc::new(Mutex::new(None)),
            next_id: 0,
            keys,
        }
    }

    /// Returns the active [`ComLink`] if a connection is currently open.
    pub(crate) fn current_link(&self) -> Option<Arc<Mutex<ComLink>>> {
        self.link_slot
            .lock()
            .ok()?
            .as_ref()
            .map(|(_, link)| Arc::clone(link))
    }

    /// Detaches the current connection and clears its link slot so the caller can
    /// join the reader thread outside `Mutex<AppState>`.
    pub(crate) fn take_active(&mut self) -> Option<ActiveReader> {
        if let Ok(mut slot) = self.link_slot.lock() {
            *slot = None;
        }
        if let Some(active) = &self.active {
            active.running.store(false, Ordering::Release);
        }
        self.active.take()
    }

    pub(crate) fn shutdown(&mut self) {
        if let Some(mut active) = self.take_active() {
            active.shutdown();
        }
    }

    /// The current link's authentication status (`Idle` when no port is open).
    pub(crate) fn auth_status(&self) -> AuthStatus {
        self.current_link()
            .and_then(|link| link.lock().ok().map(|link| link.auth.status()))
            .unwrap_or(AuthStatus::Idle)
    }

    /// Installs an already-opened port pair, spawns the reader thread, and starts
    /// the Bluetooth handshake when applicable. Returns any previous reader to shut
    /// down outside the lock, and rolls back cleanly if the initial write fails.
    pub(crate) fn install_connection(
        &mut self,
        app: AppHandle,
        port: Box<dyn SerialPort>,
        mut reader_port: Box<dyn SerialPort>,
        transport: TransportType,
    ) -> Result<(Option<ActiveReader>, AuthStatus), TransportError> {
        let nonce = if transport == TransportType::Bluetooth {
            Some(
                random_nonce().map_err(|error| TransportError::ConnectionFailed {
                    message: "Could not generate a nonce".to_string(),
                    raw_error: Some(error),
                })?,
            )
        } else {
            None
        };

        let previous = self.take_active();

        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        let link = Arc::new(Mutex::new(ComLink {
            writer: port,
            auth: AuthLink::new(transport.link_kind()),
        }));
        let running = Arc::new(AtomicBool::new(true));

        if let Ok(mut slot) = self.link_slot.lock() {
            *slot = Some((id, Arc::clone(&link)));
        }

        let reader_running = Arc::clone(&running);
        let reader_link = Arc::clone(&link);
        let reader_slot = Arc::clone(&self.link_slot);
        let reader_keys = Arc::clone(&self.keys);
        let reader_app = app.clone();

        // The cloned handle owns reads; complete lines are classified and forwarded.
        let reader_thread = std::thread::spawn(move || {
            let mut buffer = [0u8; 1024];
            let mut framer = LineFramer::new(MAX_LINE_BYTES);

            while reader_running.load(Ordering::Acquire) {
                let count = match reader_port.read(&mut buffer) {
                    Ok(0) => {
                        // Guard against 100% CPU busy-spin on POSIX EOF/empty reads.
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Ok(count) => count,
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted
                        ) =>
                    {
                        continue;
                    }
                    Err(error) => {
                        // Release the dead COM handle immediately so Wi-Fi fallback
                        // and OS port release do not wait for a manual `stop_port`.
                        log::warn!("Port read failed: {error}");
                        clear_slot_if_current(&reader_slot, id);
                        if reader_running.load(Ordering::Acquire) {
                            reader_app
                                .emit_text(transport.connection_event(), "Disconnected".into());
                            emit_serialized(&reader_app, AUTH_EVENT, &AuthStatus::Idle);
                        }
                        break;
                    }
                };
                for frame in framer.push(&buffer[..count]) {
                    match frame {
                        Frame::Line(line) => {
                            handle_line(&line, &reader_app, &reader_link, &reader_keys)
                        }
                        Frame::Overflow => {
                            log::warn!("COM line longer than {MAX_LINE_BYTES} bytes; discarded")
                        }
                    }
                }
            }
        });

        self.active = Some(ActiveReader {
            thread: Some(reader_thread),
            running,
        });

        // Start the handshake on Bluetooth once the reader is listening.
        let status = match nonce {
            Some(nonce) => {
                let write_result = {
                    let mut guard = link.lock().map_err(|_| TransportError::ConnectionFailed {
                        message: "Connection state poisoned".to_string(),
                        raw_error: None,
                    })?;
                    match guard.auth.begin(nonce) {
                        Some(begin) => guard.write_line(&begin).map(|()| guard.auth.status()),
                        None => Ok(guard.auth.status()),
                    }
                };
                match write_result {
                    Ok(status) => status,
                    Err(error) => {
                        // Roll back the reader thread and link slot so a failed
                        // connect never leaks background tasks or COM handles.
                        self.shutdown();
                        return Err(TransportError::ConnectionFailed {
                            message: "Failed to start authentication".to_string(),
                            raw_error: Some(error.to_string()),
                        });
                    }
                }
            }
            None => AuthStatus::Idle,
        };

        Ok((previous, status))
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Forwards one COM line to the WebView, or handles it here if it is an `Auth`
/// message (handshake replies, pairing results). Lock order: link, then keys.
/// WebView events are emitted after releasing transport locks.
pub(crate) fn handle_line<S: EventSink>(
    line: &[u8],
    sink: &S,
    link: &Mutex<ComLink>,
    keys: &Mutex<DeviceKeys>,
) {
    match classify(line) {
        ComLine::Protocol(text) => sink.emit_text(PROTOCOL_EVENT, text),
        ComLine::Console(text) => sink.emit_text(CONSOLE_EVENT, text),
        ComLine::Auth(message) => {
            let events = {
                let Ok(mut link) = link.lock() else {
                    return;
                };
                let outcomes = match keys.lock() {
                    Ok(mut keys) => link.auth.on_auth_message(message, &mut keys),
                    Err(_) => return,
                };
                dispatch_outcomes(outcomes, |reply| link.write_line(reply))
            };
            emit_auth_events(sink, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{clear_slot_if_current, LinkSlot, TransportError, TransportType};
    use std::sync::{Arc, Mutex};

    #[test]
    fn each_transport_reports_its_own_disconnect_event() {
        assert_eq!(TransportType::Serial.connection_event(), "serialConnection");
        assert_eq!(
            TransportType::Bluetooth.connection_event(),
            "bluetoothConnection"
        );
    }

    #[test]
    fn transport_error_displays_human_readable_message() {
        let with_raw = TransportError::ConnectionFailed {
            message: "Failed to open serial port".into(),
            raw_error: Some("Access denied".into()),
        };
        assert_eq!(
            with_raw.to_string(),
            "Failed to open serial port: Access denied"
        );
        let without_raw = TransportError::ConnectionFailed {
            message: "Serial port name or rate is not set".into(),
            raw_error: None,
        };
        assert_eq!(
            without_raw.to_string(),
            "Serial port name or rate is not set"
        );
    }

    #[test]
    fn clear_slot_if_current_respects_generation_id() {
        let slot: LinkSlot = Arc::new(Mutex::new(None));
        assert!(!clear_slot_if_current(&slot, 1));
    }
}
