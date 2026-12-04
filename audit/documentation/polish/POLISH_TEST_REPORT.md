# POLISH test evidence

## Phase 0

Host is Windows MSVC x86_64, cargo/rustc 1.99.1, just 1.58.0 and espflash/cargo-espflash 4.6.0. Native tests from the working tree include the maintainer's existing LiDAR edit. Diagnostic Cargo output is isolated under test/build/polish-*.

| Check | Baseline result |
|---|---|
| cargo +stable fmt --manifest-path UI_GPUI/Cargo.toml --all -- --check | Pass |
| cargo +stable metadata --manifest-path UI_GPUI/Cargo.toml --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc | Pass. Unfiltered metadata also requests uncached Linux accesskit packages with --offline. |
| cargo +stable tree --manifest-path UI_GPUI/Cargo.toml --locked --offline --depth 1 | Pass |
| cargo +stable test --manifest-path protocol/Cargo.toml --locked --offline --all-features | 34 pass |
| cargo +stable test --manifest-path tests/firmware-host/Cargo.toml --locked --offline | 142 pass |
| cargo +esp-1.93 check --frozen, in Firmware_Templates | Pass using the existing C:/t cache |
| cargo +stable test --manifest-path UI_GPUI/Cargo.toml --locked --offline | Sandbox run stopped after 42 unit passes and two Wi-Fi socket failures (Winsock 10013). See host rerun below. |
| just --list and just --dry-run for flash, build-all, check-all and test | Pass syntax. Desktop recipes currently invoke legacy UI. |
| Native window from CANOPY RC.1 | Opened and rendered Dashboard, Logs, LiDAR empty state and Settings. See [visual review](UI_VISUAL_REVIEW.md). |
| Native debug suite, same command in the Windows host | 58 pass (44 unit, 14 integration), including Wi-Fi loopback, simulated modules/LiDAR and headless route/appearance rendering. |
| Native cargo check, strict Clippy and build (locked and offline) | All three passed. Clippy ran with --all-targets and -D warnings. |
| Fresh debug executable, PINORA_SMOKE_EXIT_MS=1500 | Exit 0. Window rendering independently observed with the hash-matched RC.1 binary. |
| Native release build, locked/offline | Sandbox run blocked by the Windows shader compiler's relative HLSL include. Host run started before any product edits. |

Physical USB, Bluetooth, Wi-Fi/ESP32 and LiDAR bench checks remain pending. No device session or flash command was invoked.
