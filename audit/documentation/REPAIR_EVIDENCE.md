# Repair Evidence — Operation MERIDIAN

- **Baseline Commit**: `f596941c62b4e776762185a18a2d552f1b7f154a` (`feat/lidar-image-x-stride`)
- **Working Tree Summary**: 116 tracked files modified/deleted + 4 new/restored files (`+3,012 / -2,083` lines across `protocol`, `Firmware_Templates`, `UI`, `tests`, `README.md`, excluding `audit/`).

## Phase-by-Phase Repair Ledger

### MERIDIAN 1 — Build Restoration, Protocol Hardening, Tauri Backend, Hardware Probe
- **Firmware build (`ISS-0014`)**: Restored `Firmware_Templates/.cargo/config.toml` from `f596941~1`.
- **Protocol (`ISS-0027`)**:
  - `protocol/src/framing.rs`: Reused `LineFramer` buffer capacity (`clone` + `clear`).
  - `protocol/src/auth.rs`: Signed-first `parse_command_line` avoiding double deserialization on authenticated commands.
  - `protocol/src/auth/session.rs`: Rejected signed `AuthBegin`/`AuthResponse`; transitioned `ClientSession` to `Failed` on `u32::MAX` sequence exhaustion.
  - `protocol/tests/auth.rs`: Added `signed_handshake_commands_are_rejected`.
  - `Firmware_Templates/Cargo.toml`: Updated `rust-version = "1.88"`.
- **Tauri Backend (`ISS-0016`, `ISS-0017`, `ISS-0018`, `ISS-0026`, `ISS-0038`)**:
  - `UI/src-tauri/src/auth_link.rs`: Enforced `MAX_LINE_BYTES` via `encode_line`; shared `AuthEvent`, `dispatch_outcomes`, `emit_auth_events`; tightened USB `Result` match; added `oversized_outgoing_command_is_rejected`.
  - `UI/src-tauri/src/device_keys.rs`: Lowercase device ID normalization, in-memory rollback on save error, Unix `0o600` mode; added `failed_save_rolls_back_in_memory_keys`.
  - `UI/src-tauri/src/bluetooth_ports.rs`: Added `CREATE_NO_WINDOW`, post-fetch TTL timestamp (`get_or_fetch_with_clock`), proper `#[cfg]` gating.
  - `UI/src-tauri/src/line_classifier.rs`: Gated test-only helpers with `#[cfg(test)]`.
  - `UI/src-tauri/src/serial_transport.rs`: Added `Display` for `TransportError`, `PortPair`, `ActiveReader`, `open_configured_port` outside lock, generation-tagged `LinkSlot`, pre-spawn nonce & rollback, POSIX `Ok(0)` sleep, `Drop for AppState`; added 2 unit tests.
  - `UI/src-tauri/src/wifi_transport.rs`: Used `PROTOCOL_EVENT`, preserved slot on write shutdown so `serve_peer` emits `"Disconnected"`, added `PendingGuard`, re-checked `running` under lock, pre-eviction nonce, `EINTR` retry; added 2 loopback tests.
  - `UI/src-tauri/src/commands.rs`: Fixed `send_data` `.unwrap()`, async `stop_wifi_listener`, non-blocking port open/join outside lock, `Display` error formatting, `Result<(), String>` on `stop_port`.
  - `UI/src-tauri/src/lib.rs`: Updated doc comments and (in MERIDIAN 5) removed `tauri_plugin_opener`.
- **Hardware Probe (`ISS-0025`)**: `tests/hardware-probe/src/main.rs` — safe CLI parsing, non-zero exit code on failure, `Duration` guard, `EINTR` retry, guaranteed non-panicking `ClearKey` cleanup.

### MERIDIAN 2 — Firmware Concurrency, Runtime & Hardware Modules
- **2A Transport (`ISS-0015`, `ISS-0021`, `ISS-0022`, `ISS-0029`)**:
  - `bluetooth.rs`: Non-blocking `try_send`, `PendingQueue` (128 frames / 32 KiB cap, zero-copy `(Vec<u8>, usize)` chunking, critical-frame eviction), unified `reset_connection`.
  - `wifi.rs`: Overall 3 s `Instant` deadline in `authenticate()`, bounded `sync_channel(32)` for `replies`, non-blocking `try_send`.
  - `device_key.rs`: Synced `self.current` on existing NVS key in `provision()`; documented RNG constraint.
  - `serial.rs`, `console.rs`, `manager.rs`: `encode_line`, bounded Serial console channel (128), named 8 KiB `"transport-sender"` thread returning `Result`, removed redundant `Arc`/`Mutex`.
- **2B Runtime (`ISS-0028`)**:
  - `core/hardware/timing.rs`, `runtime/{tick_errors,schedule,mod}.rs`, `tests/firmware-host/tests/tick_errors.rs`: Integer `u64` µs timing, `TickErrorReporter` delegating to `RateLimiter`, boxed `LoopStats` + `reset()`, bounded `Wait::Block`.
- **2C Modules & Cleanup (`ISS-0023`, `ISS-0024`, `ISS-0030`, `ISS-0039`)**:
  - `servo_position.rs` & `servo.rs` (+2 host tests): Normalized inverted bounds, saturating math, exposed `commanded()`.
  - `rangefinder.rs` & `lidar.rs`: `inter_measurement_period_ms`, `pub fn stop_ranging`, stopped rangefinder in `end_scan`, `StopScan` guard, `last_servo_pos` tracking for `child_mut`, `MAX_STEP` slew, pre-allocated `point_map`.
  - `stepper.rs` & `stepper_motion.rs`: Removed `timer.reset()`, renamed `Manuel` → `Manual`, `% 8` guard, initial `GetAngle` in `first_emit()`, clean `become_idle`.
  - `remote_receiver.rs`: Propagated non-timeout RMT errors.
  - `rfid.rs` & `rfid_record.rs`: Always called `stop_crypto1()`, aborted read on auth error, replaced `println!` with `log::error!`, reused `pinora_protocol::auth::to_hex` and `saturating_add`.
  - `imu/{mpu,types}.rs`: O(1) running sums replacing 4.8 KiB `Vec` leak, skipped I2C when `Off`, moved `Mode` to `first_emit()`.
  - `button.rs` & `joystick.rs`: Added `parent_id: Option<String>`, `DEBOUNCE_MS`, fixed joystick zero-return hysteresis.
  - `led.rs`, `pins.rs`, `hardware/{mod,context}.rs`, `transport/mod.rs`, `board/mod.rs`: Removed dead wrappers/comments, added `add_led` helper, deleted `Firmware_Templates/pre-script.rhai`.

### MERIDIAN 3 — Frontend Transport, Schemas, Logs & LiDAR
- `UI/src/lib/store/transport.ts` (`ISS-0019`): In-flight `InitializeListeners` coalescing + epoch guard, partial `listen()` cleanup, Serial `Connect` error cleanup, unexpected disconnect cleanup, `Promise.allSettled` in `Disconnect`.
- `UI/src/components/TransportForm.tsx` (`ISS-0031`): Mounted ref + sequence counter for `refresh()`, separate `refreshError`/`actionError`.
- `UI/src/lib/Modules/lidar/geometry.ts` (`ISS-0020`): Fixed `resolveCellColor` precedence (`hovered` → `roi` → `distance !== undefined` → `normal`).
- `UI/src/lib/Modules/{Led,servo,lidar}/schema.ts` & `UI/src/lib/protocol/{message,registration,system}.ts` (`ISS-0032`): Integer bounds, `WirePointSchema` vs `PointSchema`, `z.strictObject`.
- `UI/src/lib/logs.ts` & `UI/src/components/LogViewer.tsx` (`ISS-0006`, `ISS-0033`): Monotonic `getLogReceiptId`, `asText` non-string guards, 1 s deferred `URL.revokeObjectURL`, default-filter short-circuit.
- `UI/src/lib/store/registry.ts` (`ISS-0033`): Ignored empty `lool_up_id`, pruned stale lookup aliases.
- `UI/src/components/{DeviceSecurityCard,StepperDial,Esp32StatsCard}.tsx` (`ISS-0001`, `ISS-0002`, `ISS-0033`): Contrast tones, busy lock, pointer capture guard, single Escape cancel, removed `min-h-72`, fixed warning copy.
- `UI/src/lib/auth.ts`, `UI/src/hooks/{use-module-command,use-activity-flash}.ts`: Shared write-eligibility/command hook & activity flash hook.
- `UI/src/lib/Modules/lidar/view.tsx`, `UI/src/page/{LidarPage,LogsPage}.tsx` (`ISS-0003`, `ISS-0005`, `ISS-0007`, `ISS-0034`, `ISS-0037`): Offscreen base/range canvas, separated `MutationObserver`, granular selectors, coalesced slider queue, string ROI/step drafts, preserved `anchor`, `"Idle"` label, `PartialLidarNotice`, removed nested `<main>`.

### MERIDIAN 4 — Frontend Simplification, UX & Accessibility
- `UI/src/components/ModuleCard.tsx` (`ISS-0011`): Added `name?: string` (`${type} · ${name}`) across all 8 Dashboard module views.
- `UI/src/components/ui/slider.tsx` (`ISS-0012`): Forwarded `thumbLabel`/`aria-label` onto `SliderPrimitive.Thumb`.
- `UI/src/lib/Modules/{Led,servo,rangefinder,rfid,stepper,lidar}/store.ts` (`ISS-0004`, `ISS-0035`): Returned Promises from `Led`/`Servo`, removed `console.log`/dead comments/redundant inner schema parses.
- `UI/src/lib/Modules/{Led,servo,rangefinder,rfid,stepper,button,remote-receiver,imu}/view.tsx` (`ISS-0003`, `ISS-0004`, `ISS-0011`, `ISS-0012`, `ISS-0033`, `ISS-0035`): Adopted `useModuleCommand` & `useActivityFlash`, removed 8 unused `*View` wrappers, fixed LED drag race & Servo `"Not reported°"`.
- `UI/src/components/{theme-provider,AppLayout,WorkspaceEmptyState,RouteError}.tsx` (`ISS-0001`, `ISS-0010`, `ISS-0037`, `ISS-0041`): OS theme listener + `resolvedTheme`, `SidebarFooter` contrast, configurable heading levels, conditional log clear + reload view in `RouteError`.
- `UI/src/components/ui/{sidebar,select,sheet}.tsx` (`ISS-0001`, `ISS-0013`, `ISS-0036`): Cookie persistence on `SidebarProvider`, `SidebarGroupLabel` contrast `/90`, migrated all 5 Phosphor icons to `lucide-react`.
- Removed dead `UI/src/components/ui/tabs.tsx`, `UI/src/lib/utils.ts`, `BuildViewCache`, `Store` type, and commented code in `registration.ts`.

### MERIDIAN 5 — Hygiene, Protocol Polish, Docs & Tests
- `UI/vite.config.ts`, `UI/src-tauri/.gitignore`, `UI/src-tauri/src/lib.rs`, `UI/src-tauri/capabilities/default.json`, `tests/hardware-probe/Cargo.{toml,lock}` (`ISS-0036`): `import.meta.dirname`, deleted/gitignored `.rustc_info.json`, removed `tauri-plugin-opener` runtime/capability, synced `hardware-probe` to `0.8.0-alpha`.
- `protocol/src/module/{imu/imu_type,lidar,remote_receiver,rfid}.rs`, `protocol/src/module_event.rs`, `protocol/src/auth/session.rs`, `protocol/tests/{auth,wire_format}.rs` (`ISS-0041`): Guarded `Axes::divide(0)` & `RawAxes::scale(0.0)` (+2 unit tests), derived `Copy/Eq` on fieldless enums, moved `plain` into tests, checked `PINORA_BLESS == "1"`.
- `UI/tests/{lidar-geometry,auth,logs,protocol-fixtures,store}.test.ts` (`ISS-0008`): Added 22 new frontend regression tests.
- `README.md`, `Firmware_Templates/BLUETOOTH_TRANSPORT.md`, `Firmware_Templates/src/board/disabled_wiring.rs`, `Firmware_Templates/src/modules/**` (`ISS-0040`): Synced docs to source truth.
