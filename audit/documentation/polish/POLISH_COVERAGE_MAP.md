# Phase 0 coverage map

An inventory entry records review depth explicitly. Existing suites exercise selected behavior, while physical checks and additional interaction tests remain tracked. CANOPY FEAT-01–FEAT-21 remains the parity map.

| UI_GPUI path | Responsibility | Baseline evidence and depth | Gap or finding |
|---|---|---|---|
| Cargo.toml | Direct protocol dependency, host/test targets and release profile | Manifest, Cargo metadata and tree | Windows target verified; CI in Phase 1 |
| Cargo.lock | Resolved native GPUI and protocol dependency graph | Windows metadata and build | Extra platform caches unavailable offline |
| README.md | Developer, architecture and bench entry point | Source and command comparison | Update commands in Phase 1 |
| assets/icon.png | Application branding asset | Inventory | Window and candidate packaging visual check in Phase 5 |
| src/lib.rs | GPUI Kit initialization and key bindings | Source trace and headless | Check actual focus traversal in Phase 2 |
| src/main.rs | Native bootstrap, window bounds and smoke | Source trace and native RC window | ISS-0053 |
| src/app/mod.rs | Route and key actions | Source and navigation tests | Keyboard focus in Phase 2 |
| src/app/shell.rs | Retained pages, theme, header, footer and scroll | Source trace, native and headless | ISS-0048 |
| src/components/mod.rs | Component exports | Inventory | Interfaces verified in callers |
| src/components/module_card.rs | Shared module presentation | Callers and simulated tests | Long names and disabled feedback in Phase 2 |
| src/components/modules/mod.rs | Typed module widget exports | Inventory | Module family coverage below |
| src/components/modules/button.rs | Button telemetry card | Simulated family verification | Physical reference in ISS-0046 |
| src/components/modules/imu.rs | IMU values and scale | Simulated family verification | Units and live reading comparison in Phase 3 |
| src/components/modules/led.rs | LED brightness and toggles | Simulated family verification | Rapid input and error handling in Phase 3 |
| src/components/modules/rangefinder.rs | Rangefinder status and mode controls | Parser and simulated family verification | Parent control and unit review in Phase 3 |
| src/components/modules/remote_receiver.rs | Remote receiver labels/telemetry | Unit and simulated family verification | Physical reference in ISS-0046 |
| src/components/modules/rfid.rs | RFID memory inputs and mode | Parser and simulated family verification | Bad input and rejection in Phase 3 |
| src/components/modules/servo.rs | Servo limits, angle and position | Parser and simulated family verification | Parent control and telemetry review in Phase 3 |
| src/components/modules/stepper.rs | Multi-turn controls and origin | Parser and simulated family verification | Actual focus and rejection in Phase 3 |
| src/components/pivot_slider.rs | Retained servo slider and geometry | Math unit tests and callers | Keyboard/pointer timing in Phase 2/3 |
| src/components/security_card.rs | Auth status and pairing actions | Settings/dashboard callbacks and AuthLink tests | Key actions scoped to session in ISS-0049 |
| src/components/stats_card.rs | ESP32 stats and empty state | Source and native Dashboard | Long values and wrap in Phase 2 |
| src/components/stepper_dial.rs | Dial geometry and event widget | Unit tests and simulated family verification | Pointer/focus checks in Phase 2/3 |
| src/components/transport_card.rs | Retained selectors, drafts and transport actions | Source trace and simulated Dashboard | ISS-0050, real devices in ISS-0046 |
| src/lidar/mod.rs | LiDAR module exports | Inventory | Viewport and geometry below |
| src/lidar/geometry.rs | ROI, cell transforms, range grid and run compression | Unit suite and synthetic full sweep | Comparable release benchmark in Phase 4 |
| src/lidar/viewport.rs | Canvas, hit tests and wheel/pan/keyboard | Source symbols and headless interaction | Native canvas and pointer review in Phase 2/3 |
| src/pages/mod.rs | Shared page headers | Source trace and live routes | ISS-0048 |
| src/pages/dashboard.rs | Transport, system info, security and retained module grid | Source trace, live and headless | Large module counts and width in Phase 2/3 |
| src/pages/lidar.rs | Scan controls, ROI inputs, servo children and empty/partial states | Source trace, disconnected native and simulated tests | Maintainer's dirty home-action edit preserved |
| src/pages/logs.rs | Protocol/console views, filters, detail, export | Source trace, native and headless | ISS-0048, ISS-0051, ISS-0052 |
| src/pages/settings.rs | Palette, appearance and preferences settings | Source trace and native and headless Settings | ISS-0048, ISS-0050, restart validation in Phase 3 |
| src/services/mod.rs | Transport event and port boundaries | Source symbols and caller trace | Event backlog review in Phase 4 |
| src/services/auth_link.rs | Mutual auth, signed commands and provisioning rules | Unit, loopback and golden fixtures | Physical links in ISS-0046 |
| src/services/bluetooth_ports.rs | Windows outgoing SPP search and TTL | Cache tests and application startup | Physical SPP in ISS-0046 |
| src/services/device_keys.rs | Atomic key store, local forget and legacy import | Unit and integration | Key action pending checks in ISS-0049 |
| src/services/line_classifier.rs | Frame classification and log boundary | Unit plus 120 golden vectors | Preserve secret handling |
| src/services/mock_transport.rs | Deterministic HMAC and full device simulation | Unit and headless end-to-end | Native connected capture in Phase 3 |
| src/services/serial_transport.rs | USB/BT workers, reset, framing and I/O | Source trace and protocol tests | Physical and missing-port behavior in Phase 3/ISS-0046 |
| src/services/session.rs | Active runtime replacement, shutdown and dispatch | Source trace and simulated lifecycle | ISS-0049 |
| src/services/wifi_transport.rs | Listener/peer lifecycle and mutual HMAC | Source trace and local TCP loopback | Real ESP32 in ISS-0046 |
| src/settings/mod.rs | JSON persistence, defaults and fallback | Source trace and round-trip/corrupt unit tests | Draft synchronization ISS-0050 |
| src/state/mod.rs | Authoritative state, queue, discovery and drain | Source trace and integration | ISS-0049, ISS-0050 |
| src/state/auth.rs | Command eligibility and status summary | Unit tests and UI caller trace | Preserve port-specific restrictions |
| src/state/logs.rs | Bounded protocol and console storage | Unit, export schema and 100k rollover | ISS-0051, ISS-0052 |
| src/state/registry.rs | Typed module and LiDAR registration/events | Registry unit and session tests | Physical geometry in ISS-0046 |
| src/theme/mod.rs | Global theme application and appearance tracking | Caller trace and headless appearance | Native OS appearance event in Phase 2 |
| src/theme/palettes.rs | Light/dark semantic palette tokens | Token tests and palette switching | Contrast checks in Phase 2 |
| tests/dashboard_and_logs_ui.rs | Dashboard/modules/logs headless interaction | Executed debug | Additional navigation/filters in Phases 2/3 |
| tests/integration_hardening.rs | Partial LiDAR/teardown, keyboard, layouts | Executed debug | Live checks continue in Phases 2/3 |
| tests/lidar_viz_and_bench.rs | Simulated scan/ROI/zoom and full-sweep benchmark | Executed debug | Maintainer's dirty test preserved |
| tests/protocol_compat.rs | Wire parity, legacy keys and edge frames | Executed debug | Keep all 120 vectors |
| tests/session_lifecycle.rs | Full module simulation and bounded histories | Executed debug | Add stale worker checks for ISS-0049 |
| tests/ui_smoke.rs | Theme, preferences and shell navigation tests | Executed debug | Actual OS/GPU verification separate |

| Related paths | Baseline and depth | Gap or finding |
|---|---|---|
| justfile, README.md, .github/workflows | Recipe/caller inventory and dry runs. CI YAML inspected. | ISS-0047 |
| Firmware_Templates/.cargo/config.toml, manifest, toolchain, build.rs | Exact ESP target and config inspected. Frozen cargo check passed. | C-10/C-17 and ISS-0014 |
| protocol, tests/firmware-host | Shared manifest, v2 wire/framing and auth interfaces. Full baseline host suites. | Protected paths retained. |
| UI | Legacy comparison via route, transport and component source inventory and CANOPY feature matrix. | Physical and cache limitations in ISS-0046. |
| release/0.8.0-alpha-gpui-rc.1 | Existing native exe and receipt used for visual baseline. | Phase 5 distinct local candidate if gates pass. |
| CANOPY and MERIDIAN audit records | Historical reports, compatibility, prior limitations, decisions and Git compared with current checkout. | Upstream and dependency discrepancy reconciled. |

## Final re-audit scope

- All native source and test files remain mapped above. Follow-up work exercised the simulated Dashboard and all four routes, resize and scaling events, palette focus, transport generation replacement, authenticated local TCP, USB versus SPP inventory classification, preserved Settings drafts, bounded histories, export collisions, and synthetic LiDAR.
- Windows captures cover default geometry in live simulation. Automated resize and DPI coverage is independent of the captures. Native appearance switching was observed, while OS-wide theme transitions and every popup/theme combination were outside the live capture sweep.
- Actual USB, SPP, ESP32 LAN authentication, Wi-Fi peer behavior against firmware, and LiDAR mechanics remain the supervised physical gate. Legacy UI is retained as a reference and its older cache issue is tracked in ISS-0046.
