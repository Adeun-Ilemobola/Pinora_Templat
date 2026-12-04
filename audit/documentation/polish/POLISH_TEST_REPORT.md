# POLISH test evidence

## Phase 0

Host is Windows MSVC x86_64, cargo/rustc 1.99.1, just 1.58.0 and espflash/cargo-espflash 4.6.0. Native tests from the working tree include the maintainer's existing LiDAR edit. Diagnostic Cargo output is isolated under test/build/polish-*.

| Check | Baseline result |
|---|---|
| cargo +stable fmt --manifest-path UI_GPUI/Cargo.toml --all -- --check | Pass |
| cargo +stable metadata --manifest-path UI_GPUI/Cargo.toml --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc | Pass. Unfiltered metadata also requests uncached Linux accesskit packages with --offline. |
| cargo +stable tree --manifest-path UI_GPUI/Cargo.toml --locked --offline --depth 1 | Pass |
| cargo +stable test --manifest-path protocol/Cargo.toml --locked --offline --all-features | 34 pass |
| cargo +stable test --manifest-path tests/firmware-host/Cargo.toml --locked --offline | Passed. The initial 142-test tally was corrected by the full Phase 5 replay, which counted 151 on both clean source and the working tree. |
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

## Phase 5 RC.2 local gates

Native and host checks ran on Windows 10.0.26300.0 with MSVC x64, Rust 1.99.1, PowerShell 7.6.9 and Just 1.58.0. Native tests and builds used an archived checkout at 36e951a2ac81c235a83ebd0984bd1cf6f860597e with isolated Cargo targets and offline registry access. Archive builds use the example Wi-Fi configuration, which allows deterministic loopback but requires configuration for physical Wi-Fi.

| Command | Result |
|---|---|
| `just check-ui` | Native formatting, locked compilation and strict Clippy passed. |
| `just build-ui` and `just build-ui release` | Both passed from committed source. |
| `just test-all` | 64 native tests, 34 protocol tests, and 151 firmware-host tests passed. Neither original working-tree LiDAR edits nor untracked config were in the source archive. |
| `just test-ui release` | 64 native tests passed, including 49 unit and 15 integration tests. The clean committed-source LiDAR test exercised the committed controls. |
| `cargo +esp-1.93 check --frozen` | Firmware compilation check passed using the active checkout and the existing short Windows cache. |
| `pwsh -NoProfile -File tests/workflow/esp32-workflow.Tests.ps1` | 17 test doubles passed, process exit 0. No physical port opened. |
| Release executable `--simulate` | Window creation reached Direct3D 11.1, then a 1400 ms smoke timer produced exit 0. Malformed smoke configuration produced exit 1. |
| Firmware-host formatting, strict Clippy, and `--test auth_gate` after hosted finding | Passed, 8 focused cases. The full 151-case count was also rechecked on the working tree. |

The committed-source debug Dashboard rendered in a real Windows window at roughly 1283×851 captured pixels, with Pinora Sage and System resolved to Dark. The capture did not independently measure monitor DPI. The first compact-navigation click timed out in computer use. Retrying on the RC.2 release confirmed the compact rail and exposed a clipped connection card, tracked in ISS-0057.

The exact post-test RC.2 executable and its local smoke logs are staged in `test/build/polish-rc2-final-smoke`. The release manifest records the matching executable hash. The native debug and release test logs are `test/build/polish-final-debug-36e951a.log` and `test/build/polish-final-release-36e951a.log`.

GitHub Actions run [24](https://github.com/Adeun-Ilemobola/Pinora_Templat/actions/runs/47268377364) exposed the strict firmware-host lint in ISS-0056. The firmware-host regression, protocol and legacy Windows job results in that run passed before the affected lint step. Final hosted status is tracked next to the Git receipt.

Physical programming and USB, SPP, LAN Wi-Fi and LiDAR bench verification remain pending under ISS-0046.

## Phase 5 RC.3 final gates

The RC.3 source archive is `dd3b97e0220c2059eff41b3f61bf0895f84f74c4`. With the same Windows toolchain and separate Cargo targets, `just check-ui`, `just build-ui`, `just test-all`, `just test-ui release`, and `just build-ui release` all passed. Native tests passed 64 per profile. Protocol passed 34 and firmware-host passed 151. All 17 workflow test doubles passed. Recipe dry runs covered explicit ESP32 port and release profiles, the hardware-free build, the flash-only no-monitor mode and legacy launch routing.

The exact staged executable initialized Direct3D 11.1 with the timed simulated launch and exited 0. The malformed timer exited 1. The interactive Windows check verified collapse and expansion, an uninterrupted connection status bar, and a 247-sample simulated LiDAR scan. Local logs are `test/build/polish-final-debug-dd3b97e.log`, `test/build/polish-final-release-dd3b97e.log`, and `test/build/polish-rc3-smoke`. The full command matrix above records the scope of cross-build and physical tests.

The release benchmark replay from the RC.3 source measured 21.28 ms ingest and 0.11 ms grid rebuild for 32,761 cells in 328 chunks, with 6,079 runs and 191 KiB retained grid memory. This is one run of the same synthetic fixture. The local output is `test/build/polish-final-lidar-benchmark-dd3b97e.log`.

Hosted [GitHub Actions run 26](https://github.com/Adeun-Ilemobola/Pinora_Templat/actions/runs/47271740972) finished successfully on the RC.3 delivery commit. Native GPUI format, mock orchestration, check, strict Clippy, test and build passed. The legacy Windows and protocol/firmware-host jobs passed, including protocol feature variants and both firmware-host profiles.

## Phase 6 & 7 — Native 3D LiDAR Point Map & Clear Scan Extension (`2026-12-04`)

Verified on Windows MSVC x86_64 (`cargo/rustc 1.99.1`, `gpui-kit 0.11.0`, locked with zero dependency additions, isolated target `test/build/polish-3d` subsequently cleaned). Zero edits to `protocol/`, `Firmware_Templates/`, or `UI/`.

| Check | Result |
|---|---|
| `cargo fmt --manifest-path UI_GPUI/Cargo.toml -- --check` | Pass (0 diffs) |
| `cargo clippy --manifest-path UI_GPUI/Cargo.toml --all-targets --locked -- -D warnings` | Pass (0 warnings) |
| Production hygiene scan (`UI_GPUI/src/`, excluding `#[cfg(test)]`) | `0` `.unwrap()`, `0` `.expect()`, `0` `#[allow(`, `0` `unsafe`, `0` `TODO`/`FIXME` |
| `cargo test --manifest-path UI_GPUI/Cargo.toml --locked` (debug) | **71/71 passed** (55 unit + 16 integration, including spherical math, camera/projection, Clear Scan stale-chunk unit tests, end-to-end headless 3D Point Map + ROI handoff + Clear Scan lifecycle, and responsive/5-palette/3-appearance 3D canvas sweep) |
| `cargo test --manifest-path UI_GPUI/Cargo.toml --release --locked` (release) | **71/71 passed** (55 unit + 16 integration) |
| `cargo build --manifest-path UI_GPUI/Cargo.toml --release --locked` | Pass (`pinora-studio.exe`) |
| `pwsh -NoProfile -File tests/workflow/esp32-workflow.Tests.ps1` | Pass (`16/16` workflow scenarios, exit 0) |
| Release 32,761-cell (328-chunk) LiDAR 2D + 3D benchmark | `ingest = 5.48 ms`, `grid_rebuild = 0.11 ms` (`191 KiB`), `cloud_rebuild = 0.58 ms` (`639 KiB`), `project_3d_avg = 0.20 ms/frame` (`24,385` visible pts), `clear_both = 0.05 ms`, `compressed_runs = 6,079` (`5.4×` quad reduction) |
| Live Windows Direct3D 11.1 visual capture (`pinora-studio.exe --simulate`, `PINORA_SMOKE_EXIT_MS=11000`) | Exit `0`; visually inspected `2264×1499` captures in `test/runs/polish-3d-2026-12-04/` (`01-lidar-heatmap-populated.png`, `02-lidar-3d-point-map.png`, `03-lidar-3d-orbited.png`, `04-lidar-3d-after-clear.png`) + `SMOKE_SUMMARY.md` |

Physical ESP32 hardware scan sweeps and radio/USB bench checks remain pending under `ISS-0046`.
