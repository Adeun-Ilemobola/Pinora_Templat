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
| Native release build and release tests, locked/offline | Sandbox build was blocked by the Windows shader compiler's relative HLSL include. Host rerun built successfully and passed all 58 tests. |
| Release LiDAR full sweep (32,761 cells, 328 chunks) | 25.44 ms ingest, 0.14 ms grid rebuild, 6,079 runs, 191 KiB grid. Working tree plus existing maintainer LiDAR changes. |

Physical USB, Bluetooth, Wi-Fi/ESP32 and LiDAR bench checks remain pending. No device session or flash command was invoked.

## Phase 1

| Check | Result |
|---|---|
| just, just doctor | Recipe listing and non-discovery prerequisite checks passed on Windows. |
| just --dry-run for build-all, build-all-only, flash, check-all, test-all, legacy-ui-run and hw-test | Correct recipe and argument routing. No ports opened. |
| tests/workflow/esp32-workflow.Tests.ps1 | 17/17 mocked scenarios passed, including spaced artifact paths, ambiguous or absent ports, port reuse, monitor selection and failure short-circuiting. |
| just build-firmware | Locked release cross-build succeeded using C:/t. |
| Firmware build JSON and ESPFlash partition-table parser | Collected the release ELF, ESP-IDF bootloader (26,160 bytes) and partition table (3,072 bytes). ESPFlash 4.6.0 parsed NVS, PHY and factory partitions without opening a port. |
| just check-ui, just build-ui, just run-ui | Format, check, strict Clippy, debug build and timed launch succeeded using the isolated native target directory. |
| just build-all-only | Protocol, firmware and native builds passed in order on the Windows host. |
| just build-ui release | Passed with the isolated release target. |

## Phase 2

- `cargo +stable test --manifest-path UI_GPUI/Cargo.toml --locked --test integration_hardening --test ui_smoke` passed all five tests. Verified real headless resize delivery, all route and theme combinations, scaling, keyboard palette activation, and disconnect recovery during a simulated scan.
- `just check-ui` passed formatting, compile check and strict Clippy. The Windows sandbox copied incremental cache files when hard-link creation was unavailable.
- The current Windows app rendered all four routes with in-memory simulation and visibly painted LiDAR samples from a simulated scan. See [the visual review](UI_VISUAL_REVIEW.md).

## Phase 3

- `just test-ui` passed 61 tests on the Windows host, including authenticated Wi-Fi loopback and peer replacement, simulated module and LiDAR controls, CANOPY protocol compatibility, Settings persistence, and the new stale-generation, concurrent filename and live preference regressions. The working-tree run included the initial maintainer LiDAR changes.
- `just check-ui` passed formatting, native compilation and strict Clippy. Rerun on the Windows host allowed the local TCP tests to bind and connect to loopback.
- The loopback verified signed commands and rejected stale peer work. Device-controlled module responses, LiDAR zoom and ROI, and disconnect during a scan exercised the simulated protocol. Physical USB, Bluetooth, Wi-Fi, and LiDAR remain in ISS-0046.

## Phase 4

- `just check-ui` and `just build-ui` passed. `cargo +stable test --manifest-path UI_GPUI/Cargo.toml --locked --lib` passed all 48 tests, including scan error ownership and expanded-row eviction.
- The current Windows binary with `--simulate` and `PINORA_SMOKE_EXIT_MS=900` exited 0. The same executable with `PINORA_SMOKE_EXIT_MS=invalid` exited 1. Window-error propagation also follows the inspected GPUI Windows quit path. No native GPU fault was injected.
- Replayed the same release workload via `cargo +stable test --manifest-path UI_GPUI/Cargo.toml --release --locked --test lidar_viz_and_bench full_181x181 -- --nocapture`. Phase 4 measured 24.37 ms ingest, 0.14 ms grid rebuild, 6,079 runs and 191 KiB grid for 32,761 cells in 328 chunks. Baseline measured 25.44 ms and 0.14 ms respectively with equal run count and memory. Single runs show equivalent behavior on this fixture.
