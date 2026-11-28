# Pinora — Observed System Architecture (MERIDIAN Baseline)

**Baseline**: `f596941` (`feat/lidar-image-x-stride`), version `0.8.0-alpha`.

## High-Level Topology

```mermaid
flowchart LR
    React["UI/src (React 19 + Zustand 5 + Zod 4)"]
    Tauri["UI/src-tauri (Tauri v2 Rust Bridge)"]
    Proto["protocol/ (pinora-protocol)"]
    FW["Firmware_Templates/ (ESP32 ESP-IDF Rust)"]
    HostTests["tests/firmware-host (Host Mirror)"]
    HwProbe["tests/hardware-probe (On-Device CLI)"]

    React <-->|"IPC invoke + Tauri events"| Tauri
    Tauri <-->|"USB Serial / BT SPP COM / TCP Wi-Fi (NDJSON)"| FW
    Proto -.->|"path dep (auth feature)"| Tauri
    Proto -.->|"path dep (auth feature)"| FW
    Proto -.->|"golden wire_format.txt"| React
    Proto -.->|"path dep (auth feature)"| HostTests
    Proto -.->|"path dep (auth feature)"| HwProbe
    FW -.->|"#[path] hardware-free modules"| HostTests
```

## Subsystems & Ownership Boundaries

| Subsystem | Path | Responsibility & State Ownership | Key Contracts |
|---|---|---|---|
| Shared Protocol | `protocol/` | Wire types (`ProtocolMessage`, `IncomingCommand`, `SignedCommand`, `AuthMessage`), `LineFramer` (8 KiB max), constant-time HMAC-SHA256 `DeviceSession`/`ClientSession`, Wi-Fi/BT config constants. | Wire format pinned by `tests/golden/wire_format.txt` (contract C-01). Protocol version 2. |
| ESP32 Firmware | `Firmware_Templates/` | Single-threaded main loop (`runtime::run`, 1 ms period) owning insertion-ordered `ModuleRegistry`, peripheral lifetimes (`HardwareContext`), `board::install_active_modules` (`led1`, `led2`, `led3`, `lidar`), background transport workers (`bluetooth`, `wifi`, `console`), NVS `KeyStore`, `TransportEmitter` (128-slot `sync_channel`). | Startup order (C-15), non-fatal error reporting (C-16), `just flash` / `.cargo/config.toml` (C-17). |
| Host Test Harness | `tests/firmware-host/` | Compiles 18 hardware-free firmware modules directly via `#[path]` on host Rust to test auth gate, framing/discovery cache, drop stats, scheduling, actuator motion, LiDAR scan planning, NEC/RFID codecs, and pin map invariants. | No ESP-IDF deps allowed in those 18 files; `pin_map.rs` scans `main.rs` & `board/mod.rs`. |
| Hardware Probe | `tests/hardware-probe/` | Standalone CLI for real ESP32 USB + BT SPP persistence, auth handshake, and replay checks (`just hw-test`). | Must leave device unprovisioned on completion. |
| Tauri Desktop Backend | `UI/src-tauri/` | Native COM (`serial_transport.rs`) and TCP (`wifi_transport.rs`) I/O, Windows BT SPP PnP discovery (`bluetooth_ports.rs`), persistent HMAC keys (`device_keys.rs`), backend-only auth/signing (`auth_link.rs`), inbound line classification (`line_classifier.rs` → `espState`/`espConsole`/`deviceAuth`). | IPC commands (C-06), emitted events (C-07), keys never leave Rust backend. |
| React Desktop Frontend | `UI/src/` | HashRouter (`/` Dashboard, `/lidar`, `/logs`), Zustand `useModuleFront` composed from 4 slices (`transport`, `registry`, `logs`, `auth`), 9 module families under `lib/Modules/*`, handwritten Zod schemas validated against `protocol/tests/golden/wire_format.txt`, virtualized log viewer, Base UI/Tailwind v4 components. | Store field/action names tested by `UI/tests/store.test.ts`; wire schemas tested by `UI/tests/protocol-fixtures.test.ts`. |

## Key Architectural Weaknesses Identified in MERIDIAN 0

1. **Bidirectional blocking channel cycle in firmware (`ISS-0015`)**: `main` → `emitter` → `manager` → `transport_outbound` → `worker` → `incoming` → `main` can deadlock when both queues fill.
2. **Transport lifecycle state split in Tauri & Frontend (`ISS-0016`, `ISS-0017`, `ISS-0019`)**: Unexpected disconnects and partial connect failures leave stale handles, leaked listeners, or suppressed `"Disconnected"` events.
3. **Duplicated auth outcome dispatch (`ISS-0026`) and frontend module action state machines (`ISS-0035`)**: Same control-flow logic copy-pasted across transports and module views, creating inconsistent behavior (`ISS-0003`, `ISS-0004`).
4. **Hot-path overhead on resource-constrained paths (`ISS-0027`, `ISS-0028`, `ISS-0029`, `ISS-0034`)**: Per-line `Vec` reallocation in `LineFramer`, double JSON parse for `SignedCommand`, soft-`f64` clock conversions in ESP32 main loop, per-chunk `Vec` + `drain()` in Bluetooth, and 32,761 `fillRect` calls per mousemove in LiDAR `PlayGround`.
5. **Toolchain & dependency drift (`ISS-0014`, `ISS-0027`, `ISS-0036`, `ISS-0040`)**: Missing `.cargo/config.toml`, MSRV mismatch (`1.82` vs `2024`/`1.88`), unused/overlapping UI dependencies, committed `.rustc_info.json`, and docs lagging active LiDAR wiring.
