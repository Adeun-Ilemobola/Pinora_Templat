//! Authoritative GPUI reactive application state (`AppState`).
//!
//! Owns persisted settings, the active [`SessionManager`], connection/auth
//! lifecycle, system telemetry, the [`ModuleRegistry`], and bounded protocol &
//! console histories. Every blocking transport/discovery call runs on GPUI's
//! background executor and feeds typed [`TransportEvent`]s back to the foreground
//! entity in bounded batches so the UI thread never blocks.

pub mod auth;
pub mod logs;
pub mod registry;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use gpui_kit::Context;
use pinora_protocol::{IncomingCommand, ProtocolMessage, SystemInfo};

use crate::services::auth_link::DeviceAuthState;
use crate::services::bluetooth_ports::{PortInfo, list_bluetooth_ports, list_serial_ports};
use crate::services::device_keys::DeviceKeys;
use crate::services::session::SessionManager;
use crate::services::wifi_transport::WifiListenerStatus;
use crate::services::{TransportEvent, TransportEventPayload};
use crate::settings::{AppSettings, SettingsStore, TransportKind};
use crate::state::auth::{AuthSummary, CommandEligibility, can_send_commands, describe_auth};
use crate::state::logs::{ConsoleHistory, LogHistory};
use crate::state::registry::ModuleRegistry;

const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(16);
const MAX_EVENTS_PER_TICK: usize = 128;

/// High-level device connection lifecycle shown across Shell, Dashboard, and LiDAR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionStatus {
    #[default]
    Disconnected,
    Connecting,
    Listening,
    Connected,
    Error,
}

impl ConnectionStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Disconnected => "Disconnected",
            Self::Connecting => "Connecting…",
            Self::Listening => "Listening",
            Self::Connected => "Connected",
            Self::Error => "Connection error",
        }
    }
}

/// Root reactive state entity shared by `AppShell` and all pages.
pub struct AppState {
    session: Arc<SessionManager>,
    events_rx: Arc<Mutex<mpsc::Receiver<TransportEvent>>>,
    settings: SettingsStore,
    settings_error: Option<String>,
    session_gen: u64,

    status: ConnectionStatus,
    active_transport: Option<TransportKind>,
    active_target: Option<String>,
    status_error: Option<String>,
    command_error: Option<String>,

    auth: DeviceAuthState,
    wifi_status: WifiListenerStatus,
    wifi_peer: Option<u64>,
    system_info: Option<SystemInfo>,
    registry: ModuleRegistry,
    logs: LogHistory,
    console: ConsoleHistory,

    serial_ports: Vec<PortInfo>,
    bluetooth_ports: Vec<PortInfo>,
    ports_loading: bool,
    ports_error: Option<String>,
    paired_devices: Vec<String>,

    /// Strictly FIFO outbound command queue so dependent sequences (such as
    /// LiDAR `Roi` -> `SetStep` -> `StartScan`) and HMAC sequence numbers never reorder.
    command_queue: VecDeque<IncomingCommand>,
    command_in_flight: bool,
}

impl AppState {
    /// Creates `AppState` with explicit settings and key stores (ideal for tests
    /// and deterministic startup).
    pub fn new(settings: SettingsStore, keys: DeviceKeys, cx: &mut Context<Self>) -> Self {
        let paired_devices = keys.device_ids();
        let (session, rx) = SessionManager::new(keys);
        let session = Arc::new(session);
        let events_rx = Arc::new(Mutex::new(rx));

        // Background foreground-executor drain loop delivering bounded batches at ~60 Hz.
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(EVENT_POLL_INTERVAL).await;
                let keep_going = weak
                    .update(cx, |this, cx| {
                        this.drain_events(cx);
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        Self {
            session,
            events_rx,
            settings,
            settings_error: None,
            session_gen: 0,
            status: ConnectionStatus::Disconnected,
            active_transport: None,
            active_target: None,
            status_error: None,
            command_error: None,
            auth: DeviceAuthState::Idle,
            wifi_status: WifiListenerStatus::stopped(),
            wifi_peer: None,
            system_info: None,
            registry: ModuleRegistry::default(),
            logs: LogHistory::default(),
            console: ConsoleHistory::default(),
            serial_ports: Vec::new(),
            bluetooth_ports: Vec::new(),
            ports_loading: false,
            ports_error: None,
            paired_devices,
            command_queue: VecDeque::new(),
            command_in_flight: false,
        }
    }

    /// Loads settings and device keys from the user's standard `%APPDATA%\PinoraStudio`
    /// directory (importing legacy Tauri keys on first run if present).
    pub fn load_default(cx: &mut Context<Self>) -> Self {
        let settings = SettingsStore::load_default();
        let keys = DeviceKeys::load_default();
        Self::new(settings, keys, cx)
    }

    // ---- Read-only state accessors ----

    pub fn settings(&self) -> &AppSettings {
        self.settings.data()
    }

    pub fn settings_path(&self) -> Option<&std::path::Path> {
        self.settings.path()
    }

    pub fn settings_error(&self) -> Option<&str> {
        self.settings_error.as_deref()
    }

    pub fn status(&self) -> ConnectionStatus {
        self.status
    }

    pub fn active_transport(&self) -> Option<TransportKind> {
        self.active_transport
    }

    pub fn active_target(&self) -> Option<&str> {
        self.active_target.as_deref()
    }

    pub fn is_simulated(&self) -> bool {
        self.active_transport == Some(TransportKind::Simulated)
    }

    pub fn status_error(&self) -> Option<&str> {
        self.status_error.as_deref()
    }

    pub fn command_error(&self) -> Option<&str> {
        self.command_error.as_deref()
    }

    pub fn auth(&self) -> &DeviceAuthState {
        &self.auth
    }

    pub fn auth_summary(&self) -> AuthSummary {
        describe_auth(
            &self.auth,
            self.active_transport,
            self.system_info.as_ref().map(|i| i.protocol_version),
        )
    }

    pub fn command_eligibility(&self) -> CommandEligibility {
        can_send_commands(
            self.status == ConnectionStatus::Connected,
            self.active_transport,
            &self.auth,
        )
    }

    pub fn wifi_status(&self) -> &WifiListenerStatus {
        &self.wifi_status
    }

    pub fn system_info(&self) -> Option<&SystemInfo> {
        self.system_info.as_ref()
    }

    pub fn registry(&self) -> &ModuleRegistry {
        &self.registry
    }

    pub fn logs(&self) -> &LogHistory {
        &self.logs
    }

    pub fn console(&self) -> &ConsoleHistory {
        &self.console
    }

    pub fn serial_ports(&self) -> &[PortInfo] {
        &self.serial_ports
    }

    pub fn bluetooth_ports(&self) -> &[PortInfo] {
        &self.bluetooth_ports
    }

    pub fn ports_loading(&self) -> bool {
        self.ports_loading
    }

    pub fn ports_error(&self) -> Option<&str> {
        self.ports_error.as_deref()
    }

    pub fn paired_devices(&self) -> &[String] {
        &self.paired_devices
    }

    pub fn session_gen(&self) -> u64 {
        self.session_gen
    }

    // ---- Settings mutations ----

    pub fn update_settings(&mut self, edit: impl FnOnce(&mut AppSettings), cx: &mut Context<Self>) {
        match self.settings.update(edit) {
            Ok(()) => self.settings_error = None,
            Err(error) => self.settings_error = Some(error),
        }
        cx.notify();
    }

    // ---- Port discovery (off the UI thread) ----

    pub fn refresh_ports(&mut self, force_bluetooth: bool, cx: &mut Context<Self>) {
        if self.ports_loading {
            return;
        }
        self.ports_loading = true;
        self.ports_error = None;
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let (serial, bluetooth) = cx
                .background_executor()
                .spawn(async move { (list_serial_ports(), list_bluetooth_ports(force_bluetooth)) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.finish_port_refresh(serial, bluetooth);
                cx.notify();
            });
        })
        .detach();
    }

    fn finish_port_refresh(
        &mut self,
        serial: Result<Vec<PortInfo>, String>,
        bluetooth: Result<Vec<PortInfo>, String>,
    ) {
        let mut errors = Vec::new();
        let mut report = |result: Result<Vec<PortInfo>, String>| {
            result.unwrap_or_else(|error| {
                errors.push(error);
                Vec::new()
            })
        };
        self.serial_ports = report(serial);
        self.bluetooth_ports = report(bluetooth);
        self.ports_error = (!errors.is_empty()).then(|| errors.join(" · "));
        self.ports_loading = false;
    }

    // ---- Transport connection lifecycle ----

    pub fn connect_serial(&mut self, port_name: String, baud_rate: u32, cx: &mut Context<Self>) {
        let trimmed = port_name.trim().to_string();
        if trimmed.is_empty() {
            self.status_error = Some("Select a serial port before connecting.".into());
            cx.notify();
            return;
        }
        let op_gen = self.begin_transition(
            ConnectionStatus::Connecting,
            Some(TransportKind::Serial),
            Some(format!("{trimmed} @ {baud_rate}")),
        );
        let session = Arc::clone(&self.session);
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.connect_serial(&trimmed, baud_rate, op_gen) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.session_gen != op_gen {
                    return;
                }
                match result {
                    Ok(auth) => {
                        this.status = ConnectionStatus::Connected;
                        this.auth = auth;
                        this.status_error = None;
                    }
                    Err(err) => {
                        this.status = ConnectionStatus::Error;
                        this.active_transport = None;
                        this.active_target = None;
                        this.status_error = Some(err);
                    }
                }
                this.drain_events(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn connect_bluetooth(&mut self, port_name: String, cx: &mut Context<Self>) {
        let trimmed = port_name.trim().to_string();
        if trimmed.is_empty() {
            self.status_error =
                Some("Select a paired outgoing Bluetooth COM port before connecting.".into());
            cx.notify();
            return;
        }
        let op_gen = self.begin_transition(
            ConnectionStatus::Connecting,
            Some(TransportKind::Bluetooth),
            Some(format!("{trimmed} (Bluetooth SPP)")),
        );
        let session = Arc::clone(&self.session);
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.connect_bluetooth(&trimmed, op_gen) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.session_gen != op_gen {
                    return;
                }
                match result {
                    Ok(auth) => {
                        this.status = ConnectionStatus::Connected;
                        this.auth = auth;
                        this.status_error = None;
                    }
                    Err(err) => {
                        this.status = ConnectionStatus::Error;
                        this.active_transport = None;
                        this.active_target = None;
                        this.status_error = Some(err);
                    }
                }
                this.drain_events(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn start_wifi_listener(&mut self, port: u16, bind: Option<String>, cx: &mut Context<Self>) {
        let clean_bind = bind.map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
        let label = format!("{}:{port}", clean_bind.as_deref().unwrap_or("0.0.0.0"));
        let op_gen = self.begin_transition(
            ConnectionStatus::Connecting,
            Some(TransportKind::Wifi),
            Some(label),
        );
        let session = Arc::clone(&self.session);
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(
                    async move { session.start_wifi_listener(port, clean_bind.as_deref(), op_gen) },
                )
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.session_gen != op_gen {
                    return;
                }
                match result {
                    Ok(wifi_status) => {
                        this.status = ConnectionStatus::Listening;
                        this.active_target =
                            Some(format!("{}:{}", wifi_status.bind_address, wifi_status.port));
                        this.wifi_status = wifi_status;
                        this.status_error = None;
                    }
                    Err(err) => {
                        this.status = ConnectionStatus::Error;
                        this.active_transport = None;
                        this.active_target = None;
                        this.wifi_status = WifiListenerStatus::stopped();
                        this.status_error = Some(err);
                    }
                }
                this.drain_events(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn connect_simulated(&mut self, cx: &mut Context<Self>) {
        let op_gen = self.begin_transition(
            ConnectionStatus::Connecting,
            Some(TransportKind::Simulated),
            Some("Simulated ESP32".into()),
        );
        let session = Arc::clone(&self.session);
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.connect_simulated(op_gen) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.session_gen != op_gen {
                    return;
                }
                match result {
                    Ok(auth) => {
                        this.status = ConnectionStatus::Connected;
                        this.auth = auth;
                        this.status_error = None;
                    }
                    Err(err) => {
                        this.status = ConnectionStatus::Error;
                        this.active_transport = None;
                        this.active_target = None;
                        this.status_error = Some(err);
                    }
                }
                this.drain_events(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn disconnect(&mut self, cx: &mut Context<Self>) {
        let generation = self.begin_transition(ConnectionStatus::Disconnected, None, None);
        self.close_session(generation, cx);

        // Discard any already-queued events from the ended session.
        self.drain_events(cx);
        cx.notify();
    }

    fn close_session(&self, generation: u64, cx: &Context<Self>) {
        let session = Arc::clone(&self.session);
        cx.background_executor()
            .spawn(async move { session.disconnect(generation) })
            .detach();
    }

    // ---- Commands & device security ----

    pub fn send_command(&mut self, command: IncomingCommand, cx: &mut Context<Self>) {
        let eligibility = self.command_eligibility();
        if !eligibility.allowed {
            self.command_error = eligibility.reason;
            cx.notify();
            return;
        }
        self.command_error = None;
        self.command_queue.push_back(command);
        self.pump_next_command(cx);
    }

    fn pump_next_command(&mut self, cx: &mut Context<Self>) {
        if self.command_in_flight {
            return;
        }
        let Some(command) = self.command_queue.pop_front() else {
            return;
        };
        self.command_in_flight = true;
        let op_gen = self.session_gen;
        let wifi_peer = self.wifi_peer;
        let session = Arc::clone(&self.session);

        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.send_command(op_gen, wifi_peer, &command) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.session_gen != op_gen || this.wifi_peer != wifi_peer {
                    return;
                }
                this.command_in_flight = false;
                if let Err(err) = result {
                    this.command_error = Some(err);
                }
                this.drain_events(cx);
                cx.notify();
                this.pump_next_command(cx);
            });
        })
        .detach();
    }

    pub fn pair_device(&mut self, cx: &mut Context<Self>) {
        let op_gen = self.session_gen;
        let session = Arc::clone(&self.session);
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.provision_device_key(op_gen) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.session_gen != op_gen {
                    return;
                }
                if let Err(err) = result {
                    this.command_error = Some(err);
                }
                this.drain_events(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clear_device_key(&mut self, cx: &mut Context<Self>) {
        let op_gen = self.session_gen;
        let session = Arc::clone(&self.session);
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.clear_device_key(op_gen) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.session_gen != op_gen {
                    return;
                }
                if let Err(err) = result {
                    this.command_error = Some(err);
                }
                this.drain_events(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn forget_device_key(&mut self, device_id: String, cx: &mut Context<Self>) {
        let session = Arc::clone(&self.session);
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    session.forget_device_key(&device_id)?;
                    Ok::<Vec<String>, String>(session.list_paired_devices())
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                match result {
                    Ok(devices) => {
                        this.paired_devices = devices;
                        this.command_error = None;
                    }
                    Err(err) => {
                        this.command_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clear_logs(&mut self, cx: &mut Context<Self>) {
        self.logs.clear();
        cx.notify();
    }

    pub fn clear_console(&mut self, cx: &mut Context<Self>) {
        self.console.clear();
        cx.notify();
    }

    /// Directly ingests a validated [`ProtocolMessage`] into log history, system
    /// telemetry, and the module registry (used by replay harnesses and integration tests).
    pub fn ingest_protocol_message(&mut self, msg: ProtocolMessage, cx: &mut Context<Self>) {
        self.logs.push(msg.clone());
        match msg {
            ProtocolMessage::Registration(reg) => self.registry.register(&reg),
            ProtocolMessage::ModuleEvent(pkg) => self.registry.apply_event(&pkg),
            ProtocolMessage::System(info) => self.system_info = Some(info),
            ProtocolMessage::Auth(_) => {}
        }
        cx.notify();
    }

    /// Drains up to `MAX_EVENTS_PER_TICK` queued transport events and updates
    /// state in one notification pass.
    pub fn drain_events(&mut self, cx: &mut Context<Self>) -> usize {
        // A fast peer may emit events before its listener is installed.
        if self.status == ConnectionStatus::Connecting {
            return 0;
        }
        let mut batch = Vec::new();
        if let Ok(rx) = self.events_rx.lock() {
            while batch.len() < MAX_EVENTS_PER_TICK {
                match rx.try_recv() {
                    Ok(ev) => batch.push(ev),
                    Err(_) => break,
                }
            }
        }
        if batch.is_empty() {
            return 0;
        }
        let mut applied = 0usize;
        for event in batch {
            if self.apply_transport_event(event, cx) {
                applied += 1;
            }
        }
        if applied > 0 {
            cx.notify();
        }
        applied
    }

    fn begin_transition(
        &mut self,
        status: ConnectionStatus,
        transport: Option<TransportKind>,
        target: Option<String>,
    ) -> u64 {
        self.session_gen += 1;
        self.session.select_generation(self.session_gen);
        self.status = status;
        self.active_transport = transport;
        self.active_target = target;
        self.status_error = None;
        self.command_error = None;
        self.auth = DeviceAuthState::Idle;
        self.wifi_status = WifiListenerStatus::stopped();
        self.wifi_peer = None;
        self.system_info = None;
        self.registry.clear();
        self.command_queue.clear();
        self.command_in_flight = false;
        self.session_gen
    }

    fn apply_transport_event(&mut self, event: TransportEvent, cx: &mut Context<Self>) -> bool {
        if event.session_gen != self.session_gen {
            return false;
        }

        match event.payload {
            TransportEventPayload::Protocol(msg) => {
                self.logs.push(msg.clone());
                match msg {
                    ProtocolMessage::Registration(reg) => self.registry.register(&reg),
                    ProtocolMessage::ModuleEvent(pkg) => self.registry.apply_event(&pkg),
                    ProtocolMessage::System(info) => self.system_info = Some(info),
                    ProtocolMessage::Auth(_) => {}
                }
            }
            TransportEventPayload::Console(line) => {
                self.console.push(line);
            }
            TransportEventPayload::Auth(auth_state) => {
                let refresh_keys = matches!(
                    auth_state,
                    DeviceAuthState::Paired { .. } | DeviceAuthState::KeyCleared { .. }
                );
                self.auth = auth_state;
                if refresh_keys {
                    self.paired_devices = self.session.list_paired_devices();
                }
            }
            TransportEventPayload::WifiPeerConnected { peer, peer_id } => {
                self.status = ConnectionStatus::Connected;
                self.wifi_status.connected = true;
                self.wifi_peer = Some(peer_id);
                self.active_target = Some(peer);
                self.status_error = None;
                self.command_error = None;
                self.auth = DeviceAuthState::Idle;
                self.system_info = None;
                self.registry.clear();
                self.command_queue.clear();
                self.command_in_flight = false;

                // Request fresh device topology on peer connect (protocol v1/v2).
                let session = Arc::clone(&self.session);
                let generation = self.session_gen;
                cx.background_executor()
                    .spawn(async move {
                        if let Err(err) = session.request_rediscovery(generation, Some(peer_id)) {
                            log::warn!("Rediscovery after Wi-Fi peer connect failed: {err}");
                        }
                    })
                    .detach();
            }
            TransportEventPayload::WifiPeerDisconnected { peer_id } => {
                if self.wifi_peer != Some(peer_id) {
                    return false;
                }
                self.status = ConnectionStatus::Listening;
                self.wifi_status.connected = false;
                self.wifi_peer = None;
                self.active_target = Some(format!(
                    "{}:{}",
                    self.wifi_status.bind_address, self.wifi_status.port
                ));
                self.auth = DeviceAuthState::Idle;
                self.command_error = None;
                self.system_info = None;
                self.registry.clear();
                self.command_queue.clear();
                self.command_in_flight = false;
            }
            TransportEventPayload::ConnectionLost { transport, reason } => {
                let generation = self.begin_transition(ConnectionStatus::Error, None, None);
                self.status_error = Some(format!("{} disconnected: {reason}", transport.label()));
                self.close_session(generation, cx);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{AppContext as _, TestAppContext};

    #[gpui_kit::test]
    fn a_scan_keeps_the_successful_inventory_and_reports_the_failed_one(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let state =
                cx.new(|cx| AppState::new(SettingsStore::in_memory(), DeviceKeys::default(), cx));
            state.update(cx, |state, _| {
                let usb = PortInfo {
                    name: "COM3".into(),
                    detail: "USB".into(),
                    is_bluetooth: false,
                };
                let bluetooth = PortInfo {
                    name: "COM7".into(),
                    detail: "SPP".into(),
                    is_bluetooth: true,
                };
                state.finish_port_refresh(Ok(vec![usb.clone()]), Ok(vec![bluetooth]));

                state.ports_loading = true;
                state.finish_port_refresh(
                    Ok(vec![usb.clone()]),
                    Err("Bluetooth inventory failed".into()),
                );
                assert_eq!(state.serial_ports(), &[usb]);
                assert!(state.bluetooth_ports().is_empty());
                assert!(!state.ports_loading());
                assert_eq!(state.ports_error(), Some("Bluetooth inventory failed"));
            });
        });
    }
}
