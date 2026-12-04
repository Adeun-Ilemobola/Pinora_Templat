# POLISH requirements

| ID | Outcome | Regression links | Gate |
|---|---|---|---|
| REQ-P001 | Record actual branch, dependencies, coverage and protected hashes | REQ-C001–C004 | Phase 0 evidence and remote receipt |
| REQ-P002 | Root native build, run, check and test commands with profiles | FEAT-01–21 | Phase 1 command tests and actual native compile |
| REQ-P003 | Explicit ESP32 flash and launch workflow with port validation and preserved ESP-IDF artifacts | C-10, C-17, ISS-0014 | Phase 1 orchestration tests and hardware-free firmware build |
| REQ-P004 | Hardware-free CI and independently callable legacy recipes | REQ-C017–C020 | Phase 1 recipe and workflow checks |
| REQ-P005 | Responsive GPUI pages, legible semantic colors, stable focus and layout | FEAT-01–04, 18–21 | Phase 2 before/after evidence at feasible sizes and palette checks |
| REQ-P006 | Transport selection, auth, session lifetime and user feedback follow active state | FEAT-05–10 | Phase 3 deterministic regression, simulated and Wi-Fi loopback |
| REQ-P007 | Module controls, settings persistence, Logs, console and LiDAR remain usable | FEAT-11–21 | Phase 3 offline regression and explicit hardware disposition |
| REQ-P008 | Retained state and render, event and storage costs remain bounded | REQ-C010, C015–C017 | Phase 4 representative workload comparison and strict Clippy |
| REQ-P009 | Final re-audit, version and protected-path verification, local candidate if eligible | REQ-C018–C020 | Phase 5 full suite, Windows smoke and GitHub checkpoint |
| REQ-P010 | Derive 3D Cartesian Point Map directly from authoritative LiDAR `RangeGrid` spherical measurements `(pivot_x, pivot_y, distant_mm)` with zero protocol/firmware edits and explicit assumptions | REQ-C015, FEAT-17 | Phase 6 spherical unit tests and design record |
| REQ-P011 | Interactive native GPUI 3D Point Map viewport: perspective camera, mouse orbit/pan/zoom, Reset Camera, Fit-to-Data, X/Y/Z axes, reference grid & origin, configurable point size, distance coloring, theme tokens, hover inspection, and responsive resize | REQ-C015, REQ-P005 | Phase 6–7 camera/projection tests, headless GPUI checks, and live Windows capture |
| REQ-P012 | Seamless `LidarVisualizationMode::{Heatmap, PointMap}` switching preserving scan data, configuration, ROI, connection, and Point Map camera framing | REQ-C015, REQ-P007 | Phase 6–7 headless GPUI mode-switching and active-scan tests |
| REQ-P013 | Activating ROI from Point Map auto-switches to Heatmap with ROI editing enabled, preserves data & camera, exits ROI editing on return without deleting ROI, and highlights the exact selected ROI in 3D | REQ-C015, ISS-0020 | Phase 6–7 ROI handoff & 3D ROI containment tests |
| REQ-P014 | Dedicated Clear Scan control (`AppCommand::ClearLidarScan`) clearing both Heatmap & Point Map via one authoritative mutation, preserving config/ROI/connection/mode/camera, and blocking stale chunks via `awaiting_new_scan` | REQ-C015, REQ-P008 | Phase 6–7 Clear Scan unit & headless GPUI lifecycle tests |
| REQ-P015 | Verified 32,761-point 3D Point Map performance benchmark, full debug/release regression pass, live Windows Direct3D 11.1 evidence, reconciled docs, and pushed Git checkpoints | REQ-P008, REQ-P009 | Phase 7 benchmark, full test suite, visual capture, and remote receipt |

## Acceptance evidence

| Requirements | Result |
|---|---|
| REQ-P001 | Recorded the verified CANOPY starting SHA, locked dependency resolution, protected tree hashes and original file fingerprints. |
| REQ-P002–P004 | Exercised normal native commands, parsed the built ESP32 image's partition table, passed 17 mocked workflow cases, and verified the legacy and native CI paths. |
| REQ-P005 | Verified real Windows captures and headless viewport, theme, keyboard and scaling coverage. |
| REQ-P006–P007 | Verified settings, authentication, generation and peer ownership, module controls, export and LiDAR under loopback, simulation and targeted tests. Physical ESP32 and LiDAR remain in ISS-0046. |
| REQ-P008 | Verified history eviction and event draining in the code and tests. The 32,761-cell LiDAR benchmark retained its previous memory and run count. |
| REQ-P009 | Passed the final host test matrix, staged RC.2 startup and checksum checks. Git evidence is recorded in the checkpoint ledger. |
| REQ-P010 | Implemented `spherical_to_cartesian`, `PointCloud::rebuild_from_grid`, and shared `Rc<RefCell<RangeGrid>>` data pipeline (`UI_GPUI/src/lidar/point_cloud.rs`, `LIDAR_3D_POINT_MAP_DESIGN.md`) with zero protocol/firmware edits and 4 unit tests verifying axes, `0 mm` readings, and deduplication. |
| REQ-P011 | Built native GPUI `PointMapViewport` (`UI_GPUI/src/lidar/point_map_viewport.rs`) with perspective `OrbitCamera`, mouse orbit/pan/scroll zoom, keyboard navigation, `S/M/L` point sizing, `Fit`, `Reset camera`, X/Y/Z axes, `1 m` grid, origin marker, 40-band distance colors, hover inspection, theme tokens, responsive sizing across `800×600..1920×1080`, and live Direct3D 11.1 captures. |
| REQ-P012 | Added `LidarVisualizationMode::{Heatmap, PointMap}` toolbar selector in `LidarPage`; verified headless and live Direct3D switching preserves scan data, ROI, connection, and 3D camera framing. |
| REQ-P013 | Wired toolbar `Select ROI` and `ROI selection mode` switch to auto-switch `PointMap -> Heatmap` with `roi_mode = true`, exit ROI editing on return without deleting ROI, and render exact pivot ROI point emphasis + spherical 3D ROI frustum wireframe. |
| REQ-P014 | Added `AppCommand::ClearLidarScan`, `ModuleHandler::clear_lidar_scan`, `LidarState::clear_scan`, `awaiting_new_scan` stale-chunk guard, and dedicated `lidar-clear-scan` button disabled during `ScanState::Scanning`; verified immediate clear across both viewports with zero hardware commands. |
| REQ-P015 | Verified `71/71` debug & release native tests, `0` Clippy warnings, `0` prod hygiene hits, `16/16` workflow tests, 32,761-point release 3D benchmark (`0.20 ms/frame`), live Windows Direct3D 11.1 visual captures (`test/runs/polish-3d-2026-12-04/`), build cleanup (`13.81 GiB` reclaimed), and pushed Git checkpoints. |

See the [test report](POLISH_TEST_REPORT.md), [workflow](BUILD_WORKFLOW.md), [repair evidence](POLISH_REPAIR_EVIDENCE.md) and [checkpoint ledger](GIT_CHECKPOINTS.md).
