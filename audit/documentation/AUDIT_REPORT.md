# Operation MERIDIAN — Comprehensive Codebase Audit Report

- **Operation ID**: `MERIDIAN-2026-11-28`
- **Audit date**: `2026-11-28`
- **Baseline revision**: `f596941c62b4e776762185a18a2d552f1b7f154a` (`feat/lidar-image-x-stride`, clean tree)
- **Product version**: `0.8.0-alpha`
- **Scope**: Entire repository (`protocol/`, `Firmware_Templates/`, `tests/`, `UI/src-tauri/`, `UI/src/`, `UI/tests/`, root build/CI configs and docs).

## Executive Assessment

Pinora is a well-structured embedded-to-desktop control stack with strong engineering discipline established by prior modernization rounds: golden wire-format fixtures, constant-time HMAC-SHA256 authentication, bounded line framing, hardware-free firmware host tests, and clean Zustand store slicing.

However, a full-repository line-by-line audit across all 200+ first-party files surfaced **28 new substantive issues (`ISS-0014`–`ISS-0041`)** alongside **12 still-open issues from the prior UI audit (`ISS-0001`–`ISS-0013`, with `ISS-0009` verified fixed in `f596941`)**. The highest-impact risks fall into five themes:

1. **Broken Firmware Build (`ISS-0014`, Critical)**: Commit `f596941` ("refactor: update sidebar styles") accidentally deleted `Firmware_Templates/.cargo/config.toml`. Running `cargo +esp-1.93 check` immediately fails with exit code 101 (`Too long output directory` + missing `xtensa-esp32-espidf` target/linker/build-std/MCU config).
2. **Transport Concurrency, Deadlocks & Disconnect State Bugs (`ISS-0015`, `ISS-0016`, `ISS-0017`, `ISS-0018`, `ISS-0019`, `ISS-0021`, `ISS-0022`)**:
   - ESP32 radio transports (`bluetooth.rs`, `wifi.rs`) perform blocking `incoming.send()` while `rediscover()`/`emit_reliable()` blocks outbound, creating a classic AB-BA deadlock cycle; `wifi.rs` `replies` and Serial `console_commands` channels are unbounded; Bluetooth `enqueue()` drops `Auth`/`System`/`Registration` under telemetry load; Wi-Fi `authenticate()` applies its 3 s timeout per byte (~54 s stall); `TransportCore::build_sender` uses a 4 KiB default stack; `KeyStore::provision()` can return an existing NVS key without syncing `self.current`.
   - Tauri backend (`serial_transport.rs`, `wifi_transport.rs`, `commands.rs`, `bluetooth_ports.rs`): unexpected COM disconnects leave `AppState::link` populated (blocking Wi-Fi fallback and holding the Windows COM handle); late `connect()` failures leak the reader thread; Wi-Fi `send()` write errors and `serve_peer` replacement failures suppress `"wifiConnection": "Disconnected"` / stick `connected = true`; `stop()` and `serve_peer()` have a TOCTOU race; `send_data` calls `.unwrap()` on `AppState` mutex (aborting the app on poison); `stop_wifi_listener` blocks the main thread on `thread.join()`; `powershell.exe` spawns without `CREATE_NO_WINDOW`.
   - Frontend (`store/transport.ts`): Serial `Connect` error leaks 6 Tauri listeners; `React.StrictMode` / concurrent `RefreshWifiStatus` registers duplicate listeners; partial `listen()` errors leak handles; `Disconnect` aborts `stop_wifi_listener` if `stop_port` throws.
3. **Hardware Module & Control Correctness (`ISS-0020`, `ISS-0023`, `ISS-0024`, `ISS-0030`, `ISS-0032`, `ISS-0033`)**:
   - `Lidar` never stops VL53L1X ranging on `end_scan`/`abort_scan`, corrupts `last_scan_secs` on idle `StopScan`, misses `child_mut` servo moves for `reading_usable_from_us`, and underestimates first-scan servo slew.
   - Inactive firmware modules (`rfid.rs`, `imu/mpu.rs`, `joystick.rs`/`button.rs`, `servo_position.rs`, `stepper.rs`, `rangefinder.rs`, `remote_receiver.rs`) carry concrete defects (missing `stop_crypto1()`, 47-block auth-failure log flood & data shift, 1,000 SysLogs/s I2C flood & 4.8 KiB permanent heap leak, `i32` overflow in `ServoPosition`, `timer.reset()` halving stepper speed, missing `inter_measurement_period_ms`, swallowed RMT errors).
   - Frontend `resolveCellColor` drops 0 mm readings, inverts hover/ROI vs range precedence (contradicting both comment and legend), and hides hover when `roi === null`; Zod schemas allow floats/negatives where Rust expects `u32`/`i32`/`u16` while rejecting out-of-range incoming LiDAR points; Servo displays `"Not reported°"`; LED draft is clobbered during drag; LiDAR slider drops final angle & numeric ROI inputs drop `"-"`.
4. **Hot-Path Performance & Embedded Efficiency (`ISS-0027`, `ISS-0028`, `ISS-0029`, `ISS-0034`)**:
   - `LineFramer::push` reallocates from capacity 0 (`mem::take`) on every line; `parse_command_line` parses every authenticated `SignedCommand` twice.
   - ESP32 main loop performs 5,000 soft-`f64` conversions/sec on classic Xtensa LX6, allocates 1.7–3.4 KiB `LoopStats` on the 8 KiB main stack, locks an unnecessary `Mutex<Option<Core>>` per message, and Bluetooth chunking allocates a `Vec` + O(N²) `drain()` per chunk.
   - Frontend LiDAR `PlayGround` runs 32,761 `fillRect` calls + recreates a `MutationObserver` on every `mousemove`, and `LidarControls` re-renders the entire page on every chunk.
5. **Readability, Simplification, UX & Repo Hygiene (`ISS-0001`–`ISS-0013`, `ISS-0035`, `ISS-0036`, `ISS-0037`, `ISS-0038`, `ISS-0039`, `ISS-0040`, `ISS-0041`)**:
   - Repeated module command-sending state machines across 4 views (and missing in LED/Servo), repeated 400 ms activity flash effects across 3 views, double Zod validation in 4 stores, 8 unused `*View` wrappers, dead `tabs.tsx` / `utils.ts` / `BuildViewCache` / `pre-script.rhai`, committed `UI/src-tauri/.rustc_info.json`, 6 unused frontend npm deps + redundant Phosphor/Radix libs + unused `tauri-plugin-opener`, nested `<main>` landmarks, stale docs contradicting active LiDAR wiring, and missing UI/auth-gating behavior tests.

## Baseline Verification Summary (Phase 0)

| Suite / Check | Command | Baseline Result | Classification |
|---|---|---|---|
| Rustfmt (4 crates) | `cargo +stable fmt --check` | 4/4 passed (exit 0) | Observed |
| Protocol tests (`--all-features`) | `cd protocol; cargo +stable test --all-features` | 31 passed, 0 failed | Observed |
| Protocol tests (default features) | `cd protocol; cargo +stable test` | 13 passed, 0 failed | Observed |
| Protocol clippy (`-D warnings`) | `cd protocol; cargo +stable clippy --all-targets --all-features -- -D warnings` | Passed (exit 0) | Observed |
| Firmware host tests (debug) | `cd tests/firmware-host; cargo +stable test --locked` | Passed (exit 0, all 18 test binaries) | Observed |
| Firmware host clippy (`-D warnings`) | `cd tests/firmware-host; cargo +stable clippy --locked --all-targets -- -D warnings` | Passed (exit 0) | Observed |
| ESP32 firmware check | `cd Firmware_Templates; cargo +esp-1.93 check` | **FAILED (exit 101)** — missing `.cargo/config.toml` (`ISS-0014`) | Reproduced |
| Frontend tests | `cd UI; bun test` | 173 passed, 0 failed (5 files) | Observed |
| Frontend typecheck + build | `cd UI; bun run build` | Passed (exit 0; 2 Vite warnings: `__dirname`, 757.39 kB chunk) | Observed |
| Tauri unit tests (sandbox) | `cd UI/src-tauri; cargo +stable test --locked` | 16 passed, 5 failed (sandbox blocks loopback TCP), 1 ignored | Observed (env limit) |
| Tauri Wi-Fi socket tests (unsandboxed) | `cargo +stable test --manifest-path UI/src-tauri/Cargo.toml --locked wifi_transport::tests` | 5 passed, 0 failed (total 21 passed, 0 failed, 1 ignored) | Observed |
| Tauri clippy (`-D warnings`) | `cd UI/src-tauri; cargo +stable clippy --locked --all-targets -- -D warnings` | Passed (exit 0) | Observed |

## Non-Actionable Observations (Tracked Without Inflating Defect Counts)

- `UI/src-tauri/tauri.conf.json` retains `"identifier": "com.owner.ui"` — intentionally NOT changed automatically because altering `identifier` changes Tauri's `app_data_dir()` and would orphan existing users' `device-keys.json` paired keys unless accompanied by a migration.
- `Firmware_Templates/src/board/mod.rs` actively boots `Lidar` (enabled intentionally in `d5290a9` on `feat/lidar-image-x-stride`); preserved as user work while updating contradicting documentation (`ISS-0040`).
- Wire-format spellings (`lool_up_id`, `manuel_id`, `Ckick`, `Idol`, `RangPoint`, `distant`) remain frozen at the wire boundary per compatibility contract C-01; UI copy fixes use display labels (`ISS-0007`) without altering JSON keys/values.
- `Firmware_Templates/Cargo.toml` keeps `embassy-time` / `esp-idf-svc` features untouched unless full ESP-IDF linking is verified cleanly without breaking `Firmware_Templates/Cargo.lock`.
- `UI/src/lib/Modules/Led/` directory casing and `Modulefront.ts`/`IncomingCommand.ts` file names are preserved to avoid unnecessary cross-file import churn and Windows git case-sensitivity pitfalls unless justified.
