# Operation CANOPY — Phase 6 Runtime Smoke & Hardening Summary

- **Operation ID**: `CANOPY-2026-12-03`
- **Date**: `2026-12-03`
- **Target Binary**: `test/build/canopy/debug/pinora-studio.exe` (`pinora-studio 0.8.0-alpha`, `gpui-kit 0.11.0`, `pinora-protocol` v2)
- **Host Environment**: Windows (`x86_64-pc-windows-msvc`), `Intel(R) UHD Graphics`, `Direct3D 11.1`, `DirectWrite` (`Segoe UI`)

## 1. Live Windows Graphical Smoke Run

- **Launch Mode**: Real native Windows graphical window (`1296×859` outer frame, title `"Pinora Studio"`) launched with `PINORA_SMOKE_EXIT_MS=4500`.
- **Exit Code**: `0` (clean exit after smoke timer).
- **Direct3D / Asset Health**:
  - `gpui_windows::direct_write`: `Use Segoe UI as UI font.`
  - `gpui_windows::directx_devices`: `Using GPU: Intel(R) UHD Graphics` / `Created device with Direct3D 11.1 feature level.`
  - Zero missing Lucide SVG or icon asset errors (`gpui_kit::assets::AllAssets`).
  - Sandbox desktop note: `gpui_windows` logged two harmless `unable to get cursor position: Access is denied. (0x80070005)` messages due to non-interactive Win32 desktop session restrictions; D3D11 rendering and clean shutdown were unaffected.
- **Visual Screenshot Inspection** ([dashboard-live.png](dashboard-live.png), captured via Win32 `PrintWindow(hwnd, hdc, PW_RENDERFULLCONTENT=2)`, `60,746` bytes, `85` distinct sampled colors):
  - Crisp dark-mode **Pinora Sage** native window with `Pinora.` sidebar header, `Dashboard / Logs / LiDAR / Settings` navigation, and `Disconnected` footer status.
  - Top header displaying `Dashboard` breadcrumb, `Pinora Sage` palette badge, and `System (Dark)` appearance toggle.
  - `Transport` card live-rendered with `USB Serial`, `Bluetooth SPP` (real Windows PnP `BTHENUM\*` discovery auto-populated host paired port `COM7`), `Wi-Fi TCP`, and opt-in `Simulated` mode. No hardware connection was initiated.
  - `ESP32 statistics` standby card, `Hardware modules` empty state, and bottom `StatusBar` (`Disconnected | USB Serial | Auth: Idle`) rendered with balanced alignment and legible contrast.

## 2. Automated Verification Gate (CANOPY 6)

| Check | Command | Exit | Result |
|---|---|---|---|
| Rustfmt | `cargo fmt --manifest-path UI_GPUI/Cargo.toml -- --check` | `0` | Pass (0 diffs) |
| Unit & Integration Suite | `CARGO_TARGET_DIR=test/build/canopy cargo test --manifest-path UI_GPUI/Cargo.toml --locked` | `0` | **58 passed, 0 failed** (44 unit + 1 `dashboard_and_logs_ui` + 2 `integration_hardening` + 2 `lidar_viz_and_bench` + 4 `protocol_compat` + 2 `session_lifecycle` + 3 `ui_smoke`) |
| Clippy (all targets) | `CARGO_TARGET_DIR=test/build/canopy cargo clippy --manifest-path UI_GPUI/Cargo.toml --all-targets --locked -- -D warnings` | `0` | Pass (**0 warnings**) |
| Safety & Hygiene Audit | Source inspection across `UI_GPUI/src/` (non-test production code) | `0` | **0** `.unwrap()`, **0** `.expect(`, **0** `#[allow(...)]` attributes |

## 3. Hardening Coverage (`UI_GPUI/tests/integration_hardening.rs`)

1. `disconnect_mid_scan_recovers_cleanly_and_partial_lidar_shows_notice`: connects to signed `MockTransport`, starts a chunked LiDAR scan, disconnects mid-scan, verifies clean session/registry reset, injects a partial LiDAR registration lacking child modules and confirms accessible `Role::Alert` notice (`lidar-partial-notice`), then reconnects cleanly.
2. `keyboard_shortcuts_and_responsive_viewports_work_across_all_routes_and_themes`: exercises real keyboard shortcuts (`Ctrl+1..4`, `Ctrl+B`, `Ctrl+Shift+T`) and renders every route (`Dashboard`, `LiDAR`, `Logs`, `Settings`) across `800×600`, `1280×800`, and `1440×900` viewports in both Light (`PinoraSage`) and Dark (`CobaltTelemetry`) themes without panics or layout assertion failures.
