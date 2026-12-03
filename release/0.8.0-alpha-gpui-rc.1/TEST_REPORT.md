# Test & Verification Report — Pinora Studio `0.8.0-alpha-gpui-rc.1`

- **Date**: `2026-12-03`
- **Source Revision**: `ec42248ba061fa1af1b9ffc1de08d43fdccb5103` (`feature/ui-gpui-migration`)
- **Platform**: Windows (`x86_64-pc-windows-msvc`), `Intel(R) UHD Graphics` (`Direct3D 11.1`)

## Automated Suites Executed

| Suite | Profile / Command | Exit Code | Result |
|---|---|---|---|
| `pinora-studio` (Debug) | `cargo test --manifest-path UI_GPUI/Cargo.toml --locked` | `0` | **58 passed, 0 failed** (44 unit + 14 integration) |
| `pinora-studio` (Release) | `cargo test --manifest-path UI_GPUI/Cargo.toml --release --locked` | `0` | **58 passed, 0 failed** (44 unit + 14 integration) |
| `pinora-protocol` Re-Audit | `cargo test --manifest-path protocol/Cargo.toml --all-features` | `0` | **34 passed, 0 failed** (incl. 120 golden wire vectors) |
| `tests/firmware-host` Re-Audit | `cargo test --manifest-path tests/firmware-host/Cargo.toml --locked` | `0` | **142 passed, 0 failed** (17 integration suites) |
| Legacy `UI/` Frontend Baseline | `cd UI; bun test` | `0` | **189 passed, 0 failed** (untouched) |
| `rustfmt` & `clippy` | `cargo fmt --check` + `cargo clippy --all-targets --locked -- -D warnings` | `0` | **0 diffs, 0 warnings** |

## LiDAR 181×181 Synthetic Sweep Benchmark (`32,761` cells / `328` 100-point chunks)

| Metric | Debug Profile | Release Profile (`--release`) |
|---|---|---|
| Full 328-chunk `LidarState::apply` ingest | `93.88 ms` | **`31.07 ms`** |
| Full `RangeGrid::rebuild` + scanline run compression | `0.65 ms` | **`0.11 ms`** (>9,000 rebuilds/sec) |
| Compressed GPU draw quads | `6,079` runs (`5.4×` reduction) | `6,079` runs (`5.4×` reduction) |
| Fixed `RangeGrid` heap footprint | `191 KiB` | `191 KiB` |

## Live Windows Graphical Smoke Verification

- **Debug Binary Capture**: `test/runs/canopy-2026-12-03/dashboard-live.png` (`1296×859` `"Pinora Studio"` window on Direct3D 11.1, `Intel(R) UHD Graphics`, `Segoe UI`, zero missing Lucide assets, live Windows Bluetooth SPP discovery showing host paired `COM7`, exit `0`). See `test/runs/canopy-2026-12-03/SMOKE_SUMMARY.md`.
- **Release Binary Smoke**: `PINORA_SMOKE_EXIT_MS=1500` on `pinora-studio.exe` (`29,095,936` bytes) exited cleanly with code `0`.

## Explicitly Unverified / Pending Hardware Checks (`ISS-0046`)

- Physical ESP32 USB Serial provisioning & LED/Servo/Stepper actuation: **Pending physical board**.
- Physical Bluetooth Classic SPP (`Pinora Dev ESP32`) pairing & HMAC session: **Pending physical board**.
- Physical Wi-Fi ESP32 TCP `PINORA-AUTH` connection: **Pending physical board** (host loopback TCP auth/replacement/timeout/HMAC verified).
- Physical VL53L1X + pan/tilt servo LiDAR scan sweep: **Pending physical board** (32,761-cell synthetic + simulated scan verified).
- Legacy `UI/src-tauri` Cargo test baseline: **Blocked by host Cargo cache `brotli-8.0.4` corruption** (does not affect `UI_GPUI/`).
