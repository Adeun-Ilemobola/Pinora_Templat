# Operation CANOPY — Target Native GPUI Architecture (`UI_GPUI/`)

- **Operation ID**: `CANOPY-2026-12-03`
- **Delivered Language & Stack**: Native Rust (edition 2024), `gpui-kit 0.11.0` (see DEC-C09), `pinora-protocol` (path `../protocol`, feature `auth`), `serialport 4.10`, `serde` / `serde_json`, `chrono`, `getrandom`, `dirs`, `log` / `env_logger`.

## 1. Design Goals & Alternatives Evaluated

### Architectural Alternatives Considered
1. **Multi-crate Cargo workspace at repo root** — *Rejected (`DEC-C01`)*. The repo intentionally has no root Cargo workspace (`README.md`, `Firmware_Templates/` uses `esp-1.93` + `build-std`, `UI/src-tauri/` has its own `Cargo.lock`). Adding a root workspace risks breaking ESP32 or legacy Tauri tooling. Standalone `UI_GPUI/Cargo.toml` + `UI_GPUI/Cargo.lock` with `pinora-protocol = { path = "../protocol", features = ["auth"] }` has zero blast radius.
2. **Per-module GPUI `Entity<T>` micro-stores** — *Rejected (`DEC-C02`)*. Wrapping every module struct and field in its own GPUI `Entity` mirrors browser Zustand fragmentation and complicates ownership/subscriptions. Instead, one authoritative `Entity<AppState>` owns domain state (`session`, `system_info`, `registry`, `logs`, `console`, `auth`, `settings`), while individual GPUI Kit widgets (`InputState`, `SelectState`, `SliderState`) keep their own local retained `Entity` handles owned by their parent view.
3. **Separate raw `gpui` + `gpui-component` dependencies** — *Rejected (`DEC-C03`)*. The original plan evaluated `gpui-kit 0.12.0` and its matching stack. Phase 1 selected `gpui-kit 0.11.0` with `gpui-pre =0.3.14`, `gpui-base 0.11.0`, `gpui-component 0.11.0` and `gpui-kit-assets 0.11.0` under one dependency (`DEC-C09`).

## 2. Target Directory Layout (`UI_GPUI/`)

```text
UI_GPUI/
├── Cargo.toml
├── Cargo.lock
├── README.md                    # Build/run/test & human developer maintenance guide
├── assets/
│   └── icon.png                 # Copied from UI/src-tauri/icons/icon.png (original preserved)
├── src/
│   ├── main.rs                  # Binary entry point: logger, gpui_kit::application, window
│   ├── lib.rs                   # Library root (exposes modules for integration & headless GPUI tests)
│   ├── app/
│   │   ├── mod.rs               # Route enum, global key actions (Ctrl+1..4, Ctrl+B, Ctrl+,)
│   │   └── shell.rs             # AppShell: collapsible Sidebar, header bar, active page, status bar
│   ├── theme/
│   │   ├── mod.rs               # AppearanceMode, ColorPalette, apply_theme(), OS appearance sync
│   │   └── palettes.rs          # 5 curated Light/Dark palettes (Pinora Sage default + 4 palettes)
│   ├── settings/
│   │   └── mod.rs               # Native JSON persistence (%APPDATA%/PinoraStudio/settings.json)
│   ├── state/
│   │   ├── mod.rs               # AppState GPUI Entity: reactive session/telemetry/settings state + FIFO queue
│   │   ├── commands.rs          # Strongly typed AppCommand enum (Connect, Disconnect, SendDeviceCommand, Security, ...)
│   │   ├── auth.rs              # AuthSummary, CommandEligibility, describe_auth(), can_send_commands()
│   │   └── logs.rs              # Bounded 5,000-entry LogHistory, cached describe/search, JSON export
│   ├── modules/
│   │   ├── mod.rs               # Shared Module trait, ModuleMeta, default lifecycle & command helpers
│   │   ├── handler.rs           # Dedicated ModuleHandler (insertion-ordered Vec<Box<dyn Module>>, O(1) UUID & ModuleLookupId)
│   │   ├── led.rs               # Self-contained LED state, Module impl & retained GPUI LedCard
│   │   ├── servo.rs             # Self-contained Servo state, Module impl & retained GPUI ServoCard
│   │   ├── button.rs            # Self-contained Button state, Module impl & stateless card
│   │   ├── imu.rs               # Self-contained IMU state, Module impl & retained GPUI ImuCard
│   │   ├── rangefinder.rs       # Self-contained VL53L1X state, Module impl & retained GPUI RangefinderCard
│   │   ├── remote_receiver.rs   # Self-contained IR Remote state, Module impl & stateless card
│   │   ├── rfid.rs              # Self-contained RFID state, Module impl & retained GPUI RfidCard
│   │   ├── stepper.rs           # Self-contained Stepper state, Module impl & retained GPUI StepperCard
│   │   └── lidar.rs             # Self-contained composite LiDAR state & Module impl (dedicated route)
│   ├── services/
│   │   ├── mod.rs               # TransportEvent enum & Service re-exports
│   │   ├── service.rs           # Central enum-driven Service (CommunicationTransport, ConnectionRequest, SecurityCommand, ServiceError)
│   │   ├── bluetooth_transport.rs # Dedicated self-contained Bluetooth Classic SPP transport
│   │   ├── line_classifier.rs   # Single-pass Wire bytes → ProtocolMessage | AuthMessage | Console
│   │   ├── device_keys.rs       # Paired-device HMAC key store + read-only legacy import
│   │   ├── auth_link.rs         # Protocol v2 mutual HMAC-SHA256 handshake & signing (pure logic)
│   │   ├── bluetooth_ports.rs   # Windows outgoing SPP COM PnP discovery + 10 s TTL cache
│   │   ├── serial_transport.rs  # USB Serial (DTR/RTS) & shared COM framing/reader lifecycle
│   │   ├── wifi_transport.rs    # Authenticated TCP listener (5 s deadline, peer replace, HMAC)
│   │   ├── mock_transport.rs    # Deterministic simulated ESP32 transport (clearly badged Simulated)
│   │   └── session.rs           # Backward-compatible re-export of Service
│   ├── lidar/
│   │   ├── mod.rs
│   │   ├── geometry.rs          # Pure 181x181 grid/pivot math, ROI/step validation, chunking, colors
│   │   └── viewport.rs          # Custom GPUI canvas heatmap with hover, ROI drag/click, zoom/pan, keys
│   ├── components/
│   │   ├── mod.rs
│   │   ├── transport_card.rs    # Serial / Bluetooth / Wi-Fi / Simulated connection card
│   │   ├── stats_card.rs        # ESP32 system snapshot, version mismatch & duplicate lookup warnings
│   │   ├── security_card.rs     # Device security status, USB Pair/Clear, paired-device management
│   │   ├── module_card.rs       # Standardized card anatomy + ParentControlledState banner
│   │   ├── pivot_slider.rs      # Custom GPUI neutral-center (-90°..+90°) bidirectional slider
│   │   └── stepper_dial.rs      # Custom GPUI circular multi-turn rotary dial canvas
│   └── pages/
│       ├── mod.rs
│       ├── dashboard.rs         # Overview: Transport + Stats + Security + ModuleHandler grid (zero module-type coupling)
│       ├── lidar.rs             # Dedicated LiDAR workspace (Viewport + ROI + Home (0°,0°) + Scan + Child Servos)
│       ├── logs.rs              # Virtualized 5,000-entry Protocol Logs + Device Console tab
│       └── settings.rs          # Appearance, 5-Palette selector, Paired Devices, Transport defaults
└── tests/
    ├── protocol_compat.rs       # 120 golden wire vectors + auth + framing compatibility suite
    ├── session_lifecycle.rs     # Serial/BT/Wi-Fi loopback + MockTransport end-to-end tests
    ├── dashboard_and_logs_ui.rs # Headless GPUI end-to-end Dashboard, Modules, Logs & Settings tests
    ├── lidar_viz_and_bench.rs   # Headless GPUI LiDAR scan, homing & 32,761-cell synthetic benchmark
    ├── integration_hardening.rs # Disconnect recovery, shortcuts & responsive viewport sweep
    └── ui_smoke.rs              # Headless #[gpui_kit::test] UI & theme/navigation tests
```

## 3. Authoritative State Ownership & Data Flow

| Subsystem | State Owner | Who Mutates | Who Observes | Threading Boundary |
|---|---|---|---|---|
| **Shared Device IDs & Wire Contracts** (`protocol/src/ids.rs`, `command.rs`, `module_event.rs`) | `pinora-protocol` crate | Authoritative compile-time source of truth | `Firmware_Templates`, `UI_GPUI`, `tests/firmware-host` | Pure shared Rust types |
| **Communication Service** (`Service`, `CommunicationTransport::{UsbSerial, Bluetooth, Wifi, Simulated}`, `DeviceKeys`) | `Arc<Service>` (accessible from `AppShell` and `AppState`) | Dedicated OS I/O threads & `background_executor` | Emits `TransportEvent` drained by `AppState` | Never runs blocking I/O on GPUI UI thread |
| **Desktop Modules** (`ModuleHandler`, `Vec<Box<dyn Module>>`) | `Entity<ModuleHandler>` (accessible from `AppShell` and `AppState`) | `AppState` (protocol registration/event routing) & `DashboardPage` (lazy view init) | `AppShell`, `DashboardPage`, `LidarPage`, concrete module cards | Mutated strictly on GPUI foreground thread |
| **Application & Session State** (`connection`, `auth`, `system_info`, `logs`, `console`, `settings`) | `Entity<AppState>` | `AppState::dispatch(AppCommand)` & foreground drain loop | `AppShell`, `DashboardPage`, `LidarPage`, `LogsPage`, `SettingsPage`, module cards | Mutated strictly on GPUI foreground thread |
| **Theme & Appearance** | GPUI Kit global `Theme` + `AppState.settings` | `theme::apply_theme()` via `Theme::update(cx, ...)` | Every GPUI view via `cx.theme()` | Foreground thread; OS appearance observer on `Window` |
| **Widget Draft State** (`InputState`, `SelectState`, `SliderState`, ROI draft, hover cell) | Owning View / Module Card (`TransportCard`, `LidarPage`, `LogsPage`, `<Family>Card`) | Local view event handlers | Local view only | Created once in `new()`, never recreated in `render()` |

## 4. Concurrency & Shutdown Invariants

1. **Non-blocking UI**: Port scans, Windows PowerShell Bluetooth PnP queries, `serialport::open`, `TcpListener::bind`, and thread joins (`stop_port` / `stop_wifi_listener`) run off the GPUI UI thread.
2. **Generation-tagged sessions**: Every connect/disconnect increments a monotonic `session_gen: u64`. Late async events or errors from a superseded session are ignored, preventing stale disconnect banners or ghost device state.
3. **Coalesced UI wakeups**: Inbound high-rate telemetry (e.g., LiDAR chunks or IMU bursts) is drained in batches (up to 64 events per tick / 16–50 ms cadence) on the foreground thread before calling `cx.notify()`, preventing redundant full-window repaints per wire line.
4. **Clean shutdown**: `Drop` implementations on `SessionManager`, `ActiveSerialReader`, and `WifiTransport` signal `AtomicBool` flags, shut down sockets, and join worker threads cleanly when the window or app exits.
