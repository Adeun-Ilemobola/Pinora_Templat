//! COM-port transport shared by USB Serial and paired Bluetooth Classic SPP.
//!
//! Preserves all MERIDIAN reliability invariants (`ISS-0016`):
//! - Port open, DTR/RTS reset pulse (USB only), and reader thread join run outside
//!   session locks.
//! - 8 KiB bounded [`LineFramer`] with overflow resynchronization.
//! - Generation-tagged link slot prevents stale reader threads from clearing a newer
//!   connection or emitting stale disconnect banners.
//! - Lock order: `ComLink` → `DeviceKeys`; locks are dropped before sending channel events.

use std::fmt;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use pinora_protocol::IncomingCommand;
use pinora_protocol::framing::{Frame, LineFramer, MAX_LINE_BYTES};
use serialport::SerialPort;

use crate::services::auth_link::{AuthLink, AuthOutcome, DeviceAuthState, LinkKind, random_nonce};
use crate::services::device_keys::DeviceKeys;
use crate::services::line_classifier::{IncomingLine, classify_line};
use crate::services::{TransportEvent, TransportEventPayload};
use crate::settings::TransportKind;

#[derive(Debug, Clone)]
pub enum SerialError {
    ConnectionFailed {
        message: String,
        raw_error: Option<String>,
    },
}

impl fmt::Display for SerialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConnectionFailed {
                message,
                raw_error: Some(raw),
            } => write!(f, "{message}: {raw}"),
            Self::ConnectionFailed {
                message,
                raw_error: None,
            } => f.write_str(message),
        }
    }
}

impl std::error::Error for SerialError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComKind {
    UsbSerial,
    BluetoothSpp,
}

impl ComKind {
    fn link_kind(self) -> LinkKind {
        match self {
            Self::UsbSerial => LinkKind::UsbSerial,
            Self::BluetoothSpp => LinkKind::Bluetooth,
        }
    }

    fn transport_kind(self) -> TransportKind {
        match self {
            Self::UsbSerial => TransportKind::Serial,
            Self::BluetoothSpp => TransportKind::Bluetooth,
        }
    }

    fn lost_message(self) -> &'static str {
        match self {
            Self::UsbSerial => "USB serial connection was lost. Reconnect to resume.",
            Self::BluetoothSpp => "Bluetooth SPP connection was lost. Reconnect to resume.",
        }
    }
}

struct ComLink {
    writer: Box<dyn SerialPort>,
    auth: AuthLink,
}

impl ComLink {
    fn write_bytes(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.writer.write_all(bytes)?;
        self.writer.flush()
    }
}

/// Active USB Serial or Bluetooth SPP connection. Dropping joins the reader cleanly.
pub struct SerialTransport {
    kind: ComKind,
    port_name: String,
    baud_rate: u32,
    running: Arc<AtomicBool>,
    link: Arc<Mutex<Option<ComLink>>>,
    reader: Option<JoinHandle<()>>,
}

impl SerialTransport {
    /// Opens a USB Serial or paired Bluetooth SPP COM port and starts the reader loop.
    pub fn open(
        port_name: &str,
        baud_rate: u32,
        kind: ComKind,
        session_gen: u64,
        keys: Arc<Mutex<DeviceKeys>>,
        events: mpsc::Sender<TransportEvent>,
    ) -> Result<(Self, DeviceAuthState), SerialError> {
        if port_name.trim().is_empty() || baud_rate == 0 {
            return Err(SerialError::ConnectionFailed {
                message: "Serial port name or baud rate is not set".into(),
                raw_error: None,
            });
        }

        let nonce = if kind == ComKind::BluetoothSpp {
            Some(random_nonce().map_err(|raw| SerialError::ConnectionFailed {
                message: "Could not generate authentication nonce".into(),
                raw_error: Some(raw),
            })?)
        } else {
            None
        };

        let (writer_port, mut reader_port) = open_configured_port(port_name, baud_rate, kind)?;

        let link = Arc::new(Mutex::new(Some(ComLink {
            writer: writer_port,
            auth: AuthLink::new(kind.link_kind()),
        })));
        let running = Arc::new(AtomicBool::new(true));

        let reader_running = Arc::clone(&running);
        let reader_link = Arc::clone(&link);
        let reader_keys = Arc::clone(&keys);
        let reader_events = events.clone();

        let reader_thread = std::thread::Builder::new()
            .name(format!("pinora-com-{port_name}"))
            .spawn(move || {
                let mut buf = [0u8; 1024];
                let mut framer = LineFramer::new(MAX_LINE_BYTES);

                while reader_running.load(Ordering::Acquire) {
                    let count = match reader_port.read(&mut buf) {
                        Ok(0) => {
                            std::thread::sleep(Duration::from_millis(5));
                            continue;
                        }
                        Ok(n) => n,
                        Err(err)
                            if matches!(
                                err.kind(),
                                std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted
                            ) =>
                        {
                            continue;
                        }
                        Err(err) => {
                            log::warn!("COM read failed on session {session_gen}: {err}");
                            if let Ok(mut slot) = reader_link.lock() {
                                *slot = None;
                            }
                            if reader_running.load(Ordering::Acquire) {
                                let _ = reader_events.send(TransportEvent {
                                    session_gen,
                                    payload: TransportEventPayload::Auth(DeviceAuthState::Idle),
                                });
                                let _ = reader_events.send(TransportEvent {
                                    session_gen,
                                    payload: TransportEventPayload::ConnectionLost {
                                        transport: kind.transport_kind(),
                                        reason: kind.lost_message().to_string(),
                                    },
                                });
                            }
                            break;
                        }
                    };

                    for frame in framer.push(&buf[..count]) {
                        match frame {
                            Frame::Line(line) => handle_com_line(
                                &line,
                                session_gen,
                                &reader_link,
                                &reader_keys,
                                &reader_events,
                            ),
                            Frame::Overflow => {
                                log::warn!("COM line exceeded {MAX_LINE_BYTES} bytes; discarded");
                            }
                        }
                    }
                }
            })
            .map_err(|err| SerialError::ConnectionFailed {
                message: "Could not spawn serial reader thread".into(),
                raw_error: Some(err.to_string()),
            })?;

        let mut transport = Self {
            kind,
            port_name: port_name.to_string(),
            baud_rate,
            running,
            link,
            reader: Some(reader_thread),
        };

        let initial_auth = if let Some(nonce) = nonce {
            let begin_result = {
                let mut slot =
                    transport
                        .link
                        .lock()
                        .map_err(|_| SerialError::ConnectionFailed {
                            message: "Connection lock poisoned".into(),
                            raw_error: None,
                        })?;
                let com = slot.as_mut().ok_or_else(|| SerialError::ConnectionFailed {
                    message: "Connection closed before authentication began".into(),
                    raw_error: None,
                })?;
                match com.auth.begin(nonce) {
                    Some(frame) => com.write_bytes(&frame).map(|()| com.auth.status()),
                    None => Ok(com.auth.status()),
                }
            };
            match begin_result {
                Ok(status) => status,
                Err(error) => {
                    transport.shutdown();
                    return Err(SerialError::ConnectionFailed {
                        message: "Failed to start Bluetooth authentication".into(),
                        raw_error: Some(error.to_string()),
                    });
                }
            }
        } else {
            DeviceAuthState::Idle
        };

        Ok((transport, initial_auth))
    }

    pub fn kind(&self) -> ComKind {
        self.kind
    }

    pub fn port_name(&self) -> &str {
        &self.port_name
    }

    pub fn baud_rate(&self) -> u32 {
        self.baud_rate
    }

    pub fn send_command(&self, command: &IncomingCommand) -> Result<(), String> {
        let mut slot = self.link.lock().map_err(|err| err.to_string())?;
        let com = slot
            .as_mut()
            .ok_or_else(|| "Serial connection is no longer open".to_string())?;
        let wire = com.auth.prepare_outgoing(command)?;
        com.write_bytes(&wire)
            .map_err(|err| format!("Failed to send command: {err}"))
    }

    pub fn provision_device_key(&self) -> Result<(), String> {
        let mut slot = self.link.lock().map_err(|err| err.to_string())?;
        let com = slot
            .as_mut()
            .ok_or_else(|| "Connect over USB serial to pair this device".to_string())?;
        let wire = com.auth.provision_line()?;
        com.write_bytes(&wire).map_err(|err| err.to_string())
    }

    pub fn clear_device_key(&self) -> Result<(), String> {
        let mut slot = self.link.lock().map_err(|err| err.to_string())?;
        let com = slot
            .as_mut()
            .ok_or_else(|| "Connect over USB serial to clear the device key".to_string())?;
        let wire = com.auth.clear_line()?;
        com.write_bytes(&wire).map_err(|err| err.to_string())
    }

    pub fn shutdown(&mut self) {
        self.running.store(false, Ordering::Release);
        if let Ok(mut slot) = self.link.lock() {
            *slot = None;
        }
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for SerialTransport {
    fn drop(&mut self) {
        self.shutdown();
    }
}

type SerialPortPair = (Box<dyn SerialPort>, Box<dyn SerialPort>);

fn open_configured_port(
    name: &str,
    baud_rate: u32,
    kind: ComKind,
) -> Result<SerialPortPair, SerialError> {
    let mut port = serialport::new(name, baud_rate)
        .timeout(Duration::from_millis(10))
        .open()
        .map_err(|err| SerialError::ConnectionFailed {
            message: format!("Failed to open {name}"),
            raw_error: Some(err.to_string()),
        })?;

    if kind == ComKind::UsbSerial {
        port.write_data_terminal_ready(false)
            .map_err(|err| SerialError::ConnectionFailed {
                message: "Failed to set DTR".into(),
                raw_error: Some(err.to_string()),
            })?;
        port.write_request_to_send(true)
            .map_err(|err| SerialError::ConnectionFailed {
                message: "Failed to assert RTS".into(),
                raw_error: Some(err.to_string()),
            })?;
        std::thread::sleep(Duration::from_millis(100));
        port.write_request_to_send(false)
            .map_err(|err| SerialError::ConnectionFailed {
                message: "Failed to release RTS".into(),
                raw_error: Some(err.to_string()),
            })?;
    }

    let reader_port = port
        .try_clone()
        .map_err(|err| SerialError::ConnectionFailed {
            message: "Failed to clone serial port handle".into(),
            raw_error: Some(err.to_string()),
        })?;
    Ok((port, reader_port))
}

fn handle_com_line(
    line: &[u8],
    session_gen: u64,
    link: &Mutex<Option<ComLink>>,
    keys: &Mutex<DeviceKeys>,
    events: &mpsc::Sender<TransportEvent>,
) {
    match classify_line(line) {
        IncomingLine::Protocol(message) => {
            let _ = events.send(TransportEvent {
                session_gen,
                payload: TransportEventPayload::Protocol(message),
            });
        }
        IncomingLine::Console(text) => {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                let _ = events.send(TransportEvent {
                    session_gen,
                    payload: TransportEventPayload::Console(trimmed.to_string()),
                });
            }
        }
        IncomingLine::Auth(auth_msg) => {
            let state_events: Vec<DeviceAuthState> = {
                let Ok(mut slot) = link.lock() else {
                    return;
                };
                let Some(com) = slot.as_mut() else {
                    return;
                };
                let outcomes = match keys.lock() {
                    Ok(mut key_guard) => com.auth.on_auth_message(auth_msg, &mut key_guard),
                    Err(_) => return,
                };
                let mut states = Vec::new();
                for outcome in outcomes {
                    match outcome {
                        AuthOutcome::Reply(reply) => {
                            if let Err(error) = com.write_bytes(&reply) {
                                log::warn!("Could not write auth reply: {error}");
                            }
                        }
                        AuthOutcome::State(state) => states.push(state),
                    }
                }
                states
            };
            for state in state_events {
                let _ = events.send(TransportEvent {
                    session_gen,
                    payload: TransportEventPayload::Auth(state),
                });
            }
        }
    }
}
