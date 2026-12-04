# Pinora Studio (`UI_GPUI/`)

Native Rust desktop application for Pinora ESP32 hardware workspaces, built directly on **GPUI Kit (`0.11.0`)** and linked in-process to the shared **`pinora-protocol`** crate (`../protocol`, protocol wire version `2`).

> **Legacy preservation**: The original React + Tauri frontend in `UI/` remains completely unmodified alongside `UI_GPUI/`. Both applications target the same `pinora-protocol` wire contract (`v2`) and firmware transports (`USB Serial`, `Bluetooth Classic SPP`, and `Wi-Fi TCP`).

---

## Prerequisites

- **OS**: Windows 10/11 (`x86_64-pc-windows-msvc`) with Direct3D 11.1+ GPU support (tested on `Intel(R) UHD Graphics`, Direct3D 11.1, DirectWrite).
- **Rust toolchain**: `rustc` / `cargo` supporting **Rust Edition 2024** (verified on `rustc 1.99.1`, `cargo 1.99.1`).
- **MSVC Build Tools**: Visual Studio C++ Build Tools (required by `gpui-kit` / `windows` crates).
- **No Node.js, Bun, Tauri CLI, or WebView2 required.**

---

## Build, Run, and Validate

From the repository root, use `just ui` to open the native app, `just build-ui release` for a release build, and `just check-ui` or `just test-ui` for verification. Run `just build-all COM3` when you intend to program the ESP32 on that USB port and then launch Pinora Studio. Use `just build-all-only` for compilation without hardware. See the [root guide](../README.md#build-and-run-on-windows) for port selection and legacy recipes.

All Cargo commands run from the repository root (`c:\Dev\Pinora\Pinora_Templat`) or from inside `UI_GPUI/`. To keep intermediate build artifacts out of the crate tree during diagnostics, pass an isolated `CARGO_TARGET_DIR`:

```powershell
# Run in development mode
cargo run --manifest-path UI_GPUI/Cargo.toml --locked

# Build optimized release executable
cargo build --manifest-path UI_GPUI/Cargo.toml --release --locked

# Run unit, protocol-compat, headless GPUI, transport, and LiDAR tests
cargo test --manifest-path UI_GPUI/Cargo.toml --locked

# Run the full suite in release mode + print the 32,761-cell LiDAR sweep benchmark
cargo test --manifest-path UI_GPUI/Cargo.toml --release --locked
cargo test --manifest-path UI_GPUI/Cargo.toml --release --locked --test lidar_viz_and_bench full_181x181 -- --nocapture

# Format check & strict Clippy (zero warnings across all targets)
cargo fmt --manifest-path UI_GPUI/Cargo.toml -- --check
cargo clippy --manifest-path UI_GPUI/Cargo.toml --all-targets --locked -- -D warnings

# Non-interactive Windows Direct3D 11.1 launch smoke check (auto-exits cleanly after 1.5 s)
$env:PINORA_SMOKE_EXIT_MS = "1500"
cargo run --manifest-path UI_GPUI/Cargo.toml --locked
```

---

## Architecture & Data Ownership

`UI_GPUI/` eliminates the legacy TypeScript/Zod/Tauri IPC bridge and organizes the native Rust desktop app around four clean, decoupled subsystems:

```text
pinora-protocol (../protocol — authoritative wire types + centralized protocol/src/ids.rs)
    │
    ▼
services::Service  (central enum-driven communication interface)
 ├── CommunicationTransport::UsbSerial(SerialTransport)
 ├── CommunicationTransport::Bluetooth(BluetoothTransport)
 ├── CommunicationTransport::Wifi(WifiTransport)
 └── CommunicationTransport::Simulated(Box<MockTransport>)
    │  typed ConnectionRequest / IncomingCommand / TransportEvent
    ▼
state::AppState + state::commands::AppCommand (reactive app state + FIFO command queue)
 ├── modules::ModuleHandler (Entity<ModuleHandler> — insertion-ordered Vec<Box<dyn Module>>)
 │    ├── modules::{led, servo, button, imu, rangefinder, remote_receiver, rfid, stepper, lidar}
 │    └── O(1) lookup by runtime UUID or centralized pinora_protocol::ids::ModuleLookupId
 ├── state::logs::{LogHistory, ConsoleHistory}  (5,000 bounded protocol entries + 2,000 console lines)
 └── state::auth::{describe_auth, can_send_commands}
    │
    ▼
app::AppShell (composition root exposing service(), modules(), state(), navigation & themes)
 ├── pages::dashboard::DashboardPage  (Transport, ESP32 Stats, Security, ModuleHandler cards)
 ├── pages::lidar::LidarPage          (Shared RangeGrid -> 2D Heatmap + 3D Point Map, ROI handoff, Clear Scan, Home (0°,0°))
 ├── pages::logs::LogsPage            (v_virtual_list Protocol Traffic + Device Console + JSON Export)
 └── pages::settings::SettingsPage    (System/Light/Dark + 5 Palettes, Defaults, Paired Devices)
```

### Key Module Directory Map

| Path | Responsibility |
|---|---|
| `../protocol/src/ids.rs` | Authoritative shared device/protocol lookup IDs (`SYSTEM_COMMAND_ID`, `SYSTEM_LOG_SOURCE_ID`, `lookup::*`, `LidarChildRole`, `ModuleLookupId`, `CommandId`, `EventId`) |
| `src/main.rs` | Native window bootstrap, `AllAssets` registration, `--simulate` mode, `PINORA_SMOKE_EXIT_MS` smoke harness |
| `src/app/` | `AppShell` (`Sidebar`, header breadcrumb & quick theme controls, `StatusBar`, shortcuts `Ctrl+1..4`, `Ctrl+,`, `Ctrl+B`, `Ctrl+Shift+T`, direct accessors for `Service` and `ModuleHandler`) |
| `src/theme/` | Centralized two-axis theme engine: `AppearanceMode::{System, Light, Dark}` × 5 `ColorPalette`s (`PinoraSage` default) applied via `Theme::update` |
| `src/settings/` | Atomic JSON settings persistence (`%APPDATA%\PinoraStudio\settings.json`) with corrupt-file fallback |
| `src/services/` | Central enum-driven `Service` (`service.rs`), self-contained `BluetoothTransport`, `SerialTransport`, `WifiTransport`, `MockTransport`, `auth_link`, `device_keys` (atomic save + read-only legacy import), `line_classifier`, `bluetooth_ports` |
| `src/modules/` | `Module` trait (`mod.rs`), `ModuleHandler` (`handler.rs`), and one self-contained file per hardware family (`led.rs`, `servo.rs`, `button.rs`, `imu.rs`, `rangefinder.rs`, `remote_receiver.rs`, `rfid.rs`, `stepper.rs`, `lidar.rs`) |
| `src/state/` | `Entity<AppState>`, strongly typed `AppCommand` (`commands.rs`), `LogHistory` / `ConsoleHistory` (`logs.rs`), `auth.rs` |
| `src/components/` | Shared reusable UI cards & controls: `TransportCard`, `Esp32StatsCard`, `DeviceSecurityCard`, `ModuleCard`, custom GPUI `PivotSlider`, `StepperDial` |
| `src/lidar/` | Shared 181×181 `RangeGrid` (`191 KiB`), 2D GPU `canvas` Heatmap (`viewport.rs`), 3D spherical-to-Cartesian `PointCloud` + perspective `OrbitCamera` + O(N) depth-bucketed projection (`point_cloud.rs`), native 3D GPU `canvas` `PointMapViewport` (`point_map_viewport.rs`), and `LidarVisualizationMode` |
| `src/pages/` | `DashboardPage`, `LidarPage`, `LogsPage`, `SettingsPage` |
| `tests/` | `protocol_compat.rs` (120 golden wire vectors), `session_lifecycle.rs`, `ui_smoke.rs`, `dashboard_and_logs_ui.rs`, `lidar_viz_and_bench.rs`, `integration_hardening.rs` |

---

## Shared Protocol Integration (`pinora-protocol`)

`UI_GPUI/Cargo.toml` links directly to `../protocol` with the `auth` feature enabled—no duplicated wire structs, schemas, or manual JSON parsers:

```toml
[dependencies]
pinora-protocol = { path = "../protocol", features = ["auth"] }
```

- Wire contract parity is automatically verified against all **120 canonical golden vectors** in `protocol/tests/golden/wire_format.txt` via `UI_GPUI/tests/protocol_compat.rs`.
- Outbound commands pass through `AppState`'s strictly FIFO `command_queue` (`pump_next_command`) so multi-step command sequences (such as LiDAR `Roi` → `SetStep` → `StartScan`) and HMAC sequence numbers are never reordered.
- Protocol v2 authentication (`AuthLink`) enforces USB-only key provisioning (`ProvisionKey` / `ClearKey`), rejects radio-link key mutations, and never logs raw shared secrets.

---

## Offline Verification: Simulated ESP32 Mode

For a disposable live session, run `cargo +stable run --manifest-path UI_GPUI/Cargo.toml --locked -- --simulate` from the repository root. It starts the simulated board with in-memory preferences and keys so you can test controls and themes without changing your saved profile.

To test every view and control without attached ESP32 hardware:

1. Open **Dashboard → Transport** and select **Simulated** (clearly badged `Simulated` in the header, sidebar footer, status bar, and LiDAR workspace).
2. Click **Connect**. `MockTransport` executes real `pinora_protocol::auth::DeviceSession` HMAC handshakes and `LineFramer` serialization for a 14-module board covering all 9 desktop module families (including chunked serpentine 181×181 LiDAR sweeps).
3. Exercise LED brightness/toggles, Servo pivot sliders & limits, Stepper multi-turn dial & origin homing, Rangefinder controls, RFID read/write mode, IMU/Button/Remote telemetry, LiDAR ROI selection & scans, and virtualized Logs & Console export.

---

## Developer Maintenance Guides

### 1. Adding a New Color Palette

Palettes are centralized in `UI_GPUI/src/theme/palettes.rs`. Every component consumes semantic tokens through `cx.theme()`, so adding a palette requires zero per-view color edits:

1. Add a variant to `ColorPalette`, include it in `ColorPalette::ALL`, and add its `id()`, `label()`, `description()`, and `swatch()` entries in `src/theme/palettes.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorPalette {
    #[default]
    PinoraSage,
    CanopyMoss,
    SlateBlueprint,
    AmberLab,
    CobaltTelemetry,
    // 1. Add your new palette variant here
}
```

2. Return light and dark `PaletteTokens` for your variant in `ColorPalette::tokens(&self, mode: ThemeMode)`.
3. Run `cargo test --manifest-path UI_GPUI/Cargo.toml --locked` — Settings palette cards, header quick controls, and JSON settings round-trip tests pick up `ColorPalette::ALL` automatically.

### 2. Adding a Page & Route

Routes are enumerated in `UI_GPUI/src/app/mod.rs` (`Route`) and composed by `AppShell` (`UI_GPUI/src/app/shell.rs`). Retaining heavy pages as persistent `Entity<Page>` fields inside `AppShell` preserves scroll positions, open drafts, and canvas caches when switching routes, while exposing `service()` and `modules()` cleanly:

```rust
pub struct AppShell {
    active_route: Route,
    state: Entity<AppState>,
    service: Arc<Service>,
    modules: Entity<ModuleHandler>,
    dashboard: Entity<DashboardPage>,
    lidar: Entity<LidarPage>,
    logs: Entity<LogsPage>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}
```

To add a new page:
1. Add a variant to `Route` (and optional shortcut action) in `src/app/mod.rs`.
2. Add the page renderer or `Entity<MyPage>` in `src/pages/<name>.rs` and wire it into `AppShell`'s sidebar menu and active-route match arm in `src/app/shell.rs`.

### 3. Creating a Stateful Module Card & Dispatching a Strongly Typed Command

Keep persistent widget handles (`SliderState`, `InputState`, `FocusHandle`) and `Subscription`s in the card constructor—never recreate them inside `render()`. `UI_GPUI/src/modules/led.rs` shows the canonical self-contained module pattern:

```rust
let sub_slider = cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| match event {
    SliderEvent::Change(val) => {
        this.dragging = true;
        this.draft = val.end().round().clamp(0.0, 100.0) as u32;
        cx.notify();
    }
    SliderEvent::Release(val) => {
        this.dragging = false;
        let level = val.end().round().clamp(0.0, 100.0) as u32;
        this.draft = level;
        this.send_command(LedCommandPayload::SetState { state: level }, cx);
    }
});
let sub_state = cx.observe(&state, |_, _, cx| cx.notify());
let sub_modules = cx.observe(&modules, |_, _, cx| cx.notify());
```

Dispatching an outbound hardware command sends an `AppCommand::SendDeviceCommand` into `Entity<AppState>`'s strictly FIFO queue, which forwards it through the central `Service`:

```rust
let cmd = IncomingCommand {
    id: self.module_id.clone(),
    command: ModuleCommand::Led(payload),
};
self.state
    .update(cx, |s, cx| s.dispatch(AppCommand::SendDeviceCommand(cmd), cx));
```

### 4. Adding a New Hardware Module Family

When `pinora-protocol` gains a new `ModuleType`, `ModuleEvent`, and `IncomingCommand`:

1. **Create ONE self-contained file (`src/modules/<name>.rs`)**: Define `<Name>State`, `<Name>Module`, implement `crate::modules::Module` (`meta`, `meta_mut`, `handle_event`, `render_card`, `as_any`, `as_any_mut`), and place its GPUI card renderer (stateless or lazily retained `Entity`) in the same file.
2. **Register in ONE factory line (`src/modules/handler.rs`)**: Add `ModuleType::<Name> => Some(Box::new(<Name>Module::new(reg)))` inside `ModuleHandler::create_module` and export `pub mod <name>;` in `src/modules/mod.rs`.
3. **Done**: `DashboardPage`, `AppShell`, and `AppState` require **zero edits**—`ModuleHandler` automatically registers, routes events, tracks visibility/availability, and renders the module card.

### 5. Adding a New Communication Transport

1. Create a self-contained transport struct in `src/services/<name>_transport.rs` owning its own I/O loop, state, `send_command`, and clean `Drop` teardown.
2. Add one variant to `ConnectionRequest`, `CommunicationTransport`, and `Service::connect` in `src/services/service.rs`. Every page and module automatically works over the new transport without knowing its internals.

---

## Hardware Verification Checklist (Manual Bench Pass)

See the [POLISH test report](../audit/documentation/polish/POLISH_TEST_REPORT.md) for Windows, simulation, and loopback coverage. Use a supervised bench with the intended ESP32 for [ISS-0046](../audit/issues/low/ISS-0046.md). Identify the USB COM port with `just doctor ports`, then use `just build-all COM3` with the actual USB port when you intend to flash and launch the app. Keep the programming port free of other monitors.

- [ ] **USB Serial and key provisioning**. Confirm the intended bridge appears as Windows USB serial, connect at `115200` baud, and verify `ESP32 statistics` and protocol v2. Use a bench device for pairing and key clearing so that live pairing state is preserved.
- [ ] **Bluetooth Classic SPP**: Pair `Pinora Dev ESP32` in Windows Bluetooth settings; verify the outgoing SPP port (e.g., `COM7`) appears under **Bluetooth SPP**, connect without reset pulse, confirm mutual HMAC `Authenticated` state, and verify radio-link key provisioning remains blocked.
- [ ] **Wi-Fi TCP Listener**: Start the Wi-Fi listener on port `7878` (`0.0.0.0` or LAN IP), connect ESP32 using `PINORA-AUTH 1 <DEV_TOKEN>`, verify `Listening → Connected` transition, HMAC session establishment, and clean **Stop listener**.
- [ ] **Physical LiDAR Sweep**: Open **LiDAR**, verify `servo_x`, `servo_y`, and `rangefinder` child modules resolve via `parent_id`, set a bounded ROI and step, run **Start scan**, observe real-time accumulation in both **Heatmap** and **3D Point Map** (orbit/pan/zoom/fit/ROI highlight), test **Select ROI** auto-handoff, **Clear scan**, **Home sensors (0°, 0°)**, and **Stop scan** + mid-scan disconnect recovery.
