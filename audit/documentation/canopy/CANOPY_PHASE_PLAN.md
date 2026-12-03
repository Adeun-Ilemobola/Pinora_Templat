# Operation CANOPY — Phased Migration Roadmap

- **Operation ID**: `CANOPY-2026-12-03`
- **Execution Policy**: `AUTONOMOUS` (standing authorization for CANOPY 0–7 on `feature/ui-gpui-migration`; technical gates & Git checkpoints mandatory at every numbered parent phase)
- **Version Target**: `0.8.0-alpha` (matching Pinora first-party packages; local RC `0.8.0-alpha-gpui-rc.1`)

## Phase Dependency Overview

```text
CANOPY 0 (Audit & Plan)
  → CANOPY 1 (UI_GPUI Foundation & GPUI Kit Smoke)
    → CANOPY 2 (Shell, Navigation, Multi-Theme & Settings Persistence)
      → CANOPY 3 (Protocol Integration, Session State, Transports & Simulator)
        → CANOPY 4 (Dashboard, 8 Module Families, Security, Logs & Settings UI)
          → CANOPY 5 (Native LiDAR Visualization & Telemetry)
            → CANOPY 6 (Integration, Polish, Live Runtime Smoke & Hardening)
              → CANOPY 7 (Independent Re-Audit, Local RC & Handoff)
```

---

## CANOPY 0 — Discovery, Design, and Migration Plan
- **Objective**: Audit existing `UI/`, `UI/src-tauri/`, `protocol/`, `Firmware_Templates/`, and `audit/` (MERIDIAN); run safe baseline checks; verify `gpui-kit 0.12.0` APIs; publish complete migration plan & records.
- **Scope**: `audit/` documentation & issue records only. **Explicit exclusions**: zero product code edits; zero changes to `UI/`, `Firmware_Templates/`, `protocol/`.
- **Requirements / Issues**: `REQ-C001`, `REQ-C019`, `REQ-C020`; creates `ISS-0042`–`ISS-0046`.
- **Validation**: `protocol` tests (34/34), `tests/firmware-host` tests (142/142), `UI` `bun test` (189/189), `cargo info gpui-kit`, `git status` protected-path check.
- **Gate & Rollback**: All required Phase 0 docs reconciled; commit & push `docs(gpui): CANOPY phase 0 audit, design, and migration plan` to `origin/feature/ui-gpui-migration`. Rollback: `git revert <sha>`.

## CANOPY 1 — Native Foundation & Verified GPUI Kit Bootstrap
- **Objective**: Create compiling, launchable `UI_GPUI/` package linked directly to `../protocol` (`features = ["auth"]`) and `gpui-kit = "0.12.0"`, with locked `UI_GPUI/Cargo.lock`, native app icon copy, minimal GPUI Kit component window, and headless `#[gpui_kit::test]` smoke test.
- **Scope**: `UI_GPUI/Cargo.toml`, `UI_GPUI/Cargo.lock`, `UI_GPUI/assets/icon.png`, `UI_GPUI/src/{main.rs,lib.rs}`, `UI_GPUI/tests/ui_smoke.rs`, `UI_GPUI/README.md` (initial). **Exclusions**: full pages, transport I/O.
- **Requirements / Issues**: `REQ-C002`, `REQ-C003`, `REQ-C017`, `REQ-C018`.
- **Validation** (isolated `CARGO_TARGET_DIR=test/build/canopy`):
  - `cargo fmt --manifest-path UI_GPUI/Cargo.toml -- --check`
  - `cargo check --manifest-path UI_GPUI/Cargo.toml --all-targets`
  - `cargo test --manifest-path UI_GPUI/Cargo.toml`
  - `cargo clippy --manifest-path UI_GPUI/Cargo.toml --all-targets -- -D warnings`
  - Windows native window launch smoke test (timed launch + clean exit check).
- **Gate & Rollback**: All checks pass with 0 warnings; lockfile committed; `GPUI_API_REFERENCES.md` updated with resolved versions; commit & push Phase 1 checkpoint. Rollback: `git revert <sha>`.

## CANOPY 2 — Application Shell, Navigation, Multi-Theme Design System & Settings Persistence
- **Objective**: Build the complete native Pinora Studio shell (`AppShell`), collapsible GPUI Kit `Sidebar`, top bar, status bar, 4 routes (Dashboard, LiDAR, Logs, Settings), keyboard shortcuts (`Ctrl+1..4`, `Ctrl+B`, `Ctrl+,`), System/Light/Dark + 5-palette semantic theme engine (`Pinora Sage` default), and atomic JSON settings persistence (`settings.json`).
- **Scope**: `UI_GPUI/src/{app/,theme/,settings/,pages/}` (initial structured views for shell & real Settings appearance/palette panel; clearly labeled placeholder slots for transport/modules pending Phases 3–5).
- **Requirements / Issues**: `REQ-C004`, `REQ-C005`, `REQ-C006`; resolves theme/settings portion of `ISS-0044`, `ISS-0045`.
- **Validation**: Format, clippy (`-D warnings`), unit tests for all 5 palettes × Light/Dark + settings persistence/corrupt fallback, headless GPUI tests verifying route switches, sidebar collapse, and live theme/palette switching.
- **Gate & Rollback**: All tests & lints pass; commit & push Phase 2 checkpoint.

## CANOPY 3 — Shared Protocol Integration, Session State & Native Transports
- **Objective**: Implement the complete native protocol, authentication, key storage, session state, and transport layer: `line_classifier`, `device_keys` (with read-only legacy import), `auth_link`, `bluetooth_ports` (Windows PnP + 10 s cache), `serial_transport`, `wifi_transport`, `mock_transport` (deterministic simulator running real `DeviceSession` + `LineFramer`), `session` manager, and `AppState` (`registry`, `logs`, `auth`, `console`).
- **Scope**: `UI_GPUI/src/{services/,state/}` + `UI_GPUI/tests/{protocol_compat.rs,session_lifecycle.rs}`.
- **Requirements / Issues**: `REQ-C003`, `REQ-C007`, `REQ-C008`, `REQ-C009`, `REQ-C010`, `REQ-C011`, `REQ-C016`; resolves `ISS-0042`, `ISS-0043`, `ISS-0044`.
- **Validation**: All 120 golden wire vectors pass; mutual HMAC auth, framing overflow/partial/malformed tests, Wi-Fi loopback TCP tests, BT port cache tests, key persistence/rollback/import tests, 100k bounded log rollover test, stale-session cancellation test, clippy & fmt clean.
- **Gate & Rollback**: All protocol & transport contract gates pass; commit & push Phase 3 checkpoint.

## CANOPY 4 — Feature & Workflow Migration (Dashboard, 8 Module Families, Security, Logs & Settings)
- **Objective**: Replace all early shell placeholders with fully connected native workflows backed by `Entity<AppState>`: Transport card (Serial/Bluetooth/Wi-Fi/Simulated), ESP32 Statistics card, Device Security card (USB Pair/Clear + Paired Devices Forget), all 8 Dashboard module families (LED, Servo + `PivotSlider` + pivot limits, Button, IMU, Rangefinder, Remote Receiver, RFID, Stepper + interactive `StepperDial` + `MoveToOrigin`), virtualized 5,000-entry Protocol Log Viewer + Device Console tab + native JSON export, and full Settings page.
- **Scope**: `UI_GPUI/src/{components/,pages/{dashboard.rs,logs.rs,settings.rs}}`.
- **Requirements / Issues**: `REQ-C007`–`REQ-C014`; resolves `ISS-0045` (Dashboard/Logs/Settings/Servo/Stepper workflows).
- **Validation**: Module reducer/command/validation unit tests, headless GPUI tests against `MockTransport` driving Dashboard/LED/Servo/Stepper/RFID/Rangefinder/Logs/Security/Settings, clippy & fmt clean. Parity matrix updated.
- **Gate & Rollback**: All Dashboard, module, security, log, and settings workflows verified; commit & push Phase 4 checkpoint.

## CANOPY 5 — Native LiDAR Visualization & Telemetry
- **Objective**: Implement pure `lidar/geometry.rs` (181×181 grid, pivot math, 40-band cyan-violet color scale, ROI/step validation, chunked `PointMap` assembly), custom GPU `canvas` `lidar/viewport.rs` (hover inspect, click-to-move, 2-corner ROI selection, zoom/pan/reset, keyboard navigation), and full `pages/lidar.rs` workspace (with `parent_id`-first child discovery, `PartialLidarNotice`, coalesced X/Y servo sliders, rangefinder telemetry, Start/Stop scan).
- **Scope**: `UI_GPUI/src/lidar/` and `UI_GPUI/src/pages/lidar.rs`.
- **Requirements / Issues**: `REQ-C015`, `REQ-C016`; completes `ISS-0045`.
- **Validation**: Exhaustive geometry/coordinate/precedence/chunking unit tests, synthetic 32,761-cell (328-chunk) throughput & memory benchmark recorded in `LIDAR_VISUALIZATION.md` and `CANOPY_TEST_REPORT.md`, headless GPUI LiDAR page tests, clippy & fmt clean.
- **Gate & Rollback**: LiDAR parity & performance evidence verified; commit & push Phase 5 checkpoint.

## CANOPY 6 — Integration, Refinement, Runtime Smoke & Regression Hardening
- **Objective**: Verify end-to-end cross-feature synchronization (disconnect mid-scan, auth transitions across routes, theme persistence across restarts, responsive resizing at 800×600 / 1280×800 / 1440×900, keyboard focus & shortcuts), run live Windows native binary smoke check with real screenshots under `test/runs/canopy-2026-12-03/` (if display session permits), clean temporary scaffolding, and resolve any findings discovered during integration.
- **Scope**: Cross-cutting polish & tests across `UI_GPUI/` + evidence in `test/runs/canopy-2026-12-03/`.
- **Requirements / Issues**: `REQ-C011`, `REQ-C017`, `REQ-C018`.
- **Validation**: Full debug + headless GPUI integration test suite, live Windows smoke run + visual evidence, zero clippy/fmt warnings.
- **Gate & Rollback**: Zero Critical/High/blocking defects; commit & push Phase 6 checkpoint.

## CANOPY 7 — Independent Final Re-Audit, Release Candidate & Delivery
- **Objective**: Perform independent diff & contract audit verifying protected paths (`UI/`, `Firmware_Templates/`, `protocol/`), reconcile all parity matrix rows, requirements, and issues (`ISS-0001`–`ISS-0046+`), build release binary (`--release --locked`), run full debug + release tests, assemble verified local candidate under `release/0.8.0-alpha-gpui-rc.1/` with `MANIFEST.sha256`, finalize human-readable `UI_GPUI/README.md` developer guide, clean disposable `test/build/` artifacts while preserving evidence, and update final handoff.
- **Scope**: `UI_GPUI/README.md`, `release/0.8.0-alpha-gpui-rc.1/`, `audit/` final reconciliation. **Exclusions**: no release publication, no Git tag push, no merge to `main`.
- **Requirements / Issues**: `REQ-C001`, `REQ-C019`, `REQ-C020`.
- **Validation**: `git diff` protected-path verification, `cargo build --release --locked`, `cargo test --release --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --check`, SHA-256 verification.
- **Gate & Rollback**: Every final DoD criterion verified or honestly marked pending (hardware bench checks); commit & push Phase 7 checkpoint.
