# Operation CANOPY — Phase 0 Audit Report

- **Operation ID**: `CANOPY-2026-12-03`
- **Mode**: `AUDIT + CHANGE PLANNING` (`AUTONOMOUS`)
- **Target Scope**: Native Rust desktop migration from `UI/` (preserved read-only) to `UI_GPUI/` using GPUI Kit `0.12.0` and shared `pinora-protocol` crate.
- **Repository Root**: `c:\Dev\Pinora\Pinora_Templat`
- **Baseline Commit**: `main` @ `b4911cee6fb36bb2b2806b9d0b4caa6def2ab93a` (branched to `feature/ui-gpui-migration`)

## 1. Executive Summary

Pinora (`0.8.0-alpha`) is a well-structured ESP32 hardware control workspace recently hardened by Operation MERIDIAN (`MERIDIAN-2026-11-28`, `ISS-0001`–`ISS-0041`). Its wire protocol (`pinora-protocol` v2) is already cleanly decoupled from both ESP-IDF and Tauri, making it directly consumable by a native Rust GPUI desktop application.

Key audit findings driving the migration architecture:
1. **Eliminable dual-runtime complexity (`ISS-0042`)**: The legacy `UI/` splits every message across Tauri IPC (`invoke`/`listen`), JSON re-serialization, handwritten TypeScript Zod schemas duplicating `pinora-protocol`, and Zustand slice + vanilla store layering. Direct Rust integration in `UI_GPUI/` eliminates the entire IPC/Zod bridge while preserving exact wire compatibility.
2. **Transport & Bluetooth Classic SPP specifics (`ISS-0043`)**: Windows `serialport` often classifies Classic SPP virtual COM ports as `Unknown`. The proven Windows PnP `BTHENUM\*` (excluding `_LOCALMFG&0000\`) query with `CREATE_NO_WINDOW` and 10 s TTL cache must be preserved off the UI thread. Uncommitted firmware edits in `Firmware_Templates/` add BR/EDR CoD (`0x880510`), EIR, and SDP DIP (`0x1200`) metadata; `UI_GPUI/` conforms seamlessly without touching `Firmware_Templates/`.
3. **Persistence & key migration (`ISS-0044`)**: Legacy paired-device HMAC keys live in `%APPDATA%\com.owner.ui\device-keys.json`; theme and sidebar state live in WebView `localStorage`/cookies. `UI_GPUI/` introduces atomic JSON settings persistence (`%APPDATA%\PinoraStudio\settings.json`) plus read-only first-run import of legacy `device-keys.json` (never modifying legacy files).
4. **Recoverable legacy UX gaps (`ISS-0045`)**: Legacy UI omitted a Settings/Appearance view, multi-palette theming, paired-device management (`list_paired_devices`/`forget_device_key`), Wi-Fi bind-address field, Servo pivot limit inputs, Stepper `MoveToOrigin`, and `parent_id`-based LiDAR child discovery. All are cleanly resolved in `UI_GPUI/` while preserving full backward compatibility.
5. **Baseline verification environment (`ISS-0046`)**: `protocol` (34/34), `tests/firmware-host` (142/142), and `UI` `bun test` (189/189) all pass on the baseline. `UI/src-tauri` `cargo test --locked` failed solely due to a corrupted extracted `brotli-8.0.4` crate in the host Cargo registry cache (`static_dict_lut.rs` missing — Tauri transitive dependency). `UI_GPUI/` does not depend on Tauri or `brotli`. No physical ESP32 hardware is attached; hardware-in-the-loop tests are honestly tracked as pending.

## 2. Focused Audit Pass Summary

| Pass | Findings & Classification |
|---|---|
| **Correctness** | **Observed**: Protocol v2 wire contracts (`C-01`–`C-08`) and 120 golden fixtures verified directly. Legacy `LidarPage.tsx` hardcodes child lookup names `servo_x`/`servo_y`/`rangefinder` instead of inspecting `parent_id` (`ISS-0045`). |
| **Security & Privacy** | **Observed**: Device HMAC keys stay out of UI logs and debug output; radio links reject `AuthMessage::Key`; USB serial is the sole provisioning link; Wi-Fi token uses constant-time comparison with 5 s overall deadline (`MAX_PENDING_AUTH = 4`). No credentials exist in tracked files (`protocol/src/wifi_config.rs` is git-ignored). |
| **Reliability & Data Integrity** | **Observed**: Legacy `serial_transport.rs` and `wifi_transport.rs` already solved generation-tagged link slots, drop cleanup, rollback on nonce/write failure, and 8 KiB `LineFramer` bounds during MERIDIAN. `UI_GPUI/` adopts all of these invariants directly. |
| **Performance** | **Observed**: Log history bounded to 5,000 entries with batched appends; LiDAR canvas uses 181×181 angular grid (`32,761` cells). Native GPUI `v_virtual_list` and sparse populated-cell GPU `canvas` rendering eliminate DOM overhead. |
| **UI / UX & Accessibility** | **Observed**: Legacy `UI/src/index.css` defines a cohesive warm organic sage brand theme (`#efefeb`/`#505f4c` light, `#101211`/`#d0d8c3` dark) with Geist + JetBrains Mono. Missing dedicated Settings view, System/Light/Dark + multi-palette controls, and Device Console tab (`espConsole` only logged to `console.debug`). |
| **Build, Tooling & Dependencies** | **Observed**: `rustc 1.99.1` / `cargo 1.99.1` on `x86_64-pc-windows-msvc`. `gpui-kit 0.12.0` (pinning `gpui-pre =0.3.15`, `gpui-component 0.12.0`, `gpui-base 0.12.0`, `gpui-kit-assets 0.12.0`, including `test-support`) is cached and verified directly from crates.io archive. |

## 3. CANOPY Issue Summary (Starting at `ISS-0042`; MERIDIAN `ISS-0001`–`ISS-0041` Preserved)

| Severity | Open (CANOPY) | Verified (MERIDIAN) | Partially Fixed (MERIDIAN) |
|---|---|---|---|
| Critical | 0 | 2 | 0 |
| High | 0 | 10 | 0 |
| Medium | 4 (`ISS-0042`–`ISS-0045`) | 22 | 1 (`ISS-0036`) |
| Low | 1 (`ISS-0046`) | 6 | 0 |
| **Total** | **5 Open** | **40 Verified** | **1 Partial** |

## 4. Highest Migration Risks & Mitigations

1. **GPUI Kit `0.12.0` API drift vs online examples** → Mitigated by inspecting exact `gpui-component-0.12.0` / `gpui-kit-0.12.0` source in Cargo registry before coding and running Phase 1 compile + headless `#[gpui_kit::test]` smoke test first.
2. **Blocking UI thread during COM/BT/Wi-Fi I/O** → Mitigated by keeping all `serialport`, `TcpListener`, and Windows PowerShell PnP queries on dedicated worker threads / `background_executor()`, communicating over bounded channels to `AppState`.
3. **Window/view lifetime hazards in async callbacks** → Mitigated by holding `Subscription` handles on views, using `WeakEntity` in spawned tasks, and never creating retained `Entity` widget state inside `render()`.
4. **Hardware unavailability during autonomous run** → Mitigated by 120-vector golden wire tests, loopback TCP tests, deterministic in-process `MockTransport` running real `DeviceSession` + `LineFramer`, and explicit pending status for live ESP32 bench checks.
