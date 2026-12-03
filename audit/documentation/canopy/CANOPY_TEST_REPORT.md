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
| CANOPY 4 | All 8 Dashboard module reducer/command/validation tests, `PivotSlider`/`StepperDial` math tests, `can_send_commands`/`describe_auth` tests, headless GPUI workflow tests against `MockTransport` | Pending |
| CANOPY 5 | LiDAR coordinate/ROI/step/chunk/color-precedence tests, 32,761-cell (328-chunk) synthetic throughput & memory benchmark, headless GPUI LiDAR page test | Pending |
| CANOPY 6 | Cross-view sync & disconnect recovery tests, resize/focus/shortcut checks, live Windows native binary smoke + screenshots (`test/runs/canopy-2026-12-03/`) | Pending |
| CANOPY 7 | Protected-path `git diff` audit, `cargo build --release --locked`, `cargo test --release --locked`, SHA-256 RC verification under `release/0.8.0-alpha-gpui-rc.1/` | Pending |
