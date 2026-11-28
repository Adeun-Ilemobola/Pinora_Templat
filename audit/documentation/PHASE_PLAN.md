# Operation MERIDIAN — Phased Remediation Roadmap

- **Operation**: `MERIDIAN-2026-11-28`
- **Execution Policy**: `AUTONOMOUS` (standing user authorization to audit, implement, and verify all in-scope phases `MERIDIAN 0`–`MERIDIAN 5` without routine phase-boundary stops; technical acceptance gates and high-risk boundaries remain mandatory).

## Phase Overview

| Phase | Title | Issues Assigned | Key Gate |
|---|---|---|---|
| **MERIDIAN 0** (`Phase 0`) | Full-Codebase Audit, Baselines & Roadmap | All identified (`ISS-0001`–`ISS-0041`; `ISS-0009` verified) | Complete documentation & baseline suite |
| **MERIDIAN 1** (`Phase 1`) | Firmware Build Restoration, Protocol Optimization & Tauri Backend Reliability | `ISS-0014`, `ISS-0016`, `ISS-0017`, `ISS-0018`, `ISS-0025`, `ISS-0026`, `ISS-0027`, `ISS-0038` | `cargo +esp-1.93 check`, `protocol` tests/clippy, `UI/src-tauri` tests/clippy, `hardware-probe` check |
| **MERIDIAN 2** (`Phase 2`: 2A, 2B, 2C) | ESP32 Firmware Concurrency, Runtime Efficiency & Module Hardening | `ISS-0015`, `ISS-0021`, `ISS-0022`, `ISS-0023`, `ISS-0024`, `ISS-0028`, `ISS-0029`, `ISS-0030`, `ISS-0039` | `tests/firmware-host` (debug + release + clippy), `cargo +esp-1.93 check`, `cargo fmt --check` |
| **MERIDIAN 3** (`Phase 3`) | Frontend Transport Concurrency, Schema Parity, Control Correctness & LiDAR Performance | `ISS-0019`, `ISS-0020`, `ISS-0031`, `ISS-0032`, `ISS-0033`, `ISS-0034` | `bun test` (with new regressions), `tsc`, `vite build` |
| **MERIDIAN 4** (`Phase 4`) | Frontend Simplification, Unified Module Actions, Accessibility & Remaining UI Fixes | `ISS-0001`, `ISS-0002`, `ISS-0003`, `ISS-0004`, `ISS-0005`, `ISS-0006`, `ISS-0007`, `ISS-0010`, `ISS-0011`, `ISS-0012`, `ISS-0013`, `ISS-0035`, `ISS-0037` | `bun test` (with auth-gating/log/UI tests), `tsc`, `vite build` |
| **MERIDIAN 5** (`Phase 5`) | Repo Hygiene, Dependencies, Expanded Tests, Docs Sync & Independent Re-Audit | `ISS-0008`, `ISS-0036`, `ISS-0040`, `ISS-0041` + full verification | All Rust/Bun/ESP32 checks green, independent diff re-audit, reconciled records |

---

## MERIDIAN 1 (`Phase 1`) — Firmware Build Restoration, Protocol Optimization & Tauri Backend Reliability

- **Objective**: Restore broken ESP32 build configuration immediately, optimize and harden `protocol/`, fix all Tauri backend transport/concurrency/abort defects, and harden `tests/hardware-probe`.
- **Issues**: `ISS-0014`, `ISS-0016`, `ISS-0017`, `ISS-0018`, `ISS-0025`, `ISS-0026`, `ISS-0027`, `ISS-0038`.
- **Exclusions**: No wire-format breaking changes (golden fixture `protocol/tests/golden/wire_format.txt` must remain byte-for-byte compatible); no `tauri.conf.json` identifier change.
- **Ordered Tasks**:
  1. Restore `Firmware_Templates/.cargo/config.toml` from `f596941~1` (`ISS-0014`) and verify `cargo +esp-1.93 check`.
  2. Update `protocol/` (`framing.rs` buffer reuse, `auth.rs` `chunks_exact(2)` + `SignedCommand`-first parse, `auth/session.rs` reject signed auth commands) and update `Firmware_Templates/Cargo.toml` `rust-version` (`ISS-0027`).
  3. Harden `UI/src-tauri/src/{auth_link,device_keys,line_classifier,bluetooth_ports,serial_transport,wifi_transport,commands}.rs` (`ISS-0016`, `ISS-0017`, `ISS-0018`, `ISS-0026`, `ISS-0038`), keeping IPC contracts C-06/C-07 intact.
  4. Fix `tests/hardware-probe/src/main.rs` CLI parsing, non-zero exit codes, and guaranteed `ClearKey` cleanup (`ISS-0025`).
  5. Add targeted Rust unit tests for `serial_transport` disconnect/late-error cleanup, `wifi_transport` write-error/replacement disconnect & `stop()` race, `auth_link` `encode_line` limit, `device_keys` save-failure rollback, and `protocol` signed auth rejection.
- **Validation**: `cargo +stable test --all-features` & `--no-default-features` & `clippy` in `protocol/`; `cargo +stable test --locked` (including `wifi_transport::tests`) & `clippy` in `UI/src-tauri/`; `cargo +stable check` in `tests/hardware-probe/`; `cargo +esp-1.93 check` in `Firmware_Templates/`; `cargo +stable fmt --check`.
- **Rollback**: Revert per-crate changes via `git checkout -- <path>`.

## MERIDIAN 2 (`Phase 2`) — ESP32 Firmware Concurrency, Runtime Efficiency & Module Hardening

Split into 3 cohesive, independently verifiable sub-phases:

### MERIDIAN 2A (`Phase 2A`) — Firmware Transport Deadlock Prevention, Bounding & Chunking
- **Issues**: `ISS-0015`, `ISS-0021`, `ISS-0022`, `ISS-0029`.
- **Tasks**:
  1. Replace blocking `incoming.send()` with `try_send()` + drop/error reporting in `bluetooth.rs` and `wifi.rs`; bound `wifi.rs` `replies` channel (32) and Serial `console_commands` channel (128).
  2. Prioritize/protect `Auth`/`System`/`Registration` in `bluetooth.rs` `enqueue()`, replace per-chunk `Vec` + `drain()` with `(Vec<u8>, usize)` cursor + byte budget, and extract `reset_connection()`.
  3. Enforce overall 3 s deadline in `wifi.rs` `authenticate()`, sync `self.current` in `KeyStore::provision()`, use 8 KiB named thread in `TransportCore::build_sender()`, and use `encode_line` in `serial::send()`.

### MERIDIAN 2B (`Phase 2B`) — Firmware Main-Loop Runtime & Hot-Path Simplification
- **Issues**: `ISS-0028`.
- **Tasks**:
  1. Unify `timing.rs` (`now_us() -> u64`, `TimerState` on `u64` µs), `runtime/mod.rs`, and `runtime/tick_errors.rs` (delegating to `utilities::rate_limit::RateLimiter`) to eliminate soft-`f64` hot-path conversions.
  2. Box `LoopStats` in `runtime::run()` and reset `Histogram` in place (`counts.fill(0)`).
  3. Cap commands handled during `Wait::Block` (or document/align `plan_wait` cleanly without breaking `schedule.rs` tests).
  4. Simplify `TransportCore` in `manager.rs` to drop unnecessary `Arc<TransportType>` and `Mutex<Option<Core>>`, reusing `auth_gate::peer_log`.

### MERIDIAN 2C (`Phase 2C`) — Firmware Module Correctness & Cleanup
- **Issues**: `ISS-0023`, `ISS-0024`, `ISS-0030`, `ISS-0039`.
- **Tasks**:
  1. Fix `Lidar` (`Rangefinder::stop_ranging` called on `end_scan`, idle `StopScan` preserves `last_scan_secs`, detect `child_mut` servo moves in `tick`, worst-case initial slew when `!commanded()`, reuse `point_map` capacity, remove redundant `now_us()` and `get_id()`).
  2. Fix `ServoPosition` saturating math & config normalization, `StepperMotor` remove `timer.reset()` after `timer.ready()` & safe `sequence_index` + move initial emit to `first_emit()`, `Rangefinder` `set_inter_measurement_period_ms` + deduplicate I2C errors, `RemoteReceiverButton` propagate non-timeout RMT errors.
  3. Fix `Rfid` (`stop_crypto1()` on all paths, abort `read_card` on auth failure, replace `println!` with `log::error!`, remove dead `write_chunk`), `MpuDevice` (O(1) running-sum bias, skip I2C when `Off`, rate-limit errors via `TickErrorReporter`, move `Mode` to `first_emit()`), and `JoyStick`/`ButtonModule` (`parent_id` support & zero-return hysteresis).
  4. Remove `pre-script.rhai`, clean dead wrappers/comments in `pins.rs`, `hardware/mod.rs`, `led.rs`, `runtime/mod.rs`, `transport/mod.rs`, `button.rs`, `imu/types.rs`, `rfid_record.rs` (use `to_hex`), `stepper.rs` (`Manual`), `nec.rs` (`chunks_exact(2)`), and deduplicate `board/mod.rs` LED setup (preserving `p.pins.gpioN` in `main.rs` for `pin_map` test!).
- **Parent Gate**: `tests/firmware-host` (`cargo test --locked`, `cargo test --locked --release`, `clippy -D warnings`), `cargo +esp-1.93 check`, `cargo +stable fmt --check`.

## MERIDIAN 3 (`Phase 3`) — Frontend Transport Concurrency, Schema Parity, Control Correctness & LiDAR Performance

- **Issues**: `ISS-0019`, `ISS-0020`, `ISS-0031`, `ISS-0032`, `ISS-0033`, `ISS-0034`.
- **Tasks**:
  1. Fix `UI/src/lib/store/transport.ts` listener lifecycle (idempotent/in-flight deduplication, partial-failure teardown, cleanup on Serial `Connect` error & unexpected disconnect, `Promise.allSettled` in `Disconnect`).
  2. Fix `UI/src/components/TransportForm.tsx` mount/refresh request sequencing, unmount guard, and error separation.
  3. Fix `UI/src/lib/Modules/lidar/geometry.ts` `resolveCellColor` (0 mm, hover > ROI > range > empty, hover independent of `roi`) and optimize `lidar/view.tsx` `PlayGround` (offscreen cached range/grid canvas, separated `MutationObserver`, granular Zustand selectors).
  4. Align Zod schemas across `UI/src/lib/Modules/*/schema.ts` and `UI/src/lib/protocol/*.ts` with Rust integer ranges/strictness and separate incoming wire `Point` from outgoing command `PivotPoint`.
  5. Fix interactive defects in `lidar/view.tsx` (coalesce/commit slider drag, string ROI drafts, preserve `anchor`), `servo/view.tsx` (`"Not reported°"`), `Led/view.tsx` (drag ref), `DeviceSecurityCard.tsx` (busy state), `StepperDial.tsx` (`hasPointerCapture`, single `Escape` cancel), `LogViewer.tsx` (deferred `revokeObjectURL`), `logs.ts` (string field guards), and `registry.ts` (ignore empty `lool_up_id` duplicates & clean stale lookup on kind change).
  6. Add unit tests for `transport.ts` listener concurrency/failure, `resolveCellColor`, schema integer bounds, and `logs.ts`/`registry.ts` edge cases.
- **Validation**: `cd UI; bun test && bun run build`.

## MERIDIAN 4 (`Phase 4`) — Frontend Simplification, Unified Module Actions, Accessibility & Remaining UI Fixes

- **Issues**: `ISS-0001`, `ISS-0002`, `ISS-0003`, `ISS-0004`, `ISS-0005`, `ISS-0006`, `ISS-0007`, `ISS-0010`, `ISS-0011`, `ISS-0012`, `ISS-0013`, `ISS-0035`, `ISS-0037`.
- **Tasks**:
  1. Add `canSendCommands` in `UI/src/lib/auth.ts`, `useModuleCommand` hook, and `useActivityFlash` hook (`UI/src/hooks/`).
  2. Update `Led/store.ts` & `servo/store.ts` to return command promises; remove redundant inner `.parse()` in `rangefinder`/`rfid`/`stepper`/`lidar` stores; adopt `useModuleCommand` across all 6 writable views (`ISS-0003`, `ISS-0004`, `ISS-0035`) and `useActivityFlash` across `button`/`remote-receiver`/`rfid`.
  3. Remove unused `*View` lookup wrappers (keeping `LidarView` used by `LidarPage`), dead `components/ui/tabs.tsx`, `lib/utils.ts`, and `BuildViewCache` (`ISS-0035`).
  4. Fix `LogViewer` stable per-message receipt IDs across rollover (`ISS-0006`), `LidarPage`/`lidar/view.tsx` partial-registration fallback (`ISS-0005`) and `"Idle"` display label for `"Idol"` (`ISS-0007`), `ModuleCard` display of `look_up_id` (`ISS-0011`), `Slider` thumb accessible label (`ISS-0012`), `ThemeProvider` `matchMedia` listener + `resolvedTheme` (`ISS-0010`), `Sidebar` cookie restore (`ISS-0013`), nested `<main>` & heading hierarchy (`ISS-0037`), composed surface contrast (`ISS-0001`), and `Esp32StatsCard` height (`ISS-0002`, preserving existing visual layout without redesign).
- **Validation**: `cd UI; bun test && bun run build`.

## MERIDIAN 5 (`Phase 5`) — Repo Hygiene, Dependencies, Expanded Tests, Docs Sync & Independent Re-Audit

- **Issues**: `ISS-0008`, `ISS-0036`, `ISS-0040`, `ISS-0041` + final re-audit of all changes.
- **Tasks**:
  1. Remove committed `UI/src-tauri/.rustc_info.json` and ignore it; remove unused `tauri-plugin-opener` from Tauri Cargo/lib/capabilities; fix `vite.config.ts` `import.meta.dirname`; add `tests` type-checking; migrate the 5 Phosphor icons in `select`/`sheet`/`sidebar` to `lucide-react` and clean unused dependencies safely (preserving working lockfiles); align `tests/hardware-probe/Cargo.toml` version to `0.8.0-alpha` (`ISS-0036`).
  2. Apply minor protocol & frontend polish (`ISS-0041`).
  3. Add comprehensive automated tests covering auth write-gating, log rollover identity, LiDAR geometry/partial registration, transport listener lifecycle, and component logic (`ISS-0008`).
  4. Synchronize `README.md`, `Firmware_Templates/BLUETOOTH_TRANSPORT.md`, `WIFI_TRANSPORT.md`, `board/disabled_wiring.rs`, and module doc comments (`ISS-0040`).
  5. Conduct independent re-audit of `git diff`, run full validation matrix across all crates & UI, reconcile all 41 issue records, update `CLEANUP_LOG.md`, `REPAIR_EVIDENCE.md`, `TEST_REPORT.md`, `HANDOFF.md`, and `audit/README.md`.
