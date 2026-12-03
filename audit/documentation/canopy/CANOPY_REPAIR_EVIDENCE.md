# Operation CANOPY — Issue & Requirement Traceability Ledger

- **Operation ID**: `CANOPY-2026-12-03`

## CANOPY Issue-to-Verification Matrix (`ISS-0042`–`ISS-0046`)

| Issue ID | Severity | Baseline Observation | Assigned Phase | Changed Files | Verification Check & Result | Status |
|---|---|---|---|---|---|---|
| `ISS-0042` | Medium | Legacy `UI/` duplicates wire protocol in TS Zod + JSON-over-IPC + 9 fragmented Zustand stores | CANOPY 3 | `UI_GPUI/src/services/{line_classifier,session,mock_transport}.rs`, `UI_GPUI/src/state/{mod,registry,logs,auth}.rs`, `UI_GPUI/tests/{protocol_compat,session_lifecycle}.rs` | `cargo test --locked` (`38/38`, all 120 golden wire vectors + 9-family simulated session round-trip) | **Verified** |
| `ISS-0043` | Medium | Windows Classic SPP virtual COM ports require off-UI PnP `BTHENUM\*` discovery; firmware adds BR/EDR identity metadata | CANOPY 3 | `UI_GPUI/src/services/{bluetooth_ports,serial_transport,auth_link}.rs`, `UI_GPUI/src/state/mod.rs` | `bluetooth_ports` TTL cache unit test + `auth_link` HMAC signing tests PASS; physical BT board tracked under `ISS-0046` | **Verified** |
| `ISS-0044` | Medium | Legacy theme/sidebar in browser storage; paired keys in `%APPDATA%\com.owner.ui\device-keys.json` | CANOPY 2–3 | `UI_GPUI/src/settings/mod.rs`, `UI_GPUI/src/services/device_keys.rs`, `UI_GPUI/tests/protocol_compat.rs` | Settings round-trip/fallback + atomic key persistence/rollback/read-only legacy import tests PASS | **Verified** |
| `ISS-0045` | Medium | Missing Settings/multi-palette UI, paired-device management, Wi-Fi bind field, Servo pivot limits, Stepper `MoveToOrigin`, `parent_id` LiDAR child discovery | CANOPY 2, 4, 5 | `UI_GPUI/src/{theme/,pages/settings.rs,components/transport_card.rs,components/security_card.rs,components/modules/{servo,stepper}.rs,pages/logs.rs,state/registry.rs,pages/lidar.rs}` | `ui_smoke.rs` + `dashboard_and_logs_ui.rs` + `lidar_viz_and_bench.rs` + `integration_hardening.rs` PASS (`58/58` debug & release); packaged in `release/0.8.0-alpha-gpui-rc.1/` | **Verified** |
| `ISS-0046` | Low | Host Cargo cache `brotli-8.0.4` corrupt (blocks legacy Tauri test) & no physical ESP32 attached | Tracked (Env Limitation) | N/A | Documented in `CANOPY_TEST_REPORT.md`, `release/0.8.0-alpha-gpui-rc.1/TEST_REPORT.md`, and `UI_GPUI/README.md` manual hardware checklist | Open (Env Limitation) |
