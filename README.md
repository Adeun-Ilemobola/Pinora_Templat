# PINORA v0.8.0-alpha

**Maintainer-developed ESP32 control workspace. Release metadata: `0.8.0-alpha`.**

> [!WARNING]
> **ALPHA SOFTWARE — ARCHITECTURE HIGHLY UNSTABLE**
>
> Pinora is in active alpha development. The current implementation is stable enough for the author's present development workflow, but its architecture and public contracts are not stable.
>
> APIs, protocol structures, module boundaries, frontend and firmware architecture, state management, transports, types, names, and file layout may change frequently. Components may be moved, rewritten, replaced, or removed with little notice. There are no compatibility or migration guarantees between alpha revisions.
>
> Production use is not recommended. External integrations, architecture-dependent forks, and long-lived tooling should not depend on the current internals. Coordinate substantial contributions with the maintainer before starting work.

Pinora connects ESP32 hardware to the native Rust and GPUI Pinora Studio over a shared newline-delimited protocol. Firmware owns peripherals and module behavior; the desktop discovers module registrations and displays device events. This repository is primarily the author's active development environment.

## Documentation entry point

This README describes the current working-tree implementation. On 2026-11-02 the Bluetooth image was verified on an attached ESP32 with three LEDs (GPIO 12/14/27) by `just hw-test`: authentication, pairing, rediscovery, LED commands and reconnect replay (see `docs/audits/phases/phase-2/phase-2b/RESULT.md`). The Wi-Fi image and the other module families have not been verified on hardware. Source is authoritative. See the [architecture review](docs/architecture-audit.md), [Bluetooth guide](Firmware_Templates/BLUETOOTH_TRANSPORT.md), and [Wi-Fi guide](Firmware_Templates/WIFI_TRANSPORT.md) for details.

- [Architecture overview](#architecture-overview) and [data flow](#data-flow)
- [Frontend](#frontend-architecture), [firmware](#firmware-architecture), and [shared protocol](#shared-protocol)
- [Module coverage](#module-system) and [transports](#transport-layer)
- [Toolchain](#development-toolchain), [building](#building), and [configuration](#configuration)
- [Limitations](#current-limitations) and [external use](#external-use--contributions)

## Development status

| Dimension | Current policy |
|---|---|
| Current implementation | Stable enough for the author's present development workflow; this audit does not establish hardware reliability |
| Architecture | Highly unstable alpha architecture, including internal and public APIs |
| Compatibility | No compatibility guarantees between development revisions; product version is not a negotiated wire version |
| External use | Not a stable platform for production systems or third-party integrations |

## What Pinora is

Pinora is a modular embedded-control development project. It contains real actuator and sensor implementations and a desktop interface for serial discovery, protocol inspection, and controls. It is not yet a general-purpose robotics framework with stable extension APIs.

## v0.8.0-alpha

This milestone label describes the current tree, rather than a historical changelog:

- React dashboard with Serial, Wi-Fi, and paired Bluetooth SPP connection controls, protocol v2 device pairing & security status, a startup ESP32 information snapshot, virtualized bounded (5,000-entry) protocol logs, a dedicated LiDAR workspace (`/lidar`), and dedicated module controls for all 9 desktop module families (LED, Servo, Button, IMU, Rangefinder, Remote Receiver, RFID, Stepper, and LiDAR).
- The current firmware selects Bluetooth SPP at startup and wires three PWM LEDs plus the LiDAR composite (PCA9685 pan/tilt servos + VL53L1X rangefinder) in `Firmware_Templates/src/board/mod.rs`. Windows pairing and outgoing virtual COM discovery have been observed; the maintainer reports the Bluetooth implementation works.
- Rust protocol types and handwritten Zod schemas cover all 9 active/compiled module families and are cross-checked by the shared golden wire fixture (`UI/tests/protocol-fixtures.test.ts`).
- First-party product/package versions share `0.8.0-alpha`. Dependency, compiler, SDK, and schema versions retain their own meanings.

## Architecture overview

Native Pinora Studio retains one application state for all views and runs its USB Serial, Bluetooth Classic SPP, Wi-Fi TCP and simulated transports in the background. The native app and firmware share the Rust protocol crate. See the [native architecture guide](UI_GPUI/README.md#architecture--data-ownership).

### Legacy desktop architecture

```mermaid
flowchart LR
    Views["React views"] -->|"module actions"| Stores["Zustand module stores"]
    Stores -->|"JSON string / invoke send_data"| Backend["Tauri Rust transport bridge"]
    Backend -->|"paired outgoing SPP COM"| Bluetooth["Firmware Bluetooth SPP server"]
    Backend -.->|"authenticated TCP / source option"| Reader["Firmware Wi-Fi client"]
    Backend -.->|"USB serial / source option"| Serial["Firmware serial reader"]
    Bluetooth -->|"bounded command queue"| Registry["Main loop / module registry"]
    Reader -->|"bounded command queue"| Registry
    Serial -.-> Registry
    Registry -->|"tick and handle_command"| Hardware["Modules / ESP-IDF peripherals"]
    Hardware -->|"ProtocolMessage"| Emit["Bounded transport emitter"]
    Emit -->|"JSON line / selected transport"| Backend
    Backend -->|"espState and connection events"| Front["useModuleFront / JSON parsing"]
    Front -->|"registration and state updates"| Stores
    Stores -->|"subscriptions"| Views
    Protocol["Rust pinora-protocol"] -.-> Reader
    Protocol -.-> Emit
    TS["Handwritten TypeScript schemas"] -.-> Front
```

| Subsystem | Responsibility and state owner | Boundary |
|---|---|---|
| React frontend | Connection presentation, registry, per-module stores, logs, theme and view drafts | Tauri `invoke` commands and `espState` events |
| Tauri backend | USB/SPP COM port lifecycle, TCP listener, writes, Wi-Fi authentication and wire validation | COM and Wi-Fi lines are validated as Rust `ProtocolMessage`s (COM since audit Phase 1C; other COM lines go to `espConsole`); depends on `pinora-protocol` but does not own module state |
| Firmware | Hardware state, module UUIDs, top-level registry and scheduling | Typed commands in; typed protocol messages out |
| Rust protocol | Serde wire definitions shared with firmware | No ESP-IDF or UI-framework dependencies |
| TypeScript protocol | Manually maintained Zod schemas and inferred types | Handwritten, covering every Rust family and tested against the Rust golden fixture (`UI/tests/protocol-fixtures.test.ts`); validates received messages and outgoing commands. Protocol version 2 (`SystemInfo.protocol_version`) |

There is no root Cargo workspace. Firmware, protocol, `UI_GPUI` and `UI/src-tauri` are separate Cargo packages. `UI` is the original frontend package. Firmware and desktop Rust both have local path dependencies on protocol. A CI workflow (`.github/workflows/ci.yml`) runs the host-side suites; no first-party CLI implementation or complete scaffold generator exists in this tree.

## Architecture stability

These internals are especially transitional:

- Frontend global connection/registry ownership versus per-module stores and component-local drafts.
- Handwritten Rust/TypeScript wire definitions (fixture-tested, not generated).
- Registration timing, parent/child module addressing (`parent_id` is `""` when none), and which modules replay state on rediscovery.
- Transport queue limits, reconnect replay, development-only Wi-Fi authentication, and Bluetooth pairing behavior.
- LiDAR scan logic, UI controls, module hierarchy, and event chunk delivery.
- Template metadata and development recipes left over from earlier architecture.

All may change substantially before a stable release. See the [evidence-based review](docs/architecture-audit.md#architecture-quality-review).

## Repository structure

| Path | Ownership |
|---|---|
| [UI_GPUI](UI_GPUI) | Native Rust desktop, GPUI pages, state and transport services |
| [UI/src](UI/src) | React entry point, pages, components, Zustand stores, handwritten protocol schemas |
| [UI/src-tauri](UI/src-tauri) | Native serial bridge, Tauri metadata, permissions and packaging |
| [Firmware_Templates/src](Firmware_Templates/src) | ESP32 firmware: `main.rs` (startup order), `board/` (wiring, pin map), `runtime/` (main loop), `core/` (module contract, hardware helpers, transports), `modules/{actuators,sensors,composite}`, `utilities/` |
| [protocol/src](protocol/src) | Rust commands, events, registration, identity and payload types |
| [pinora.toml](pinora.toml) | Product/template metadata and directory names; not a runtime hardware loader |
| [justfile](justfile) | Convenience development, build, check, flash and clean recipes |
| [.espConfig/esp_config.json](.espConfig/esp_config.json) | Legacy template metadata with relative paths and stale commands; not a current setup guide |
| [docs/architecture-audit.md](docs/architecture-audit.md) | Architecture debt, version inventory and validation notes |
| [docs/audits](docs/audits/README.md) | Historical audit and modernization record (`PIN-TPL-NNN`) |
| [audit/README.md](audit/README.md) | POLISH, CANOPY and MERIDIAN issue and verification records |

`node_modules`, `dist`, `target`, and `.embuild` are generated dependencies/output, not architecture components. Firmware and Tauri Cargo lockfiles and the Bun lockfile are tracked; the standalone protocol lockfile is ignored.

## Data flow

The following traces describe the legacy desktop. Native Pinora Studio sends typed commands and receives typed protocol events in-process through its [session architecture](UI_GPUI/README.md#architecture--data-ownership).

**Command:** LED slider commit/toggle → per-module action → [IncomingCommand.ts](UI/src/lib/IncomingCommand.ts) serializes `{id, command}` → `invoke("send_data")` → Tauri writes the selected USB/SPP COM port or authenticated TCP frame → selected firmware transport deserializes `IncomingCommand` → existing main-loop receiver → exact UUID lookup in the top-level registry → module `handle_command` → hardware write → returned event.

**Event:** module emits `EventPackage { id, event }` → bounded transport emitter → selected firmware transport writes a JSON line → Tauri validates the line as a Rust `ProtocolMessage` (Wi-Fi listener or COM reader) and emits it as `espState`; COM lines that are not protocol messages are emitted as `espConsole` → frontend parses JSON and validates it with Zod `ProtocolMessageSchema` → logs and routes registration/system/module event → per-module store → React subscription.

**Connection:** frontend disconnects first and installs listeners. USB Serial opens a COM port and toggles DTR/RTS; Bluetooth opens a paired SPP virtual COM port without USB reset signaling. Wi-Fi starts an authenticated TCP listener. Bluetooth and Wi-Fi firmware workers cache system information and registrations for replay on reconnect. After every connect the frontend also sends the protocol v1 system command `{"id":"SSI","command":{"System":{"Rediscover":{}}}}`, and the firmware re-sends a fresh system snapshot, every registration and each module's current state, on every transport including USB. A USB read error is reported as `serialConnection: "Disconnected"`. Frontend disconnect clears the module registry and system info. A new connection clears them and the logs before the port opens; disconnect retains logs.

## Frontend architecture

This section describes the original React/Tauri desktop in `UI/`.

[UI/src/App.tsx](UI/src/App.tsx) uses React Router hash routes for `/`, `/lidar`, and `/logs`, with [AppLayout](UI/src/components/AppLayout.tsx) providing a persistent sidebar and theme controls. Vite serves port 1420; `@` resolves to `UI/src`. React 19, TypeScript, Zustand 5, Zod 4, Tailwind 4, and reusable Base UI/shadcn-style components are declared in [package.json](UI/package.json).

[useModuleFront](UI/src/lib/Modulefront.ts) composes four Zustand slices (`transport`, `registry`, `logs`, `auth`): connection status and mode, listener cleanup functions, a UUID-to-store registry, a lookup-name-to-UUID map (recording non-empty duplicate lookup names), bounded batched protocol logs (`LOG_CAPACITY = 5_000`), device authentication state, and the latest system snapshot. Registration creates vanilla Zustand stores for all 9 module families (`Led`, `Button`, `Imu`, `Lidar`, `Rangefinder`, `RemoteReceiver`, `Rfid`, `Servo`, `StepperMotor`); re-registrations preserve existing stores and parent IDs become a `hasParent` flag so child modules stay under their parent's control.

[Module implementations](UI/src/lib/Modules) live in one directory per family, split into `schema.ts`, `store.ts` and `view.tsx`, re-exported by `index.ts`. Writable module views share `useModuleCommand` for connection/authentication gating, in-flight locking, and inline error reporting; event-driven sensor cards share `useActivityFlash`. [LogViewer](UI/src/components/LogViewer.tsx) virtualizes the bounded 5,000-entry history with cached summaries/search and JSON export.

The LiDAR page (`/lidar`) connects directly to the registered `Lidar` store and its child servo/rangefinder stores, rendering live chunked `PointMap` scans on an offscreen-cached canvas with ROI selection, step sizing, manual target positioning, and servo nudging. Browser-only Vite preview does not provide native serial IPC; console warnings and errors are also forwarded to the Tauri logging plugin.

## Firmware architecture

[main.rs](Firmware_Templates/src/main.rs) initializes ESP-IDF patches/logging and UART0, selects `TransportType::Bluetooth` for the current image, creates the SPP server and emitter, sends system information, constructs shared hardware, creates modules, registers them and starts transport command ingress. Changing the source selection to Wi-Fi or Serial builds those existing paths; no runtime switching or automatic failover exists. Hardware wiring for the active image lives in [board/mod.rs](Firmware_Templates/src/board/mod.rs) (with a pin map); commented wiring for inactive families is in [board/disabled_wiring.rs](Firmware_Templates/src/board/disabled_wiring.rs). The main loop is in [runtime/mod.rs](Firmware_Templates/src/runtime/mod.rs).

Current startup wiring:

| Instance | Hardware/configuration |
|---|---|
| `led1`, `led2`, `led3` | GPIO 12, 14, 27; LEDC channels 0, 1, 2; shared 5 kHz / 13-bit timer |
| `lidar` (pan/tilt servos + VL53L1X) | PCA9685 PWM channels C0/C1 + VL53L1X rangefinder on shared I2C0 |
| Shared I2C | I2C0, SDA GPIO21, SCL GPIO22, 100 kHz |

[HardwareContext](Firmware_Templates/src/core/hardware/context.rs) creates the LED timer, retains the shared I2C bus, and initializes the PCA9685 PWM driver used by the LiDAR servos. Since audit Phase 1D, servo, stepper and LiDAR construction moves nothing; their sweeps are explicit `run_self_test()` calls, stepper targets are bounded, and LiDAR scans always terminate.

The main thread owns the insertion-ordered module registry and peripheral lifetimes. I2C/PWM sharing uses `Rc<RefCell<...>>` and `RcDevice` on that thread. The loop runs at a fixed 1 ms period (`CONFIG_FREERTOS_HZ=1000`): it ticks all modules in construction order, handles pending commands, then blocks until the next period; measured on hardware, the mean period is 1.000 ms with p99 ≤ 1.2 ms ([runtime/schedule.rs](Firmware_Templates/src/runtime/schedule.rs)). Tick errors are reported as rate-limited `SysLog`s, and a failing command is reported as a `SysLog` without stopping the loop ([runtime/dispatch.rs](Firmware_Templates/src/runtime/dispatch.rs)). Out-of-range LED brightness is clamped to 100 with a warning.

[TransportEmitter](Firmware_Templates/src/core/transport/emitter.rs) has a 128-message `sync_channel` and a transport sender worker. Registration/system messages block until enqueue succeeds; runtime events/logs use `try_send` and can be dropped. Wi-Fi and Bluetooth each add bounded work queues and cache system/registration messages for reconnect replay. Reliable enqueue is not acknowledgement, persistence, or guaranteed delivery. System heap/flash/partition fields are formatted strings captured once at startup; `maximum_app_slot` is the running partition size, not a scan of all slots.

Important dependencies include ESP-IDF service/HAL/sys, Serde, UUID, embedded-hal bus sharing, PCA9685, VL53L1X ULD and MFRC522. A dependency alone does not imply active hardware support. See [module coverage](#module-system).

## Shared protocol

[protocol/src](protocol/src) defines the actual Rust wire contract. Default Serde external tags are used for envelope enums; some payload families retain internal `event_type` tags. Do not infer one uniform payload shape.

| Type | Current content |
|---|---|
| `IncomingCommand` | String `id` and nested `command`; no longer flattened |
| `ModuleCommand` | Led, Servo, Lidar, Rangefinder, StepperMotor, Rfid |
| `ProtocolMessage` | Registration, ModuleEvent, System |
| `EventPackage` | Source UUID `id` plus `ModuleEvent` |
| `ModuleEvent` | Led, Servo, Lidar, Button, SysLog, Rangefinder, StepperMotor, Imu, Rfid, RemoteReceiver |
| `Registration` | `id`, `module_type`, `lool_up_id`, `parent_id` |

Current LED examples (each transported as one JSON line):

```json
{"id":"module-uuid","command":{"Led":{"SetState":{"state":80}}}}
```

```json
{"ModuleEvent":{"id":"module-uuid","event":{"Led":{"Brightness":{"level":80}}}}}
```

`lool_up_id`, `manuel_id`, `RangPoint`, `distant`, and `Idol` are existing spellings, not documentation typos to silently normalize. Runtime UUIDs are regenerated at boot; lookup names are caller-provided labels. No wire-version negotiation or compatibility handshake is implemented. Alpha protocol compatibility is not guaranteed. Aligning the protocol crate's package version does not add a schema version or change message layouts.

The desktop maintains matching Zod schemas in [UI/src/lib/protocol](UI/src/lib/protocol) and per-module `schema.ts` files. Incoming `espState` lines are parsed and validated with `ProtocolMessageSchema.safeParse`, outgoing commands are validated with `IncomingCommandSchema.parse`, and every Rust wire variant is cross-checked against `protocol/tests/golden/wire_format.txt` in `UI/tests/protocol-fixtures.test.ts`. Tauri validates inbound messages with Rust protocol types on every transport.

## Module system

[ModuleCore and Module](Firmware_Templates/src/core/module.rs) provide UUID identity, module kind, manual lookup name, optional parent identity, registration, event/log emission, `tick`, and `handle_command`. The main registry dispatches top-level module IDs and routes child UUIDs through `Module::child_mut` (used by LiDAR's child servos and rangefinder).

| Family | Firmware status | Current desktop coverage |
|---|---|---|
| LED | Implemented and instantiated ×3 | Registration, brightness events, set/toggle controls |
| LiDAR | Implemented and instantiated in `board/mod.rs` | Dedicated `/lidar` page with live chunked `PointMap` canvas, ROI, step, target, and servo controls |
| Servo | Implemented; instantiated as LiDAR pan/tilt children | Registration, angle/pivot store, and Dashboard card for standalone servos |
| VL53L1X rangefinder | Implemented; instantiated as LiDAR child | Registration, ranging/budget/mode controls, and Dashboard card for standalone sensors |
| Button | Compiled implementation, inactive in `board/mod.rs` | Registration, `Ckick` event count, and Dashboard card |
| Stepper, RFID, IMU, remote receiver | Compiled implementations, inactive in `board/mod.rs` | Registration, stores, and Dashboard cards wired for every family |
| Joystick | Compiled source, inactive in `board/mod.rs` | No dedicated desktop card |
| LED cluster | Classification enum only | No current integration |

These labels describe source integration, not hardware qualification. Extending a module involves Rust payloads, firmware behavior and startup wiring, registration/routing, TS types, store actions and views. There is no automatic plugin discovery or code generation tying these steps together.

## Transport layer

| Transport | Status |
|---|---|
| Bluetooth Classic SPP | Current firmware boot selection. Bluedroid server advertises `Pinora Dev ESP32`; authenticated/encrypted SPP carries the existing JSON lines. Tauri opens a paired Windows outgoing virtual COM port. Pairing and port discovery were observed; end-to-end operation is maintainer-reported. |
| Wi-Fi/TCP | Source-selectable firmware path. ESP32 client connects to Tauri listener, authenticates with a shared development token, exchanges newline-delimited JSON, reconnects and replays system/registration messages. No encryption or production credential handling. |
| Serial/UART | Source-selectable firmware path; newline-delimited JSON can mix with console output. |
| Tauri IPC | USB/SPP COM port and Wi-Fi listener commands, `send_data`, `espState`, `espConsole` (non-protocol COM lines, since audit Phase 1C), `wifiConnection`, and `bluetoothConnection` events. |

Tauri validates inbound Rust protocol messages on every transport (USB/SPP COM and Wi-Fi, with non-protocol COM lines sent as `espConsole`) and enforces the 8 KiB wire line limit on outgoing commands. Both the firmware transports and the desktop COM reader cap incoming line length at 8 KiB (`MAX_LINE_BYTES`). Bluetooth firmware bounds commands to 8 KiB and chunks writes while waiting for SPP write completion and congestion clearance. There is no delivery acknowledgement/retry protocol.

On Windows, `serialport` can classify outgoing Bluetooth COM ports as `Unknown`. Tauri intersects available serial ports with Windows Bluetooth device metadata and excludes the incoming listener. Port numbers are assigned by Windows and must be discovered on each machine; USB programming and outgoing SPP ports are different devices.

## Development toolchain

- **Supported firmware compiler: ESP Rust 1.93.0.0 (`esp-1.93`), LLVM 20.1.1.** [rust-toolchain.toml](Firmware_Templates/rust-toolchain.toml) selects it.
- **ESP-IDF 5.5.3**, target `xtensa-esp32-espidf`, MCU `esp32`. Cargo builds `std` and `panic_abort` through `build-std`; `ldproxy` is the linker wrapper.
- ESP Rust 1.97.0.0 / LLVM 21.1.3 failed a prior controlled trial in Xtensa aggregate ConstantPool lowering, matching [esp-rs/rust #277](https://github.com/esp-rs/rust/issues/277). A fresh frozen 2026-10-08 trial found ESP Rust 1.98.1.0 build-compatible in debug and release with the same current firmware inputs; it is not the project default and has not been hardware-tested. ESP 1.93 remains selected until a separately authorized adoption decision.
- Native desktop: stable x64 MSVC Rust, C++ build tools and GPUI Kit 0.11.0 with its tracked lockfile. Legacy Tauri development also uses Bun and WebView2.
- Protocol uses edition 2024; firmware declares `rust-version = "1.88"`.

The firmware manifest pins the ESP Git patch revisions, and its tracked lockfile fixes the resolved dependency graph. Preserve it and use locked/frozen builds. Frozen also requires the relevant registry, Git, SDK, and build-std caches to be available.

Historical compiler controls and trial artifacts are preserved outside the repository; they are not fresh-clone prerequisites. The tracked firmware lockfile is authoritative for the working tree.

## Build and run on Windows

Run these recipes from the repository root with PowerShell 7 and [just](https://just.systems/man/en/). Native Pinora Studio uses stable x64 MSVC Rust, the Visual Studio C++ build tools and Direct3D 11.1+. Release builds also use the Windows SDK's `fxc.exe`. Firmware uses the pinned ESP Rust/ESP-IDF setup above, `ldproxy`, and `espflash` 4.6 or later for flashing.

| Command | Result |
|---|---|
| `just` or `just help` | List recipes. |
| `just doctor` or `just doctor ports` | Check prerequisites. The optional `ports` argument lists present USB COM ports. |
| `just run-ui` or `just ui` | Build incrementally and launch native Pinora Studio. |
| `just build-ui` or `just build-ui release` | Build native Pinora Studio with its tracked lockfile. |
| `just build-firmware` | Build the release ESP32 ELF. |
| `just build-all-only` or `just build-all-only release` | Compile the protocol, firmware and native UI. Use this where older automation called `build-all` for compilation only. |
| `just check-ui` | Check formatting, locked compilation and strict Clippy. |
| `just test-ui` or `just test-ui release` | Run native tests with simulated devices and TCP loopback. |
| `just check-all` / `just test-all` | Run compilation and lint checks, or the protocol, firmware-host and native UI test suites. |
| `just legacy-ui-run`, `just legacy-ui-build`, `just legacy-ui-check`, `just legacy-ui-test` | Use the original Tauri UI with Bun. `just test-tauri` runs its Rust tests after a frontend build. |

The firmware target cache defaults to `C:/t`. To override it for a firmware build, set `CARGO_TARGET_DIR` for that invocation and use a short path. The standalone protocol lockfile is ignored and Cargo resolves it locally on the first standalone build. The firmware and native UI use their tracked lockfiles.

### Flash the ESP32 and open Pinora Studio

Confirm the intended board's USB COM port, then run the following. Replace `COM3` with that port.

```powershell
just build-all COM3
# Optional desktop release profile
just build-all COM3 release
```

`just flash-and-run` is an alias. The workflow checks the tools and selected port, builds the ESP32 ELF and its ESP-IDF bootloader and partition table, flashes and releases the port, then builds and opens the native app. Connect from the desktop when ready. With no port argument, the workflow requires a single positively identified ESP32 USB port. Generic bridges such as CP210x and CH34x require an explicit COM argument. Bluetooth virtual COM ports are excluded.

`just flash COM3` builds, flashes and opens the serial monitor. `just flash COM3 no-monitor` releases the port after flashing. Close the monitor before connecting from the desktop. `just hw-test <usb> <bt>` opens real USB and Bluetooth links and can actuate attached modules. See the [supervised hardware checklist](UI_GPUI/README.md#hardware-verification-checklist-manual-bench-pass).

For Wi-Fi development, a fresh checkout uses [example placeholders](protocol/src/wifi_config.example.rs). Use ignored local Wi-Fi values and the firmware's `TransportType::Wifi` selection when targeting an actual network. USB serial connection may reset the board through its control lines.

## Configuration

| File | Meaning |
|---|---|
| [Firmware Cargo config](Firmware_Templates/.cargo/config.toml) | Target/cache directory, linker/runner, MCU/IDF environment, build-std |
| [Firmware manifest](Firmware_Templates/Cargo.toml) | Dependencies, Git patches, unchanged development/release optimization |
| [sdkconfig.defaults](Firmware_Templates/sdkconfig.defaults) | Main stack 8192; event/idle/pthread stacks 4096; Classic SPP/Bluedroid enabled |
| [build.rs](Firmware_Templates/build.rs) | Propagates embuild ESP-IDF environment |
| [Tauri config](UI/src-tauri/tauri.conf.json) | Dev/build hooks, window, assets and bundle metadata; template product name/identifier remain |
| [Tauri capabilities](UI/src-tauri/capabilities/default.json) | Main-window core and log permissions |
| [Vite config](UI/vite.config.ts) / [TS config](UI/tsconfig.json) | React/Tailwind plugins, port, aliases, strict type/unused checks |
| [pinora.toml](pinora.toml) | Release metadata; `schema_version = 1` is separately meaningful |
| [wifi_config.example.rs](protocol/src/wifi_config.example.rs) | Placeholder values, used automatically when the ignored local `wifi_config.rs` is absent; a local password and token compile into firmware and desktop |
| [bluetooth_config.rs](protocol/src/bluetooth_config.rs) | Shared SPP name and message-size settings, with no static pairing secret |

No runtime consumer of `pinora.toml` or `.espConfig/esp_config.json` was found in authored application/build code. The Rhai script lists additional chip targets; that is template data, not verified board support.

## Current limitations

The [audit index](audit/README.md) records verification and unresolved findings. CI runs native, protocol, firmware-host and legacy checks without devices. Physical verification for the native app is tracked in [ISS-0046](audit/issues/low/ISS-0046.md).

## Roadmap / near-term direction

Existing partial code points toward LiDAR controls and scan-state visualization, broader module UI coverage, and transport/template cleanup. These are unfinished areas to coordinate with the maintainer, not release commitments. Protocol/identity/lifecycle decisions can change as that work proceeds.

## External use / contributions

Pinora v0.8.0-alpha is primarily under active personal development. Coordinate major architectural contributions first. External users must expect frequent breaking internal changes and should not build production systems or long-lived integrations against these contracts. This policy describes alpha maturity; it does not imply abandonment or determine licensing.

## License

No repository license file or first-party manifest license declaration was found in the current tree. Do not infer a project license from third-party dependencies, template assets, or historical documentation. Clarify intended licensing with the maintainer before external redistribution.
