# Operation MERIDIAN — Repository Coverage Map

Audit date: `2026-11-28` | Baseline: `f596941` (`feat/lidar-image-x-stride`).

Every first-party source, configuration, build, and test file in the repository was inspected line-by-line during MERIDIAN 0 across three dedicated passes (Protocol/Tests/Tauri, ESP32 Firmware, Frontend UI/Store) plus direct coordinator verification.

| Area / Path | Owner / Role | Audit Passes Applied | Coverage Status | Evidence / Test Baseline | Related Issue IDs |
|---|---|---|---|---|---|
| `protocol/src/**`, `protocol/build.rs`, `protocol/Cargo.toml` | Shared wire protocol & auth | Correctness, security, framing, MSRV, performance, readability | **Inspected (100%)** | 31/31 tests (`--all-features`), 13/13 (default), clippy & rustfmt clean | `ISS-0027`, `ISS-0041` |
| `protocol/tests/**` | Wire golden, framing & RFC 4231 auth tests | Test quality, golden completeness | **Inspected (100%)** | All passing | `ISS-0041` |
| `Firmware_Templates/.cargo/config.toml` | ESP32 Cargo target/linker/IDF env | Build & config audit | **Inspected (missing)** | Reproduced `cargo +esp-1.93 check` exit 101 | `ISS-0014` |
| `Firmware_Templates/Cargo.toml`, `build.rs`, `rust-toolchain.toml`, `sdkconfig.defaults`, `pre-script.rhai`, `*_TRANSPORT.md` | Firmware build, SDK config & transport docs | Build, dependencies, MSRV, dead files, docs | **Inspected (100%)** | Diff & static inspection | `ISS-0027`, `ISS-0039`, `ISS-0040` |
| `Firmware_Templates/src/main.rs`, `board/**` | Startup order, board wiring, pin map, disabled snippets | Architecture, pin safety, duplication, docs | **Inspected (100%)** | `pin_map` host test passing; `board/mod.rs` LiDAR preserved | `ISS-0039`, `ISS-0040` |
| `Firmware_Templates/src/core/module.rs`, `core/hardware/**` | Module trait/registry, console, context, pins, system info, timing | Safety, abstractions, soft-float performance, dead wrappers | **Inspected (100%)** | `module` host test passing | `ISS-0028`, `ISS-0039` |
| `Firmware_Templates/src/core/transport/**` | Transport manager, emitter, BT SPP, Wi-Fi, serial, console, auth gate, device keys, cache, drops, pairing window | Concurrency/deadlocks, bounding, security, chunking perf, duplication | **Inspected (100%)** | Host tests for pure submodules passing; BT/Wi-Fi/console/keys reviewed by source (no attached ESP32 hardware) | `ISS-0015`, `ISS-0021`, `ISS-0022`, `ISS-0028`, `ISS-0029`, `ISS-0039` |
| `Firmware_Templates/src/runtime/**` | Main loop, dispatch, fixed-rate scheduler, tick error reporter | Concurrency, stack size, dead `Wait::Block`, soft-float perf | **Inspected (100%)** | Host tests for `dispatch`, `schedule`, `tick_errors` passing | `ISS-0015`, `ISS-0028`, `ISS-0039` |
| `Firmware_Templates/src/modules/**`, `utilities/**` | Actuators (LED, Servo, Stepper), Composite (LiDAR), Sensors (Button, IMU, Joystick, NEC, Rangefinder, Remote, RFID), Math & RateLimiter | Correctness, safety, hardware protocols, heap/CPU, dead code | **Inspected (100%)** | Host tests for `led_mapping`, `servo_position`, `stepper_motion`, `lidar_scan`, `nec`, `rfid_record`, `math`, `rate_limit` passing; hardware drivers verified by source | `ISS-0023`, `ISS-0024`, `ISS-0027`, `ISS-0030`, `ISS-0039` |
| `tests/firmware-host/**` | Host-compiled firmware test suite (18 test files) | Coverage, test precision, Cargo pins | **Inspected (100%)** | All 18 test suites + clippy + rustfmt clean | `ISS-0039` |
| `tests/hardware-probe/**` | On-device USB+BT probe CLI | Exit codes, panic safety, cleanup guarantee | **Inspected (100%)** | Source inspection (no attached ESP32 hardware) | `ISS-0025`, `ISS-0036` |
| `UI/src-tauri/src/**`, `Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `.rustc_info.json` | Native Tauri v2 transport/auth/key bridge | Concurrency, leak/race analysis, mutex safety, IPC responsiveness, Windows UX, deps | **Inspected (100%)** | 21 passed, 0 failed, 1 ignored (`wifi_transport` loopback tests run unsandboxed); clippy & rustfmt clean | `ISS-0016`, `ISS-0017`, `ISS-0018`, `ISS-0026`, `ISS-0036`, `ISS-0038` |
| `UI/src/**` (92 files) | Pages, components, UI primitives, hooks, stores, protocol schemas, 9 module families | Correctness, concurrency, schema parity, performance, simplification, a11y, theming, prior `ISS-0001`–`0013` reconciliation | **Inspected (100%)** | 173/173 `bun test`, `tsc`, `vite build` pass | `ISS-0001`–`ISS-0013`, `ISS-0019`, `ISS-0020`, `ISS-0031`–`ISS-0037`, `ISS-0041` |
| `UI/tests/**` (5 files) & `UI/{package,tsconfig,vite,components}.*` | Frontend tests & build config | Coverage gaps, unused/overlapping deps, config warnings | **Inspected (100%)** | `bun test` & `bun run build` observed | `ISS-0008`, `ISS-0036` |
| Root (`justfile`, `pinora.toml`, `README.md`, `.github/workflows/ci.yml`, `.espConfig/esp_config.json`) | Build orchestration, CI, metadata, docs | Accuracy, drift, consistency | **Inspected (100%)** | `justfile` & CI cross-checked against actual code | `ISS-0040` |
| `docs/audits/**`, `audit/archive/**`, `test/runs/ui-audit-2026-11-05/**` | Historical audit records & evidence | Context review only (protected) | **Excluded (Protected)** | Preserved verbatim | — |
| `node_modules/`, `target/`, `UI/dist/`, `UI/src-tauri/gen/` | Third-party / generated outputs | Boundary only | **Generated / Excluded** | — | — |

## Coverage Limitations (Honest Disclosure)

- **No physical ESP32 hardware attached**: Real USB/Bluetooth SPP/Wi-Fi/I2C/SPI/RMT hardware interactions and `just hw-test` cannot be executed in this environment. Hardware-dependent firmware paths are verified via ESP-IDF compilation (`cargo +esp-1.93 check` once `ISS-0014` is fixed), static inspection, and host unit tests on pure logic.
- **No interactive Tauri WebView / screen-reader session**: Frontend fixes are verified via TypeScript, Vite production build, and automated Bun tests (including DOM/logic characterization tests added in MERIDIAN 3–5).
