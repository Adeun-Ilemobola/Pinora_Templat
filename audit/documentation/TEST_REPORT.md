# Test & Verification Report — Operation MERIDIAN

- **Final Verification Date**: 2026-11-28
- **Verification Scope**: All 5 Rust crates + React/TypeScript frontend + ESP32 cross-compilation (`xtensa-esp32-espidf`).

## Final Verification Matrix

| Suite / Check | Exact Command | Mode | Result | Details |
|---|---|---|---|---|
| Rust formatting (5 crates) | `cargo +stable fmt --manifest-path {protocol,Firmware_Templates,UI/src-tauri,tests/firmware-host,tests/hardware-probe}/Cargo.toml --check` | Sandboxed | **PASS** | 5/5 crates clean |
| `protocol` tests (`--all-features`) | `cargo +stable test --manifest-path protocol/Cargo.toml --all-features` | Sandboxed | **PASS** | **34 passed, 0 failed** (2 unit + 19 auth + 7 framing + 6 wire_format) |
| `protocol` tests (default) | `cargo +stable test --manifest-path protocol/Cargo.toml` | Sandboxed | **PASS** | **15 passed, 0 failed** |
| `protocol` Clippy | `cargo +stable clippy --manifest-path protocol/Cargo.toml --all-targets --all-features -- -D warnings` | Sandboxed | **PASS** | 0 warnings |
| `tests/firmware-host` (debug) | `cargo +stable test --manifest-path tests/firmware-host/Cargo.toml --locked` | Sandboxed | **PASS** | **141 passed, 0 failed** |
| `tests/firmware-host` (release) | `cargo +stable test --manifest-path tests/firmware-host/Cargo.toml --locked --release` | Sandboxed | **PASS** | **141 passed, 0 failed** |
| `tests/firmware-host` Clippy | `cargo +stable clippy --manifest-path tests/firmware-host/Cargo.toml --locked --all-targets -- -D warnings` | Sandboxed | **PASS** | 0 warnings |
| `tests/hardware-probe` Clippy | `cargo +stable clippy --manifest-path tests/hardware-probe/Cargo.toml --locked --all-targets -- -D warnings` | Sandboxed | **PASS** | 0 warnings |
| `UI/src-tauri` Clippy | `cargo +stable clippy --manifest-path UI/src-tauri/Cargo.toml --locked --all-targets -- -D warnings` | Sandboxed | **PASS** | 0 warnings |
| `UI/src-tauri` unit tests (non-socket) | `cargo +stable test --manifest-path UI/src-tauri/Cargo.toml --locked -- --skip wifi_transport::tests` | Sandboxed | **PASS** | **20 passed, 0 failed, 1 ignored** (`live_discovery_is_callable`) |
| `UI/src-tauri` Wi-Fi loopback tests | `cargo +stable test --manifest-path UI/src-tauri/Cargo.toml --locked wifi_transport::tests` | Unsandboxed (loopback TCP) | **PASS** | **7 passed, 0 failed** |
| `Firmware_Templates` ESP32 check | `Set-Location Firmware_Templates; cargo +esp-1.93 check --frozen` | Unsandboxed (`C:/t` cache) | **PASS** | **0 warnings** (`dev` profile, 10.93s) |
| `UI` unit/characterization tests | `Push-Location UI; bun test` | Sandboxed | **PASS** | **189 passed, 0 failed** across 6 files (1,309 `expect()` calls) |
| `UI` typecheck & production build | `Push-Location UI; bun run build` (`tsc && vite build`) | Sandboxed | **PASS** | 0 TS errors, 0 Vite config warnings, 2,451 modules (down from 6,991) |

## Test Coverage Growth (Baseline → Final)

| Suite | Baseline | Final | Net Added |
|---|---:|---:|---:|
| `protocol` (`--all-features`) | 31 | **34** | +3 (`signed_handshake_commands_are_rejected`, `divide_by_zero_returns_zero_axes`, `scale_with_zero_or_non_finite_sensitivity_returns_zero_axes`) |
| `tests/firmware-host` | 139 | **141** | +2 (`extreme_pivot_limits_do_not_overflow`, `inverted_capability_bounds_do_not_panic`) |
| `UI/src-tauri` | 21 | **27** | +6 (`oversized_outgoing_command_is_rejected`, `failed_save_rolls_back_in_memory_keys`, 2 `serial_transport` tests, 2 `wifi_transport` loopback tests) |
| `UI` (`bun test`) | 167 | **189** | +22 (`lidar-geometry.test.ts` (7), `auth.test.ts` (+3), `logs.test.ts` (+2), `protocol-fixtures.test.ts` (+2), `store.test.ts` (+8)) |
| **Total Unique Passing Tests** | **358** | **391** | **+33** |

## Honest Verification Limitations (Not Run in This Environment)
1. **Live ESP32 Hardware (`just hw-test`)**: No physical ESP32 board, PCA9685, VL53L1X, or paired Bluetooth SPP COM port was attached; hardware runtime behavior was verified via `cargo +esp-1.93 check --frozen`, host unit tests, and static inspection only.
2. **Native Tauri Desktop WebView Visual/E2E Inspection**: No interactive desktop WebView session or Playwright DOM test runner was executed; visual contrast, theme switching, slider focus ring, and sidebar cookie persistence were verified by static code/CSS inspection, TypeScript compilation, and unit tests.
3. **Online Lockfile Regeneration (`bun install` / `cargo update`)**: Deliberately not executed to preserve offline `--frozen-lockfile` / `--locked` compatibility.
