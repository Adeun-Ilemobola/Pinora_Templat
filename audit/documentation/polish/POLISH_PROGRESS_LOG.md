# POLISH progress

## 2026-12-03 — Phase 0

- Confirmed the expected migration branch and upstream at CANOPY Phase 7. Recorded baseline trees and SHA-256 of the seven pre-existing changes.
- Resolved version discrepancy with Windows-target Cargo metadata and Cargo.lock. Read CANOPY architecture, feature parity, protocol, theme, LiDAR, test and handoff records as historical evidence.
- Inspected the legacy developer entry points and the active ESP-IDF toolchain and runner. Traced shell, transport, state, LiDAR and log flows, with review depth by module in the coverage map.
- Ran locked build/test diagnostics and opened the hashed CANOPY binary for a native visual baseline. Recorded sandbox loopback failures separately from product findings.
- Assigned scoped repairs and follow-up verification across Phases 1–5. No product source was edited in this phase.

## 2026-12-03 — Phase 1

- Implemented native and legacy recipe groups, separate compile-only and flash-and-run workflows, a no-I/O prerequisite check and a native Windows CI job.
- Verified actual ESP-IDF artifacts and mirrored cargo-espflash's artifact selection while moving serial open after the firmware build. Validated no-device, multi-device, Bluetooth exclusion, re-enumeration, failure propagation and command order with mocks.
- Verified the firmware and native builds and a timed native launch. The pre-existing work hashes matched before checkpoint staging. See the test report for host and mock scope.

## 2026-12-03 — Phase 2

- Corrected overflowing shell status and sidebar elements, kept route scroll scopes independent, and made palette selection keyboard-interactive. The log display now scales with the viewport and uses a smaller empty state.
- Gave the LiDAR map a square, responsive viewport and visible keyboard focus. Verified simulation from the real app with a running scan and protocol traffic.
- Replaced the prior headless resize call with the platform resize simulation so the sweep exercises the requested sizes. All five targeted integration and smoke tests, formatting, native checks and strict Clippy passed.

## 2026-12-03 — Phase 3

- Bound open, disconnect, rediscovery, command, pairing, and key-clear actions to the selected transport generation. The Wi-Fi peer gate rejects obsolete writes after a peer replacement and keeps telemetry and authentication events ordered.
- Kept Dashboard mode, baud, and untouched Wi-Fi values synchronized with preferences. An edited draft remains independent. Wi-Fi port validity updates as the user types, and the connection button can cancel an in-flight open.
- Moved JSON encoding and writes to a worker. Export takes a point-in-time history snapshot and claims a new output filename with exclusive creation.

## 2026-12-03 — Phase 4

- Pruned expanded log rows when the bounded history evicts records or is cleared. Retained expanded rows stay open.
- Made native startup fail closed until GPUI successfully creates the window. Invalid smoke settings fail immediately with a non-zero exit status.
- Replaced competing scan callbacks with one coherent background refresh. Recorded the newly found discovery race as ISS-0054.

## 2026-12-03 — Phase 5 re-audit

- Found and corrected ISS-0055, where a Bluetooth or unidentified COM port could enter USB mode. Verified the explicit USB identity check on the open path and kept the outgoing SPP PnP selection separate.
- Re-ran the workflow scenarios as a separate PowerShell process. The last expected mock failure had left exit code 21 even though the assertions passed. The runner now returns 0 after all 17 scenarios pass and still terminates on assertion errors.
- The clean-source native, protocol and firmware-host suites passed. Final host logs corrected the earlier 142-test firmware-host tally to 151.
- Hosted CI found a redundant Copy clone in the firmware-host test. Removed the call, retained the strict gate, and verified all eight affected assertions. See ISS-0056.
- Verified all 64 native tests again in release. The final production build initialized Direct3D 11.1 and exited 0 under the 1,400 ms simulated smoke. The malformed timer exited 1.
- Assembled and verified the five-entry manifest for the separate local RC.2 candidate. Recorded the reproducible archive inputs and the supervised bench handoff.
- Retried compact navigation on RC.2, found the clipped connection card, and repaired it under ISS-0057. Extended the existing headless navigation assertion to exercise the card through collapse and expansion.
- Replayed the full local acceptance suite from the RC.3 source archive. The staged executable passed the Windows startup checks, displayed connection status in both navigation layouts, and rendered 247 simulated LiDAR samples. The five-entry manifest verified.

## 2026-12-04 — Phase 6 & Phase 7 (Native 3D LiDAR Point Map & Clear Scan Extension)

- Researched existing LiDAR data structures, firmware spherical scan conventions (`pivot_x`, `pivot_y`, `distant` in mm), and installed `gpui-kit 0.11.0` rendering primitives (`canvas`, `paint_quad`, `PathBuilder::stroke` + `paint_path`). Documented architecture, coordinate assumptions, ROI handoff, and stale-chunk Clear Scan policy in `LIDAR_3D_POINT_MAP_DESIGN.md` and `DECISIONS.md` (`DEC-P08`–`DEC-P11`).
- Implemented pure Rust 3D reconstruction, shared `RangeGrid -> PointCloud` cache, perspective `OrbitCamera`, near-plane line clipping, and O(N) 256-bucket depth-ordered `ProjectionScratch` in `UI_GPUI/src/lidar/point_cloud.rs` plus `LidarVisualizationMode` in `UI_GPUI/src/lidar/mod.rs`.
- Implemented native GPUI `PointMapViewport` (`UI_GPUI/src/lidar/point_map_viewport.rs`) with left-drag orbit, right/middle/Shift-drag pan, scroll & button zoom, keyboard shortcuts, `S/M/L` point sizing, `Fit`, `Reset camera`, X/Y/Z axes, origin marker, `1 m` reference grid, 3D spherical ROI frustum + ROI point emphasis, hover inspection readout, empty/scanning state, and shared 40-band legend.
- Unified `LidarPage` around one shared `Rc<RefCell<RangeGrid>>` feeding both `LidarViewport` and `PointMapViewport`, added the visualization mode toolbar (`Heatmap` / `3D Point Map`), wired automatic `PointMap -> Heatmap` handoff on ROI activation, and added dedicated `Clear Scan` (`AppCommand::ClearLidarScan` → `ModuleHandler::clear_lidar_scan` → `LidarState::clear_scan` with `awaiting_new_scan` stale-chunk guard, disabled while scanning).
- Verified `71/71` debug & release native tests, `0` Clippy warnings, `0` production hygiene hits, `16/16` workflow tests, 32,761-point 3D release benchmark (`0.20 ms/frame`), and visually inspected 4 live Windows Direct3D 11.1 captures in `test/runs/polish-3d-2026-12-04/` (iterating default camera distance and above-the-fold canvas sizing after inspecting the initial captures).
- Removed disposable `test/build/polish-3d` build directory (`13.81 GiB` reclaimed) and reconciled Operation POLISH records.
