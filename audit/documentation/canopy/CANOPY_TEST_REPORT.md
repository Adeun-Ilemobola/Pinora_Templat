# Operation CANOPY — Test & Verification Report

- **Operation ID**: `CANOPY-2026-12-03`
- **Host Environment**: Windows (`x86_64-pc-windows-msvc`), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1 (5f94df478 2026-08-27)`, `bun 1.4.5`
- **Isolated Build Target Policy**: All Cargo diagnostic/test builds set command-scoped `CARGO_TARGET_DIR=C:\Dev\Pinora\Pinora_Templat\test\build\<run>` so no global configuration or legacy build directories are polluted.

## Phase 0 Baseline Verification (2026-12-03)

| Suite | Command | Exit Code | Result | Evidence / Notes |
|---|---|---|---|---|
| `pinora-protocol` (`--all-features`) | `CARGO_TARGET_DIR=test/build/canopy-baseline cargo test --manifest-path protocol/Cargo.toml --all-features` | `0` | **34 passed, 0 failed** (2 unit + 19 auth + 7 framing + 6 wire_format) | Verified all 120 golden wire vectors |
| `tests/firmware-host` (`--locked`) | `CARGO_TARGET_DIR=test/build/canopy-baseline cargo test --manifest-path tests/firmware-host/Cargo.toml --locked` | `0` | **142 passed, 0 failed** (17 integration test suites) | Hardware-free firmware logic verified |
| Legacy `UI/` frontend tests | `cd UI; bun test` | `0` | **189 passed, 0 failed** across 6 files | Auth, LiDAR geometry, log buffer, logs, golden fixtures, store |
| Legacy `UI/src-tauri` backend tests | `CARGO_TARGET_DIR=test/build/canopy-baseline-tauri cargo test --manifest-path UI/src-tauri/Cargo.toml --locked` | `101` | **Blocked by host environment (`ISS-0046`)** | Host Cargo cache `brotli-8.0.4` missing `src/enc/static_dict_lut.rs` (Tauri transitive dep). Not a Pinora defect; `UI/` not modified. |
| Physical ESP32 hardware tests | `just hw-test <usb> <bt>` | N/A | **Not run (Pending)** | No ESP32 board attached in autonomous environment (`ISS-0046`). |

## Target Verification Matrix (Phases 1–7)

| Phase | Required Verification Gates | Status |
|---|---|---|
| CANOPY 1 | `cargo fmt --check` (0), `cargo test --locked` (2/2 incl. `#[gpui_kit::test]` headless window), `cargo clippy --all-targets --locked -- -D warnings` (0 warnings), Windows Direct3D 11.1 launch smoke (`PINORA_SMOKE_EXIT_MS=1500`, exit 0) | **PASSED (2026-12-03)** |
| CANOPY 2 | `cargo fmt --check` (0), `cargo test --locked` (8/8: 5 unit for palettes/settings persistence + 3 headless GPUI integration tests for sidebar nav, collapse, live 5-palette + Light/Dark switching & restart persistence), `cargo clippy --all-targets --locked -- -D warnings` (0 warnings), Windows Direct3D 11.1 launch smoke (exit 0) | **PASSED (2026-12-03)** |
| CANOPY 3 | `cargo fmt --check` (0), `cargo test --locked` (**38/38**: 29 unit incl. Wi-Fi loopback auth/timeout/replacement, BT TTL cache, key persistence/rollback/import, auth eligibility, registry/LiDAR chunks + 4 `protocol_compat` incl. all 120 golden vectors + 2 `session_lifecycle` incl. 14-module simulated ESP32 round-trip & 100k bounded log rollover + 3 `ui_smoke`), `cargo clippy --all-targets --locked -- -D warnings` (0 warnings), Windows Direct3D 11.1 smoke (exit 0) | **PASSED (2026-12-03)** |
| CANOPY 4 | `cargo fmt --check` (0), `cargo test --locked` (**49/49**: 39 unit incl. `PivotSlider` geometry, `StepperDial` multi-turn math, Wi-Fi port/Servo limit/Rangefinder budget/RFID byte/Stepper finite-angle validators + headless GPUI `dashboard_and_logs_ui.rs` driving Transport, all 8 Dashboard module families, virtualized Protocol Logs + Console sub-tab, and Settings paired-device Forget over `MockTransport` + 4 `protocol_compat` + 2 `session_lifecycle` + 3 `ui_smoke`), `cargo clippy --all-targets --locked -- -D warnings` (0 warnings), Windows Direct3D 11.1 smoke (exit 0) | **PASSED (2026-12-03)** |
| CANOPY 5 | `cargo fmt --check` (0), `cargo test --locked` (**56/56**: 44 unit incl. 5 LiDAR geometry/ROI/step/precedence/run-compression/zoom tests + 2 `lidar_viz_and_bench` incl. headless GPUI LiDAR scan/zoom/stop test & 32,761-cell 328-chunk benchmark [`93.88 ms` ingest, `0.65 ms` grid rebuild, `5.4×` quad reduction, `191 KiB` RAM] + 1 `dashboard_and_logs_ui` + 4 `protocol_compat` + 2 `session_lifecycle` + 3 `ui_smoke`), `cargo clippy --all-targets --locked -- -D warnings` (0 warnings), Windows Direct3D 11.1 smoke (exit 0) | **PASSED (2026-12-03)** |
| CANOPY 6 | `cargo fmt --check` (0), `cargo test --locked` (**58/58**: +2 `integration_hardening` covering mid-scan disconnect recovery, partial LiDAR accessible `Alert`, real shortcuts `Ctrl+1..4`/`Ctrl+B`/`Ctrl+Shift+T`, and responsive `800×600`/`1280×800`/`1440×900` Light+Dark sweep across all 4 routes), `cargo clippy --all-targets --locked -- -D warnings` (0 warnings), 0 production `.unwrap()`/`.expect()`/`#[allow]`, live Windows Direct3D 11.1 graphical smoke + screenshot (`test/runs/canopy-2026-12-03/dashboard-live.png`, `SMOKE_SUMMARY.md`) | **PASSED (2026-12-03)** |
| CANOPY 7 | Protected-path `git diff` audit, `cargo build --release --locked`, `cargo test --release --locked`, SHA-256 RC verification under `release/0.8.0-alpha-gpui-rc.1/` | Pending |
