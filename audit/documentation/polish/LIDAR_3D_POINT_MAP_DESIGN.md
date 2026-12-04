# Operation POLISH — Native 3D LiDAR Point Map & Clear Scan Design

- **Operation**: `POLISH-2026-12-03` (Extension Phases **6** & **7**)
- **Date**: `2026-12-04`
- **Starting Revision**: `0eede923f304b2a4d2aa749a794765989a97dd3f` (`feature/ui-gpui-migration`)
- **Scope**: `UI_GPUI/` and `audit/documentation/polish/` only. **Zero** modifications to `protocol/`, `Firmware_Templates/`, or `UI/`.

---

## 1. Existing Data & Coordinate Investigation

### Authoritative Wire Measurement (`protocol/src/module/lidar.rs`)
Each firmware scan sample arrives via `LidarEvent::PointMap { max_chunk, curr_chunk, map: Vec<RangPoint> }`:
- `x: i32` — Horizontal pan servo pivot angle (`servo_x`, Channel C1) in integer degrees **`-90°..=+90°`**.
- `y: i32` — Vertical tilt servo pivot angle (`servo_y`, Channel C0) in integer degrees **`-90°..=+90°`**.
- `distant: u16` — VL53L1X time-of-flight radial distance **`r`** in **millimeters** (`0..=4000+ mm`, with `0 mm` being a valid reading distinct from missing/unmeasured cells).
- Unmeasurable points are skipped by firmware and remain `None` in `RangeGrid` (`181 × 181 = 32,761` maximum cells).

### Shared Data Pipeline (Zero Duplication)
```text
LidarEvent::{PointMap, ScanState, Roi, Target}
    │
    ▼
LidarModule / LidarState (single authoritative dataset: chunks, points, points_revision, awaiting_new_scan)
    │
    ▼
RangeGrid (181×181 deduplicated measurement grid, ~191 KiB fixed buffer)
 ├──► LidarViewport (2D Heatmap: RangeRun scanline quads, 2D ROI editor, click-to-move)
 └──► PointCloud (cached 3D Cartesian cloud derived directly from RangeGrid)
        └──► PointMapViewport (3D Point Map: OrbitCamera, perspective projection, O(N) depth buckets)
```

Both visualizations consume the exact same authoritative `LidarState` (`points_revision`) through `RangeGrid`—never from rendered Heatmap pixels or duplicated stores.

### Exact Spherical-to-Cartesian Coordinate Conversion
For every populated `RangeGrid` cell with pivot `(pivot_x, pivot_y)` and radial distance `distance_mm`:
- Radial distance in meters: `r = distance_mm as f32 / 1000.0`
- Azimuth (horizontal pan matching Heatmap left-to-right orientation when looking forward along `+Z`):
  `az = (-pivot_x as f32).to_radians()`
  - `pivot_x = +90°` (Heatmap left edge `gx = 0`) → `az = -90°` → `-X` (left)
  - `pivot_x = 0°` (Heatmap center `gx = 90`) → `az = 0°` → `+Z` (straight forward)
  - `pivot_x = -90°` (Heatmap right edge `gx = 180`) → `az = +90°` → `+X` (right)
- Elevation (vertical tilt matching Heatmap bottom-to-top orientation):
  `el = (pivot_y as f32).to_radians()`
  - `pivot_y = +90°` (Heatmap top edge `gy = 0`) → `el = +90°` → `+Y` (up)
  - `pivot_y = -90°` (Heatmap bottom edge `gy = 180`) → `el = -90°` → `-Y` (down)
- 3D Sensor Frame (meters, origin at sensor pivot):
  - `x = r * cos(el) * sin(az)` (Right)
  - `y = r * sin(el)` (Up)
  - `z = r * cos(el) * cos(az)` (Forward optical boresight)

### Disclosed Physical Modeling Assumptions & Limitations
1. **Zero-offset pivot origin**: Assumes pan and tilt axes intersect at `(0, 0, 0)` with zero mechanical lever-arm offset to the VL53L1X lens (the protocol does not transmit physical bracket offsets).
2. **Open-loop hobby servos**: `pivot_x` and `pivot_y` represent the commanded PCA9685 servo angles rather than closed-loop encoder telemetry.
3. **Exact non-fabricated geometry**: Every 3D point derives strictly from measured `(pivot_x, pivot_y, distant)`. Missing cells emit no points; `0 mm` maps accurately to `(0, 0, 0)`.

---

## 2. GPUI Rendering Approach Comparison (`DEC-P08`)

Verified against installed `gpui-kit 0.11.0` (`gpui-pre 0.3.14` Direct3D 11.1 backend): `Window` natively provides GPU-accelerated `paint_quad(PaintQuad)` and vector `paint_path(Path, Background)` via `PathBuilder::stroke(width)` inside custom `canvas` elements.

| Candidate | Dependencies | Native Integration & Resize | Performance (32,761 pts) | Decision |
|---|---|---|---|---|
| **Native GPUI `canvas` + CPU Perspective Projection + O(N) 256-Bucket Depth Ordering + `paint_quad` / `PathBuilder::stroke`** | **0 new crates** | 100% native GPUI element; seamless D3D11 compositing, HiDPI, theme tokens, headless `#[gpui_kit::test]` | Sub-millisecond cloud rebuild & ~1–2 ms projection/paint even at 100% 181×181 saturation; zero heap allocation per frame via reusable scratch buffers | **SELECTED** |
| CPU RGBA software rasterizer → `RenderImage` upload | `image` | Re-uploads full texture every frame during orbit; loses crisp vector axes/grid/HiDPI | Higher memory bandwidth & blurry axes on resize | Rejected |
| External 3D engine (`wgpu` / `three-d` / `bevy`) | Large external graph | Breaks GPUI swapchain compositing & headless tests; excessive complexity for ≤32,761-point ceiling | Unnecessary overhead | Rejected |

---

## 3. Visualization Modes & ROI Integration (`DEC-P09`)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LidarVisualizationMode {
    #[default]
    Heatmap,
    PointMap,
}
```

- Switching modes preserves scan data, scan configuration, ROI draft, connection/auth state, and `OrbitCamera` framing.
- Activating ROI selection (via toolbar **Select ROI** button or **ROI selection mode** switch) while viewing `PointMap`:
  1. Automatically switches `viz_mode` to `Heatmap`.
  2. Enables `roi_mode = true`.
  3. Preserves all scan data and camera state.
- Returning to `PointMap` exits `roi_mode` (canceling any unfinished click anchor) while preserving the selected ROI.
- **3D ROI Highlighting**: Each `Point3D` carries its exact integer `(pivot_x, pivot_y)` from `RangeGrid`. In `PointMap` mode, when ROI highlighting is enabled, points whose pivot lies within `roi` are highlighted while outside points softly dim, and the 4 angular boundary rays + ROI frame arc are projected using `PathBuilder::stroke` at the cloud's representative depth.

---

## 4. Dedicated Clear Scan & Stale-Chunk Policy (`DEC-P10`)

- **Dedicated control**: Separate **Clear Scan** button (`lidar-clear-scan`) in the visualization toolbar, accessible from both `Heatmap` and `PointMap`, distinct from **Start scan**, **Stop scan**, **Home sensors (0°, 0°)**, **Select ROI**, and **Reset camera**.
- **Single authoritative mutation**: Dispatches `AppCommand::ClearLidarScan { module_id }` → `AppState::dispatch` → `ModuleHandler::clear_lidar_scan` → `LidarModule::clear_scan()` → `LidarState::clear_scan()`.
- **Clears**: `chunks`, `points` (retaining buffer capacity to avoid reallocation churn), `max_chunk = 0`, `curr_chunk = 0`, `scan_time = 0.0`, `target_reported = false`, increments `points_revision += 1`, and sets `awaiting_new_scan = true`.
- **Both viewports synchronize on every render/update** (including the inactive mode) against `points_revision`, immediately clearing `RangeGrid`, `PointCloud`, and hover state in both views.
- **Preserves**: `roi_min`, `roi_max`, ROI draft inputs, scan step input, active connection, authentication, visualization mode, camera orientation/zoom, point size, and theme. Sends **zero** hardware commands.
- **Active scan lifecycle & stale-chunk protection**:
  - Disabled while `scan_state == ScanState::Scanning` (requiring explicit **Stop scan** first to avoid racing active hardware sweeps).
  - While `awaiting_new_scan == true`, any trailing buffered `PointMap` chunks with `curr_chunk > 1` from a previous scan are discarded; only a fresh scan boundary (`ScanState::Scanning` or `PointMap { curr_chunk: 1 }`) re-opens accumulation.
