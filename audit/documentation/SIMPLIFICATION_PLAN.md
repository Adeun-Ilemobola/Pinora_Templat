# Operation MERIDIAN — Simplification & Readability Plan

Ranked complexity, overengineering, duplication, and maintainability hotspots identified in MERIDIAN 0, using the V4 Simplification Decision Protocol.

---

## Hotspot 1: Duplicated Frontend Module Action State Machines & Missing Auth Gating (`ISS-0035`, `ISS-0003`, `ISS-0004`)
- **Current implementation**: `rangefinder/view.tsx:41-57`, `rfid/view.tsx:32-48`, `stepper/view.tsx:36-52`, and `lidar/view.tsx:100-127` each copy-paste `error`/`sending`/`sent`/`send()` state logic; `Led/view.tsx` and `servo/view.tsx` omit it completely and their stores (`Led/store.ts`, `servo/store.ts`) discard `IncomingCommand` promises. None of the 6 writable views check `DeviceAuth` read-only state. Additionally, `button`, `remote-receiver`, and `rfid` duplicate an identical 400 ms activity-flash `useEffect` + `setTimeout`, and 4 stores double-validate Zod schemas synchronously before `IncomingCommand`.
- **Why it is difficult to maintain**: Any change to command eligibility (like `ISS-0003`), error display (`ISS-0004`), or busy handling must be edited in 6 places, which already caused LED and Servo to drift behind newer modules.
- **Options**: (a) Leave unchanged; (b) Patch each view individually; (c) **Consolidate into two tiny, focused hooks (`useModuleCommand` + `useActivityFlash`) and a pure `canSendCommands` helper in `lib/auth.ts`, plus remove redundant inner `.parse()` calls in module stores.** Smallest viable option: **(c)**.
- **Proposed shape**: `canSendCommands(portStat, transportMode, deviceAuth)` returns `{ allowed: boolean; reason: string | null }`. `useModuleCommand()` returns `{ sending, error, run(action) }` with in-flight guard and auth check. Every writable view uses it; `Led`/`servo` stores return the `IncomingCommand` promise.
- **Benefits**: Eliminates ~120 lines of copy-paste state machines, guarantees uniform read-only/pending/error UX across all 6 writable module families, and makes write eligibility unit-testable in one place.
- **Risks**: Must keep Serial (USB) writable without requiring radio auth, and keep `Rediscover`/Stop semantics intact.
- **Phase & verification**: `MERIDIAN 4` — unit tests for `canSendCommands` across all transport/auth states + store promise-return tests + `bun test` + `tsc` + `vite build`.

## Hotspot 2: Tauri Transport Auth Dispatch Duplication & Coupled `AppState` (`ISS-0016`, `ISS-0017`, `ISS-0018`, `ISS-0026`, `ISS-0038`)
- **Current implementation**: `serial_transport.rs:275-293` and `wifi_transport.rs:402-425` copy-paste the exact 15-line `Outcome::{Reply, Status, Pairing}` dispatch loop while holding transport locks during IPC emits. `AppState` stores transient `name`/`rate` mutated right before `connect()` and formats `TransportError` with `{e:?}` Debug text. `commands.rs` wraps `AppHandle` in redundant `Arc<AppHandle>`. `line_classifier.rs` exposes single-use `event_name()`/`into_text()` wrappers. `auth_link.rs` defines its own `line_of()` bypassing `pinora_protocol::framing::encode_line`.
- **Why it is difficult to maintain**: Divergent error formatting, lock-ordering risk during Tauri IPC emits, and duplicated transport teardown/auth logic led directly to `ISS-0016`/`ISS-0017` disconnect bugs.
- **Options**: (a) Patch each transport separately; (b) **Extract a tiny `dispatch_outcomes` helper in `auth_link.rs`, pass `name`/`rate` directly into `AppState::connect`, implement `Display` on `TransportError`, use `encode_line`, and drop redundant `Arc<AppHandle>` & single-use wrappers.** Smallest viable option: **(b)**.
- **Benefits**: One auth-outcome path, no IPC emits under transport locks, cleaner signatures, shared 8 KiB framing enforcement, human-readable connection error messages.
- **Risks**: Preserve exact IPC command names/arg names (`C-06`) and event names/payloads (`C-07`).
- **Phase & verification**: `MERIDIAN 1` — new unit tests in `UI/src-tauri` for disconnect cleanup, late-connect cleanup, Wi-Fi write-error/replacement disconnect events, `encode_line` enforcement, and `device_keys` rollback.

## Hotspot 3: Firmware `TransportCore` Lock Overhead & Radio Transport Duplication (`ISS-0015`, `ISS-0022`, `ISS-0028`, `ISS-0029`)
- **Current implementation**: `manager.rs` wraps a 1-byte `Copy` `TransportType` in `Arc<TransportType>` and wraps an immutable `Option<Core>` in `Arc<Mutex<Option<Core>>>`, acquiring a mutex and cloning an `Arc` on every outbound message. `bluetooth.rs` copy-pastes disconnect reset 4 times (forgetting `session.reset()`/`write_pending`/`congested` in several) and does heap `to_vec()` + O(N²) `drain()` per 512 B chunk.
- **Why it is difficult to maintain**: Lock/Arc noise obscures actual ownership (immutable after `new()`), and duplicated disconnect blocks already drifted into incomplete state resets.
- **Options**: (a) Leave unchanged; (b) **Drop unnecessary `Arc`/`Mutex` in `TransportCore`, extract `reset_connection` + zero-copy `(Vec<u8>, usize)` frame cursor in `bluetooth.rs`, and reuse `auth_gate::peer_log` in `manager.rs`.** Smallest viable option: **(b)**.
- **Benefits**: Zero lock acquisition on outbound hot path, zero per-chunk heap allocation, O(1) chunk advance, one authoritative BT reset routine.
- **Risks**: Verify `spp.write(&mut slice)` safety and `cargo +esp-1.93 check` cleanliness.
- **Phase & verification**: `MERIDIAN 2` — host tests + `cargo +esp-1.93 check` + clippy `-D warnings`.

## Hotspot 4: Firmware Time Representation Split (`f64` vs `u64`) & `LoopStats` Stack Weight (`ISS-0028`)
- **Current implementation**: `timing.rs` returns `f64` from `now_us()`, `runtime/mod.rs` casts `now_us() as u64` 5 times per 1 ms tick, `tick_errors.rs` uses `f64` and re-implements `utilities::rate_limit::RateLimiter`, and `LoopStats` holds two `[u32; 200]` arrays (~1.7 KiB, doubled on `*self = Self::default()`) directly on the 8 KiB ESP32 main stack.
- **Why it is difficult to maintain**: Developers must track two incompatible microsecond types (`f64` vs `u64`) and two separate rate-limiting implementations; classic ESP32 emulates `f64` in software.
- **Options**: (a) Leave unchanged; (b) **Unify `now_us()` / `TimerState` / `TickErrorReporter` on `u64` microseconds (with `TickErrorReporter` delegating to `RateLimiter`), box `LoopStats` in `runtime::run()`, and reset `Histogram` in place.** Smallest viable option: **(b)**.
- **Benefits**: Eliminates ~5,000 soft-`f64` conversions/sec, removes duplicate rate-limiting logic, cuts ~1.7–3.4 KiB off main-task stack.
- **Risks**: Update `tests/firmware-host/tests/tick_errors.rs` to pass `u64` microseconds instead of `f64` (keeps identical behavioral assertions).
- **Phase & verification**: `MERIDIAN 2` — `tests/firmware-host` (debug + release) + `cargo +esp-1.93 check`.

## Hotspot 5: LiDAR `PlayGround` Redraw Thrash & Whole-Store Subscriptions (`ISS-0020`, `ISS-0034`)
- **Current implementation**: `lidar/view.tsx` re-draws 32,761 `fillRect` cells and tears down/recreates a `MutationObserver` on every pointer move, and `LidarControls` calls `useStore(lidar)` without a selector.
- **Why it is difficult to maintain**: Canvas rendering, theme observation, and pointer overlay logic are tangled in one 70-line `useEffect`, making bugs like `ISS-0020` hard to spot and causing severe pointer jank.
- **Options**: (a) Patch `resolveCellColor` only; (b) **Fix `resolveCellColor` precedence + 0 mm handling, cache the static grid + range heatmap onto an offscreen canvas rebuilt only when `ranges`/theme changes, separate the `MutationObserver` effect, and use granular Zustand selectors.** Smallest viable option: **(b)**.
- **Benefits**: Drops mousemove work from 32,761 `fillRect` + DOM observer churn to ~4 canvas ops; cleanly separates base layer from interactive overlays.
- **Risks**: Preserve exact pixel mapping (`canvasToCell`, `cellIndex`), dark/light theme updates, and ROI/hover/target colors.
- **Phase & verification**: `MERIDIAN 3` — new unit tests for `resolveCellColor` (0 mm, hover over range, ROI over range, hover with `roi === null`) + `bun test` + `tsc` + `vite build`.

## Hotspot 6: Dead Files, Unused Wrappers & Dependency Bloat (`ISS-0035`, `ISS-0036`, `ISS-0039`)
- **Current implementation**: 8 unused `*View` lookup wrappers in `UI/src/lib/Modules/*`, dead `tabs.tsx`, `utils.ts`, `BuildViewCache`, `pre-script.rhai`, unused `pins.rs`/`hardware/mod.rs`/`led.rs`/`lidar.rs` wrappers, committed `UI/src-tauri/.rustc_info.json`, unused `tauri-plugin-opener`, and overlapping UI icon/font/slider dependencies.
- **Why it is difficult to maintain**: Dead entry points mislead human developers about how views, pins, and plugins are wired; committed machine artifacts pollute git; unused/overlapping libraries bloat bundles (757 kB main JS chunk).
- **Options**: Verify zero dynamic/test references before deleting each candidate; keep anything referenced by `tests/firmware-host/` or wire contracts; check offline lockfile safety before editing `package.json` deps.
- **Phase & verification**: `MERIDIAN 2` (firmware), `MERIDIAN 4` (frontend dead code), `MERIDIAN 5` (repo hygiene & deps) — full build/test/clippy verification after each cleanup.
