# Issue Register — Operation MERIDIAN

## Active operation POLISH (ISS-0047–ISS-0057)

POLISH subtotal **11 Verified** (1 High, 7 Medium, 3 Low). Across recorded operations there are **57** issues (55 Verified, 1 Partially Fixed, 1 Open). ISS-0046 continues to cover the physical ESP32 bench and legacy Cargo cache limitation.

| ID | Severity | Type / Category | Confidence | Phase | Status | Summary |
|---|---|---|---|---|---|---|
| [ISS-0047](../issues/medium/ISS-0047.md) | Medium | Defect / workflow | High | POLISH 1 | Verified | Native root workflow, separate safe build path and explicit legacy recipes |
| [ISS-0048](../issues/medium/ISS-0048.md) | Medium | Improvement / visual | High | POLISH 2 | Verified | Responsive native layout, palette keyboard focus, and square scan viewport |
| [ISS-0049](../issues/high/ISS-0049.md) | High | Defect / session lifetime | High | POLISH 3 | Verified | Generation-bound transport operations and Wi-Fi peer isolation |
| [ISS-0050](../issues/medium/ISS-0050.md) | Medium | Defect / state synchronization | High | POLISH 3 | Verified | Dashboard connection drafts follow updated defaults until edited |
| [ISS-0051](../issues/medium/ISS-0051.md) | Medium | Defect / export reliability | High | POLISH 3 | Verified | Background export retains snapshots and creates files without overwriting |
| [ISS-0052](../issues/low/ISS-0052.md) | Low | Defect / bounded view state | High | POLISH 4 | Verified | Evicted rows can no longer accumulate expansion state |
| [ISS-0053](../issues/medium/ISS-0053.md) | Medium | Defect / startup verification | High | POLISH 4 | Verified | Native success status requires a created window |
| [ISS-0054](../issues/medium/ISS-0054.md) | Medium | Defect / transport discovery | High | POLISH 4 | Verified | USB and SPP inventory reports and loading state agree |
| [ISS-0055](../issues/medium/ISS-0055.md) | Medium | Defect / transport identification | High | POLISH 5 | Verified | USB discovery and open require OS-identified USB serial |
| [ISS-0056](../issues/low/ISS-0056.md) | Low | Defect / CI lint gate | High | POLISH 5 | Verified | Removed a redundant Copy clone from the firmware-host test |
| [ISS-0057](../issues/low/ISS-0057.md) | Low | Defect / visual layout | High | POLISH 5 | Verified | The icon rail omits the expanded connection card |

## Historical MERIDIAN record

**Status Legend**: `Verified` (implemented and verified by automated checks/inspection), `Partially Fixed` (all offline-safe portions fixed & verified; online-only follow-up explicitly documented).

Total issues: **41** (`ISS-0001`–`ISS-0041`) — **40 Verified**, **1 Partially Fixed (`ISS-0036`)**, **0 Open**.

| ID | Severity | Area | Phase | Status | Summary of Resolution |
|---|---|---|---|---|---|
| [ISS-0001](../issues/medium/ISS-0001.md) | Medium | UI Contrast | MERIDIAN 3–4 | **Verified** | Improved light-theme amber/emerald tones in `DeviceSecurityCard`, raised `SidebarGroupLabel` to `/90`, switched `SidebarFooter` to `bg-card`. |
| [ISS-0002](../issues/medium/ISS-0002.md) | Medium | UI Layout | MERIDIAN 3 | **Verified** | Removed forced `min-h-72` on `Esp32StatsCard`. |
| [ISS-0003](../issues/medium/ISS-0003.md) | Medium | UI Auth UX | MERIDIAN 3–4 | **Verified** | Added `canSendCommands` (`auth.ts`) and `useModuleCommand` hook; adopted across LED, Servo, Rangefinder, RFID, Stepper, and LiDAR views + unit tested. |
| [ISS-0004](../issues/medium/ISS-0004.md) | Medium | UI Errors | MERIDIAN 4 | **Verified** | `Led`/`Servo` stores return `IncomingCommand` Promises; views surface local errors via `useModuleCommand` + unit tested. |
| [ISS-0005](../issues/medium/ISS-0005.md) | Medium | UI LiDAR | MERIDIAN 3 | **Verified** | String draft ROI/step inputs, preserved `anchor` on release, `"Idle"` label for wire `"Idol"`. |
| [ISS-0006](../issues/medium/ISS-0006.md) | Medium | UI Logs | MERIDIAN 3 | **Verified** | Monotonic `getLogReceiptId` keys stable across 5,000-entry rollover, 1 s deferred `URL.revokeObjectURL`, default-filter short-circuit + tested. |
| [ISS-0007](../issues/low/ISS-0007.md) | Low | UI LiDAR | MERIDIAN 3 | **Verified** | Added `PartialLidarNotice` fallback in `LidarPage.tsx` when parent LiDAR lacks complete child stores. |
| [ISS-0008](../issues/medium/ISS-0008.md) | Medium | Testing | MERIDIAN 1–5 | **Verified** | Added 33 new automated regression tests across `protocol`, `firmware-host`, `UI/src-tauri`, and `UI/tests` (391 total passing). |
| [ISS-0009](../issues/low/ISS-0009.md) | Low | UI A11y | Pre-MERIDIAN | **Verified** | Already fixed in baseline `f596941`. |
| [ISS-0010](../issues/low/ISS-0010.md) | Low | UI Theme | MERIDIAN 4 | **Verified** | `ThemeProvider` listens to OS `matchMedia` changes, exposes `resolvedTheme`, guards `localStorage`, and toggles on first click. |
| [ISS-0011](../issues/medium/ISS-0011.md) | Medium | UI Clarity | MERIDIAN 4 | **Verified** | `ModuleCard` accepts optional `name` (`${type} · ${name}`) and all 8 Dashboard module views pass `lookUpId`. |
| [ISS-0012](../issues/medium/ISS-0012.md) | Medium | UI A11y | MERIDIAN 4 | **Verified** | `Slider` forwards `thumbLabel`/`aria-label` to `SliderPrimitive.Thumb`; LED views supply unique labels. |
| [ISS-0013](../issues/low/ISS-0013.md) | Low | UI Shell | MERIDIAN 4 | **Verified** | `SidebarProvider` restores initial state from `sidebar_state` cookie. |
| [ISS-0014](../issues/critical/ISS-0014.md) | Critical | Firmware Build | MERIDIAN 1 | **Verified** | Restored `Firmware_Templates/.cargo/config.toml` from `f596941~1`; `cargo +esp-1.93 check --frozen` passes with 0 warnings. |
| [ISS-0015](../issues/critical/ISS-0015.md) | Critical | Firmware BT | MERIDIAN 2A | **Verified** | Non-blocking `try_send`, `PendingQueue` (128 frames / 32 KiB cap, zero-copy offset chunking, critical-frame eviction), unified `reset_connection`. |
| [ISS-0016](../issues/high/ISS-0016.md) | High | Tauri Serial | MERIDIAN 1 | **Verified** | Opened ports/joined readers outside lock, generation-tagged `LinkSlot`, pre-spawn nonce & rollback, POSIX `Ok(0)` sleep, `Drop for AppState` + 2 tests. |
| [ISS-0017](../issues/high/ISS-0017.md) | High | Tauri Wi-Fi | MERIDIAN 1 | **Verified** | Fixed `"Disconnected"` on write error, `PendingGuard`, re-checked `running` under lock, pre-eviction nonce, `EINTR` retry + 2 loopback tests. |
| [ISS-0018](../issues/high/ISS-0018.md) | High | Tauri IPC/Keys | MERIDIAN 1 | **Verified** | Removed `send_data` `.unwrap()`, async `stop_wifi_listener`, `Display` errors, `encode_line` limit, `device_keys` rollback/lowercase/0o600 + 2 tests. |
| [ISS-0019](../issues/high/ISS-0019.md) | High | UI Transport | MERIDIAN 3 | **Verified** | Idempotent `InitializeListeners` + epoch teardown, partial `listen()` cleanup, Serial `Connect` cleanup, `Promise.allSettled` in `Disconnect` + 3 tests. |
| [ISS-0020](../issues/high/ISS-0020.md) | High | UI LiDAR | MERIDIAN 3 | **Verified** | Fixed `resolveCellColor` (`hovered` → `roi` → `distance !== undefined` → `normal`) + 7 tests in `lidar-geometry.test.ts`. |
| [ISS-0021](../issues/high/ISS-0021.md) | High | Firmware Wi-Fi | MERIDIAN 2A | **Verified** | Overall 3 s `Instant` auth deadline, bounded `sync_channel(32)` for `replies`, non-blocking `try_send`. |
| [ISS-0022](../issues/high/ISS-0022.md) | High | Firmware Auth | MERIDIAN 2A | **Verified** | Synced `self.current` in `DeviceKeyStore::provision()` when returning an existing NVS key; documented RNG constraint. |
| [ISS-0023](../issues/high/ISS-0023.md) | High | Firmware Actuators | MERIDIAN 2C | **Verified** | Normalized inverted bounds & saturating math in `ServoPosition` (+2 tests); `inter_measurement_period_ms` + `stop_ranging` in `Rangefinder` & `Lidar::end_scan`. |
| [ISS-0024](../issues/high/ISS-0024.md) | High | Firmware Modules | MERIDIAN 2C | **Verified** | Stepper timer/rename/`% 8`/first_emit, RemoteReceiver RMT error propagation, RFID `stop_crypto1`/`log::error!`, IMU O(1) running sums & `Off` guard. |
| [ISS-0025](../issues/high/ISS-0025.md) | High | Hardware Probe | MERIDIAN 1 | **Verified** | Safe CLI parsing, non-zero exit code on failure, `Duration` guard, `EINTR` handling, guaranteed non-panicking `ClearKey` cleanup. |
| [ISS-0026](../issues/medium/ISS-0026.md) | Medium | Tauri BT Ports | MERIDIAN 1 | **Verified** | `CREATE_NO_WINDOW`, post-fetch TTL timestamp (`get_or_fetch_with_clock`), proper `#[cfg]` gating. |
| [ISS-0027](../issues/medium/ISS-0027.md) | Medium | Protocol | MERIDIAN 1 | **Verified** | Framer capacity reuse, signed-first parse, reject signed handshake (+1 test), `u32::MAX` overflow → `Failed`, MSRV `1.88`. |
| [ISS-0028](../issues/medium/ISS-0028.md) | Medium | Firmware Runtime | MERIDIAN 2B | **Verified** | Integer `u64` µs timing, `TickErrorReporter` → `RateLimiter`, boxed `LoopStats` + `reset()`, bounded `Wait::Block`. |
| [ISS-0029](../issues/medium/ISS-0029.md) | Medium | Firmware Transport | MERIDIAN 2A | **Verified** | Named 8 KiB sender thread returning `Result`, bounded Serial console channel, `encode_line` in `serial.rs`, removed redundant `Arc`/`Mutex`. |
| [ISS-0030](../issues/medium/ISS-0030.md) | Medium | Firmware Modules | MERIDIAN 2C | **Verified** | LiDAR `child_mut` tracking + `MAX_STEP` slew + pre-allocated `point_map`, `ButtonModule` `parent_id`, `JoyStick` zero-return hysteresis. |
| [ISS-0031](../issues/medium/ISS-0031.md) | Medium | UI TransportForm | MERIDIAN 3 | **Verified** | Mounted ref + sequence counter for `refresh()`, separate `refreshError`/`actionError` shown alongside `portError`. |
| [ISS-0032](../issues/medium/ISS-0032.md) | Medium | UI Schemas | MERIDIAN 3 | **Verified** | Integer bounds (`u16`/`u32`/`i32`), `WirePointSchema` vs `PointSchema`, `z.strictObject`, removed dead schemas + tests. |
| [ISS-0033](../issues/medium/ISS-0033.md) | Medium | UI Edge Bugs | MERIDIAN 3–4 | **Verified** | Fixed `logs.ts` non-string guards, `registry.ts` empty lookup/stale alias, `DeviceSecurityCard` busy lock, `StepperDial` pointer capture/Escape, `Led` drag ref, `Servo` `"Not reported°"`, `Esp32StatsCard` warning text. |
| [ISS-0034](../issues/medium/ISS-0034.md) | Medium | UI LiDAR Perf | MERIDIAN 3 | **Verified** | Offscreen base/range canvas, separated `MutationObserver`, granular Zustand selectors, coalesced slider angle queue. |
| [ISS-0035](../issues/medium/ISS-0035.md) | Medium | UI Simplification | MERIDIAN 4 | **Verified** | Extracted `useModuleCommand` & `useActivityFlash`, deleted 8 unused `*View` wrappers, `tabs.tsx`, `lib/utils.ts`, `BuildViewCache`, and double schema parses. |
| [ISS-0036](../issues/medium/ISS-0036.md) | Medium | Repo Hygiene | MERIDIAN 4–5 | **Partially Fixed** | Deleted/gitignored `.rustc_info.json`, fixed `vite.config.ts` `import.meta.dirname`, migrated all 5 Phosphor icons to `lucide-react` (-4,540 modules), removed `tauri-plugin-opener` runtime/capability, synced `hardware-probe` version. Unused manifest entries deferred pending online lockfile regeneration. |
| [ISS-0037](../issues/medium/ISS-0037.md) | Medium | UI A11y | MERIDIAN 3–4 | **Verified** | Removed nested `<main>` landmarks in `LidarPage`/`LogsPage`; configurable `WorkspaceEmptyState` heading (`h2` default, `h3` on Dashboard). |
| [ISS-0038](../issues/low/ISS-0038.md) | Low | Tauri Cleanup | MERIDIAN 1 | **Verified** | Shared `dispatch_outcomes`/`emit_auth_events`, `#[cfg(test)]` gating in `line_classifier.rs`, updated `lib.rs` docs. |
| [ISS-0039](../issues/low/ISS-0039.md) | Low | Firmware Cleanup | MERIDIAN 2C | **Verified** | Deleted `pre-script.rhai`, cleaned `pins.rs`, `led.rs`, `hardware/{mod,context}.rs`, `transport/mod.rs`, `board/mod.rs`. |
| [ISS-0040](../issues/low/ISS-0040.md) | Low | Documentation | MERIDIAN 5 | **Verified** | Updated `README.md`, `BLUETOOTH_TRANSPORT.md`, `disabled_wiring.rs`, and firmware module doc headers to match current source truth. |
| [ISS-0041](../issues/low/ISS-0041.md) | Low | Micro-Hardening | MERIDIAN 5 | **Verified** | Guarded `Axes::divide(0)` & `RawAxes::scale(0.0)` (+2 tests), derived `Copy/Eq` on fieldless enums, moved `plain` into tests, tightened `PINORA_BLESS == "1"`, improved `RouteError` recovery actions. |

---

## Operation CANOPY Issues (`ISS-0042`–`ISS-0046`)

CANOPY subtotal: **5** (0 Critical, 0 High, 4 Medium, 1 Low) — **4 Verified**, **0 In Progress**, **1 Open (Host Env Limitation)**. Combined repository total: **46** (`ISS-0001`–`ISS-0046`).

| ID | Severity | Type / Category | Priority | Phase | Status | Summary |
|---|---|---|---|---|---|---|
| [ISS-0042](../issues/medium/ISS-0042.md) | Medium | Technical Debt / Architecture | P1 | CANOPY 3 | **Verified** | Single-pass typed `pinora-protocol` decoding + one authoritative GPUI `Entity<AppState>` & typed `ModuleRegistry`; all 120 golden wire vectors pass (`tests/protocol_compat.rs`). |
| [ISS-0043](../issues/medium/ISS-0043.md) | Medium | Risk / Transport | P1 | CANOPY 3 | **Verified** | Off-UI-thread Windows outgoing SPP PnP discovery (`CREATE_NO_WINDOW`, 10 s `TtlCache`), DTR/RTS separation, and protocol v2 HMAC handshake implemented & host-tested (physical hardware check tracked in `ISS-0046`). |
| [ISS-0044](../issues/medium/ISS-0044.md) | Medium | Risk / Persistence | P1 | CANOPY 2–3 | **Verified** | Atomic JSON `settings.json` persistence + atomic `device-keys.json` with rollback and read-only first-run import from `%APPDATA%\com.owner.ui\device-keys.json` verified by unit & integration tests. |
| [ISS-0045](../issues/medium/ISS-0045.md) | Medium | Improvement / UI-UX | P2 | CANOPY 2, 4, 5 | **Verified** | All 6 legacy UX gaps natively implemented & verified: Settings/5-palette switcher, paired-device Forget list, Wi-Fi bind address, Device Console tab, Servo pivot limits, Stepper `MoveToOrigin`, and `parent_id`-first LiDAR child discovery. |
| [ISS-0046](../issues/low/ISS-0046.md) | Low | Observation / Environment | P3 | Unassigned (Env) | **Open** | Host Cargo cache corruption in `brotli-8.0.4` blocks legacy `UI/src-tauri` test build (does not affect `UI_GPUI/`); physical ESP32 hardware absent for automated bench tests. |
