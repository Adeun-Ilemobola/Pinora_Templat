//! Authenticated Wi-Fi TCP listener matching Pinora firmware contract `C-03`
//! and protocol v2 mutual HMAC-SHA256 device authentication.
//!
//! Preserves all MERIDIAN security & concurrency hardening (`ISS-0017`):
//! - Configurable bind address (default `0.0.0.0`) & port (`DESKTOP_PORT = 7878`).
//! - Overall 5 s token authentication deadline (`PINORA-AUTH 1 <DEV_TOKEN>`), max 4
//!   concurrent authenticating peers (`PendingGuard` decrements even on panic).
//! - Constant-time token comparison.
//! - Newest authenticated peer cleanly replaces any stale/half-open connection.
//! - Nonblocking accept loop so `stop()` joins immediately without hanging.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use pinora_protocol::IncomingCommand;
use pinora_protocol::framing::{Frame, LineFramer, MAX_AUTH_LINE_BYTES, MAX_LINE_BYTES};
use pinora_protocol::wifi_config::{DESKTOP_PORT, DEV_TOKEN};

use crate::services::auth_link::{AuthLink, AuthOutcome, DeviceAuthState, LinkKind, random_nonce};
use crate::services::device_keys::DeviceKeys;
use crate::services::line_classifier::{IncomingLine, classify_line};
use crate::services::{TransportEvent, TransportEventPayload};

pub const DEFAULT_WIFI_BIND: &str = "0.0.0.0";
pub const MAX_PENDING_AUTH: usize = 4;

#[cfg(not(test))]
pub const AUTH_DEADLINE: Duration = Duration::from_secs(5);
#[cfg(test)]
pub const AUTH_DEADLINE: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiListenerStatus {
    pub listening: bool,
    pub connected: bool,
    pub port: u16,
    pub bind_address: String,
}

impl WifiListenerStatus {
    pub fn stopped() -> Self {
        Self {
            listening: false,
            connected: false,
            port: DESKTOP_PORT,
            bind_address: DEFAULT_WIFI_BIND.to_string(),
        }
    }
}

struct WifiPeerSession {
    peer_id: u64,
    writer: TcpStream,
    auth: AuthLink,
}

type CurrentPeer = Arc<Mutex<Option<WifiPeerSession>>>;

pub struct WifiTransport {
    running: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    port: u16,
    bind_address: String,
    current: CurrentPeer,
    accept_thread: Option<JoinHandle<()>>,
}

impl WifiTransport {
    pub fn start(
        port: u16,
        bind: Option<&str>,
        session_gen: u64,
        keys: Arc<Mutex<DeviceKeys>>,
        events: mpsc::Sender<TransportEvent>,
    ) -> Result<Self, String> {
        if port == 0 {
            return Err("Listener port must be between 1 and 65535".into());
        }
        let bind_addr = bind
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_WIFI_BIND);
        let listener = TcpListener::bind((bind_addr, port)).map_err(|error| {
            format!("Could not bind Wi-Fi listener on {bind_addr}:{port}: {error}")
        })?;
        let transport = Self::start_on(listener, bind_addr.to_string(), session_gen, keys, events)?;
        log::info!("Wi-Fi listener started on {bind_addr}:{port}");
        Ok(transport)
    }

    /// Starts the transport on an already-bound `TcpListener` (ideal for loopback tests).
    pub fn start_on(
        listener: TcpListener,
        bind_address: String,
        session_gen: u64,
        keys: Arc<Mutex<DeviceKeys>>,
        events: mpsc::Sender<TransportEvent>,
    ) -> Result<Self, String> {
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;

        let running = Arc::new(AtomicBool::new(true));
        let connected = Arc::new(AtomicBool::new(false));
        let current: CurrentPeer = Arc::new(Mutex::new(None));

        let shared = Shared {
            session_gen,
            events,
            running: Arc::clone(&running),
            connected: Arc::clone(&connected),
            current: Arc::clone(&current),
            keys,
            pending: Arc::new(AtomicUsize::new(0)),
            auth_deadline: AUTH_DEADLINE,
        };

        let thread = thread::Builder::new()
            .name("pinora-wifi-listener".into())
            .spawn(move || accept_loop(listener, shared))
            .map_err(|error| error.to_string())?;

        Ok(Self {
            running,
            connected,
            port,
            bind_address,
            current,
            accept_thread: Some(thread),
        })
    }

    pub fn status(&self) -> WifiListenerStatus {
        WifiListenerStatus {
            listening: self.running.load(Ordering::Acquire),
            connected: self.connected.load(Ordering::Acquire),
            port: self.port,
            bind_address: self.bind_address.clone(),
        }
    }

    pub fn send_command(&self, command: &IncomingCommand) -> Result<(), String> {
        let mut slot = self.current.lock().map_err(|error| error.to_string())?;
        let session = slot
            .as_mut()
            .ok_or_else(|| "No authenticated Wi-Fi device connected".to_string())?;
        let wire = session.auth.prepare_outgoing(command)?;
        if let Err(error) = session.writer.write_all(&wire) {
            let _ = session.writer.shutdown(Shutdown::Both);
            return Err(format!("Failed to write Wi-Fi command: {error}"));
        }
        Ok(())
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.connected.store(false, Ordering::Release);
        if let Ok(mut slot) = self.current.lock()
            && let Some(session) = slot.take()
        {
            let _ = session.writer.shutdown(Shutdown::Both);
        }
        if let Some(handle) = self.accept_thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WifiTransport {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone)]
struct Shared {
    session_gen: u64,
    events: mpsc::Sender<TransportEvent>,
    running: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    current: CurrentPeer,
    keys: Arc<Mutex<DeviceKeys>>,
    pending: Arc<AtomicUsize>,
    auth_deadline: Duration,
}

struct PendingGuard(Arc<AtomicUsize>);

impl Drop for PendingGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn accept_loop(listener: TcpListener, shared: Shared) {
    let mut next_peer_id = 0u64;
    while shared.running.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, peer)) => {
                if shared.pending.load(Ordering::SeqCst) >= MAX_PENDING_AUTH {
                    log::warn!("Too many Wi-Fi peers authenticating; refusing {peer}");
                    continue;
                }
                shared.pending.fetch_add(1, Ordering::SeqCst);
                next_peer_id += 1;
                let peer_id = next_peer_id;
                let worker = shared.clone();
                if let Err(error) = thread::Builder::new()
                    .name("pinora-wifi-peer".into())
                    .spawn(move || serve_peer(stream, peer, peer_id, worker))
                {
                    log::warn!("Could not spawn Wi-Fi peer worker: {error}");
                    shared.pending.fetch_sub(1, Ordering::SeqCst);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                log::warn!("Wi-Fi accept failed: {error}");
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
}

fn serve_peer(mut stream: TcpStream, peer: std::net::SocketAddr, peer_id: u64, shared: Shared) {
    let token_ok = {
        let _guard = PendingGuard(Arc::clone(&shared.pending));
        stream
            .set_nonblocking(false)
            .and_then(|()| authenticate_token(&mut stream, Instant::now() + shared.auth_deadline))
    };
    if let Err(error) = token_ok {
        log::warn!("Wi-Fi token auth failed for {peer}: {error}");
        return;
    }

    let (Ok(writer), Ok(())) = (
        stream.try_clone(),
        stream.set_read_timeout(Some(Duration::from_millis(100))),
    ) else {
        log::warn!("Could not configure Wi-Fi stream for {peer}");
        return;
    };

    let nonce = match random_nonce() {
        Ok(n) => n,
        Err(error) => {
            log::error!("Could not generate nonce for {peer}: {error}");
            return;
        }
    };

    let installed: Result<DeviceAuthState, bool> = {
        let Ok(mut slot) = shared.current.lock() else {
            return;
        };
        if !shared.running.load(Ordering::Acquire) {
            return;
        }
        let replaced_old = if let Some(old) = slot.take() {
            log::info!("Newly authenticated Wi-Fi device replaces previous connection");
            let _ = old.writer.shutdown(Shutdown::Both);
            true
        } else {
            false
        };
        let mut session = WifiPeerSession {
            peer_id,
            writer,
            auth: AuthLink::new(LinkKind::Wifi),
        };
        if let Some(begin) = session.auth.begin(nonce) {
            if let Err(error) = session.writer.write_all(&begin) {
                log::warn!("Could not send AuthBegin to {peer}: {error}");
                Err(replaced_old)
            } else {
                let status = session.auth.status();
                *slot = Some(session);
                Ok(status)
            }
        } else {
            let status = session.auth.status();
            *slot = Some(session);
            Ok(status)
        }
    };

    let auth_status = match installed {
        Ok(status) => status,
        Err(replaced_old) => {
            if replaced_old {
                shared.connected.store(false, Ordering::Release);
                let _ = shared.events.send(TransportEvent {
                    session_gen: shared.session_gen,
                    payload: TransportEventPayload::WifiPeerDisconnected,
                });
                let _ = shared.events.send(TransportEvent {
                    session_gen: shared.session_gen,
                    payload: TransportEventPayload::Auth(DeviceAuthState::Idle),
                });
            }
            return;
        }
    };

    shared.connected.store(true, Ordering::Release);
    log::info!("ESP32 connected via Wi-Fi: {peer}");
    let _ = shared.events.send(TransportEvent {
        session_gen: shared.session_gen,
        payload: TransportEventPayload::WifiPeerConnected {
            peer: peer.to_string(),
        },
    });
    let _ = shared.events.send(TransportEvent {
        session_gen: shared.session_gen,
        payload: TransportEventPayload::Auth(auth_status),
    });

    read_peer_messages(&mut stream, peer_id, &shared);

    let still_current = match shared.current.lock() {
        Ok(mut slot) if slot.as_ref().map(|s| s.peer_id) == Some(peer_id) => {
            *slot = None;
            true
        }
        _ => false,
    };
    if still_current {
        shared.connected.store(false, Ordering::Release);
        log::info!("ESP32 Wi-Fi peer disconnected");
        let _ = shared.events.send(TransportEvent {
            session_gen: shared.session_gen,
            payload: TransportEventPayload::WifiPeerDisconnected,
        });
        let _ = shared.events.send(TransportEvent {
            session_gen: shared.session_gen,
            payload: TransportEventPayload::Auth(DeviceAuthState::Idle),
        });
    }
}

fn authenticate_token(stream: &mut TcpStream, deadline: Instant) -> io::Result<()> {
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut framer = LineFramer::new(MAX_AUTH_LINE_BYTES);
    let mut buffer = [0u8; 128];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "authentication deadline passed",
            ));
        }
        stream.set_read_timeout(Some(remaining))?;
        let count = match stream.read(&mut buffer) {
            Ok(n) => n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        if count == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "peer closed during authentication",
            ));
        }
        if let Some(frame) = framer.push(&buffer[..count]).into_iter().next() {
            return match frame {
                Frame::Line(line) if token_matches(&line) => stream.write_all(b"PINORA-AUTH OK\n"),
                Frame::Line(_) => {
                    let _ = stream.write_all(b"PINORA-AUTH REJECT\n");
                    Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "authentication failed",
                    ))
                }
                Frame::Overflow => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "auth line too long",
                )),
            };
        }
    }
}

fn token_matches(line: &[u8]) -> bool {
    let expected = format!("PINORA-AUTH 1 {DEV_TOKEN}");
    let expected = expected.as_bytes();
    line.len() == expected.len()
        && line
            .iter()
            .zip(expected)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

fn read_peer_messages(stream: &mut TcpStream, peer_id: u64, shared: &Shared) {
    let mut framer = LineFramer::new(MAX_LINE_BYTES);
    let mut buffer = [0u8; 1024];
    while shared.running.load(Ordering::Acquire) {
        match stream.read(&mut buffer) {
            Ok(0) => return,
            Ok(count) => {
                for frame in framer.push(&buffer[..count]) {
                    let line = match frame {
                        Frame::Line(l) => l,
                        Frame::Overflow => {
                            log::warn!("Wi-Fi message exceeded {MAX_LINE_BYTES} bytes");
                            return;
                        }
                    };
                    match classify_line(&line) {
                        IncomingLine::Protocol(msg) => {
                            let _ = shared.events.send(TransportEvent {
                                session_gen: shared.session_gen,
                                payload: TransportEventPayload::Protocol(msg),
                            });
                        }
                        IncomingLine::Auth(auth_msg) => handle_peer_auth(auth_msg, peer_id, shared),
                        IncomingLine::Console(_) => {
                            log::warn!("Ignored non-protocol message on Wi-Fi link");
                        }
                    }
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => {
                log::warn!("Wi-Fi read failed: {error}");
                return;
            }
        }
    }
}

fn handle_peer_auth(message: pinora_protocol::AuthMessage, peer_id: u64, shared: &Shared) {
    let state_events: Vec<DeviceAuthState> = {
        let Ok(mut slot) = shared.current.lock() else {
            return;
        };
        let Some(session) = slot.as_mut().filter(|s| s.peer_id == peer_id) else {
            return;
        };
        let outcomes = match shared.keys.lock() {
            Ok(mut keys) => session.auth.on_auth_message(message, &mut keys),
            Err(_) => return,
        };
        let mut states = Vec::new();
        for outcome in outcomes {
            match outcome {
                AuthOutcome::Reply(reply) => {
                    if let Err(error) = session.writer.write_all(&reply) {
                        log::warn!("Could not write Wi-Fi auth reply: {error}");
                    }
                }
                AuthOutcome::State(state) => states.push(state),
            }
        }
        states
    };
    for state in state_events {
        let _ = shared.events.send(TransportEvent {
            session_gen: shared.session_gen,
            payload: TransportEventPayload::Auth(state),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinora_protocol::auth::{Decision, DeviceSession, KEY_BYTES, Key, NONCE_BYTES};
    use pinora_protocol::framing::encode_line;
    use pinora_protocol::{
        EventPackage, LedCommandPayload, LedEvent, ModuleCommand, ModuleEvent, ProtocolMessage,
        parse_command_line,
    };
    use std::io::{BufRead, BufReader};

    fn recv_until(
        rx: &mpsc::Receiver<TransportEvent>,
        timeout: Duration,
        pred: impl Fn(&TransportEventPayload) -> bool,
    ) -> Option<TransportEventPayload> {
        let deadline = Instant::now() + timeout;
        while let Some(rem) = deadline.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(rem) {
                Ok(ev) if pred(&ev.payload) => return Some(ev.payload),
                Ok(_) => continue,
                Err(_) => return None,
            }
        }
        None
    }

    #[test]
    fn wifi_rejects_bad_token_and_times_out_trickling_peer() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let keys = Arc::new(Mutex::new(DeviceKeys::default()));
        let (tx, _rx) = mpsc::channel();
        let transport =
            WifiTransport::start_on(listener, "127.0.0.1".into(), 1, keys, tx).expect("start");

        // 1. Bad token receives PINORA-AUTH REJECT
        let mut bad = TcpStream::connect(addr).expect("connect bad");
        bad.set_read_timeout(Some(Duration::from_secs(2))).ok();
        bad.write_all(b"PINORA-AUTH 1 wrong-token\n")
            .expect("write");
        let mut reply = String::new();
        let mut reader = BufReader::new(bad);
        reader.read_line(&mut reply).expect("read reply");
        assert_eq!(reply, "PINORA-AUTH REJECT\n");

        // 2. Trickling peer without newline is closed after AUTH_DEADLINE (400 ms in cfg(test))
        let mut slow = TcpStream::connect(addr).expect("connect slow");
        slow.set_read_timeout(Some(Duration::from_secs(2))).ok();
        slow.write_all(b"PINORA-AUTH ").expect("partial");
        let mut buf = [0u8; 32];
        let start = Instant::now();
        let n = slow.read(&mut buf).unwrap_or(0);
        assert_eq!(n, 0, "trickling peer should be closed");
        assert!(start.elapsed() < Duration::from_secs(2));

        drop(transport);
    }

    #[test]
    fn wifi_authenticates_mutually_replaces_peer_and_signs_commands() {
        let device_id = "a1b2c3d4e5f6";
        let key = Key::from_bytes([0x42; KEY_BYTES]);
        let mut device_keys = DeviceKeys::default();
        device_keys.insert(device_id, &key).expect("insert key");

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let (tx, rx) = mpsc::channel();
        let transport = WifiTransport::start_on(
            listener,
            "127.0.0.1".into(),
            7,
            Arc::new(Mutex::new(device_keys)),
            tx,
        )
        .expect("start");

        // Connect simulated ESP32 TCP client
        let mut client = TcpStream::connect(addr).expect("connect");
        client.set_read_timeout(Some(Duration::from_secs(3))).ok();
        let auth_line = format!("PINORA-AUTH 1 {DEV_TOKEN}\n");
        client.write_all(auth_line.as_bytes()).expect("write token");

        let mut reader = BufReader::new(client.try_clone().expect("clone"));
        let mut ok_line = String::new();
        reader.read_line(&mut ok_line).expect("read ok");
        assert_eq!(ok_line, "PINORA-AUTH OK\n");

        assert!(
            recv_until(&rx, Duration::from_secs(2), |p| matches!(
                p,
                TransportEventPayload::WifiPeerConnected { .. }
            ))
            .is_some()
        );

        // Complete protocol v2 mutual HMAC handshake
        let mut dev_session = DeviceSession::new(device_id);
        let mut auth_begin = String::new();
        reader.read_line(&mut auth_begin).expect("read AuthBegin");
        let parsed_begin = parse_command_line(auth_begin.trim_end().as_bytes()).expect("parse");
        let Decision::Reply(challenge) =
            dev_session.handle(parsed_begin, Some(&key), || [0x11; NONCE_BYTES])
        else {
            panic!("expected challenge");
        };
        client
            .write_all(&encode_line(&ProtocolMessage::Auth(challenge)).expect("enc"))
            .expect("send challenge");

        let mut auth_resp = String::new();
        reader.read_line(&mut auth_resp).expect("read AuthResponse");
        let parsed_resp = parse_command_line(auth_resp.trim_end().as_bytes()).expect("parse");
        let Decision::Reply(result_msg) =
            dev_session.handle(parsed_resp, Some(&key), || unreachable!())
        else {
            panic!("expected result");
        };
        client
            .write_all(&encode_line(&ProtocolMessage::Auth(result_msg)).expect("enc"))
            .expect("send result");

        assert!(
            recv_until(&rx, Duration::from_secs(2), |p| matches!(
                p,
                TransportEventPayload::Auth(DeviceAuthState::Authenticated { device_id: id })
                    if id == device_id
            ))
            .is_some()
        );

        // Desktop sends a command -> arrives signed & verified by DeviceSession
        transport
            .send_command(&IncomingCommand {
                id: "led-1".into(),
                command: ModuleCommand::Led(LedCommandPayload::Toggle {}),
            })
            .expect("send signed cmd");
        let mut cmd_line = String::new();
        reader.read_line(&mut cmd_line).expect("read cmd");
        let parsed_cmd = parse_command_line(cmd_line.trim_end().as_bytes()).expect("parse cmd");
        assert!(matches!(
            parsed_cmd,
            pinora_protocol::CommandLine::Signed(_)
        ));
        assert!(matches!(
            dev_session.handle(parsed_cmd, Some(&key), || unreachable!()),
            Decision::Forward(_)
        ));

        // Device emits telemetry -> arrives on TransportEvent channel
        let led_evt = ProtocolMessage::ModuleEvent(EventPackage {
            id: "led-1".into(),
            event: ModuleEvent::Led(LedEvent::Brightness { level: 90 }),
        });
        client
            .write_all(&encode_line(&led_evt).expect("enc evt"))
            .expect("write evt");
        assert!(
            recv_until(&rx, Duration::from_secs(2), |p| matches!(
                p,
                TransportEventPayload::Protocol(ProtocolMessage::ModuleEvent(_))
            ))
            .is_some()
        );

        // Second peer replaces first peer cleanly
        let mut peer2 = TcpStream::connect(addr).expect("peer2");
        peer2.set_read_timeout(Some(Duration::from_secs(2))).ok();
        peer2.write_all(auth_line.as_bytes()).expect("peer2 auth");
        let mut p2_reader = BufReader::new(peer2);
        let mut p2_ok = String::new();
        p2_reader.read_line(&mut p2_ok).expect("p2 ok");
        assert_eq!(p2_ok, "PINORA-AUTH OK\n");
        assert!(
            recv_until(&rx, Duration::from_secs(2), |p| matches!(
                p,
                TransportEventPayload::WifiPeerConnected { .. }
            ))
            .is_some()
        );

        drop(transport);
    }
}
