# Operation CANOPY — LiDAR Visualization & Telemetry Architecture

- **Operation ID**: `CANOPY-2026-12-03`
- **Firmware Reference**: `Firmware_Templates/src/modules/composite/{lidar.rs,lidar_scan.rs}`
- **Protocol Reference**: `protocol/src/module/lidar.rs`
- **Legacy Reference**: `UI/src/lib/Modules/lidar/{geometry.ts,store.ts,view.tsx}`

## 1. Sensor Topology & Firmware Data Model

The real Pinora LiDAR hardware (`Firmware_Templates/src/board/mod.rs` & `lidar.rs`) is a **2-axis pan/tilt scanning rangefinder**, NOT a spinning 360° 3D lidar:
- Two PCA9685 hobby servos (`servo_x` on C1, `servo_y` on C0) with pivot range **−90° to +90°** (raw servo angle `0°..=180°`, center offset `90°`).
- One VL53L1X time-of-flight rangefinder (`rangefinder`) on shared I²C0 measuring distance in millimeters (`u16`, display scale `0..=4000 mm`).
- Serpentine raster scan (`ScanPlan`) from `max_point` to `min_point` with integer angular `step` (`1..=180` degrees).
- Firmware buffers up to `POINTS_PER_CHUNK = 100` `RangPoint { x, y, distant }` readings and emits 1-based chunks via `LidarEvent::PointMap { max_chunk, curr_chunk, map }`.
- Invalid/unmeasurable positions are skipped by firmware (no point emitted; `RangefinderEvent::InvalidMeasurement` sent separately).

Therefore, the appropriate native visualization is a **2D 181×181 angular range heatmap** (matching real hardware geometry and legacy workflows), with zoom/pan/reset and live cell inspection — not an invented 3D point cloud.

## 2. Exact Coordinate & Unit Conventions (Preserved Verbatim)

| Concept | Domain | Conversion / Rule |
|---|---|---|
| Grid / Canvas Angle `(gx, gy)` | `0..=180` integer degrees (`GridWidth = 181`, `32,761` total cells) | Increases right (`+x`) and down (`+y`) |
| Firmware Pivot Angle `(px, py)` | `-90..=+90` integer degrees | `pivot = 90 - grid` and `grid = 90 - pivot` (involution!) |
| Raw Servo Angle | `0..=180` degrees | `raw = 90 + pivot` |
| Cell flat index | `0..32_761` | `index = gx + 181 * gy` |
| Range distance | `u16` millimeters (`0..=4000 mm` mapped; `>4000` clamped to max band) | `0 mm` is a **valid measured reading** (`Some(0)`), distinct from missing data (`None`) |
| Range color scale | 40 discrete bands (`GapBetweenColors = 100 mm`) | `bucket = min(clamp(d, 0, 4000) / 100, 39)`, `f = bucket / 39.0`, `hsl(185 + f*95, 75%, 62% - f*12%)` |
| ROI validation | `min.x, min.y, max.x, max.y` integers in `-90..=90`, `min.x <= max.x`, `min.y <= max.y` | Normalized via `normalize_roi(a, b)` |
| Scan step validation | Integer `step` in `1..=180` dividing both `(max.x - min.x)` and `(max.y - min.y)` | Enforced before `StartScan` |
| Cell overlay precedence | 1. Hovered cell (`foreground`) → 2. Active/preview ROI (`primary`) → 3. Measured range color → 4. Empty cell (`muted`) | Preserves `ISS-0020` fix from Operation MERIDIAN |

## 3. Chunk Accumulation & Memory Bounds

- Firmware emits 1-based chunks (`curr_chunk >= 1`); chunks `< 1` are ignored.
- On transition into `ScanState::Scanning` (ignoring rediscovery replays while already `Scanning`) **or** when `curr_chunk == 1` arrives, the chunk map clears and starts a fresh scan sweep.
- Each chunk replaces its `curr_chunk` entry in a `BTreeMap<i32, Vec<RangPoint>>` (bounded by max scan grid size `32,761` cells; duplicate chunks overwrite in-place rather than growing unboundedly).
- A pre-allocated flat `Box<[Option<u16>; 32_761]>` (or `Vec<Option<u16>>` of length `32_761` — ~131 KiB fixed memory!) stores the active range lookup grid, updated incrementally when a chunk arrives instead of reallocating or scanning every frame.

## 4. Native GPUI Rendering Design (`UI_GPUI/src/lidar/`)

- **`lidar/geometry.rs`** (pure Rust, zero GPUI dependency — 100% unit-testable):
  - All coordinate conversions, ROI normalization/validation, step validation, color-band calculation, flat range grid maintenance, chunk merge state machine, pointer-to-grid hit-testing (supporting zoom/pan viewport transform!).
- **`lidar/viewport.rs`** (GPUI custom `canvas` element):
  - Single custom `canvas` paints:
    1. Theme-matched grid backdrop & subtle axis crosshairs at pivot `(0°, 0°)` (`grid (90, 90)`).
    2. Measured cells: iterates only populated cells (or contiguous horizontal runs for GPU efficiency!) rather than issuing 32,761 individual empty-cell quad draws! Drawing 1 background rect + axis grid lines + only populated cells + 1 ROI overlay rect + 1 hover cell + 1 target reticle cuts GPU quad count from ~33,000 per frame to typically a few hundred (and bounded cleanly even on a dense full 181×181 sweep)!
    3. Interactive zoom (`1×` to `4×`), pan (middle-drag or Shift+drag), and `Reset view` button (default `1×` fits full 181×181 angular map cleanly).
    4. Pointer hover readout (`Grid (gx°, gy°) · Pivot (px°, py°) · Range X mm / No data`), click-to-move (`MovePos`), 2-corner ROI selection with live preview & `Escape` cancel, and keyboard cell navigation (`Arrow` keys, `Enter`/`Space`, `Escape`).
- **Child module resolution improvement**:
  - Resolve LiDAR's child modules primarily by `parent_id == lidar.id` (matching `ModuleType::Servo` + lookup `"servo_x"` / `"servo_y"` and `ModuleType::Rangefinder`), falling back to legacy lookup-name resolution (`servo_x`, `servo_y`, `rangefinder`). If any child is missing, display `PartialLidarNotice` cleanly with reconnect/rediscovery guidance.
- **Coalesced motor angle updates**:
  - Dragging X/Y pivot sliders coalesces in-flight `ChangeMotorAngle` commands per servo ID so rapid drags never flood the 8 KiB transport or drop the final released angle.
- **Live vs Simulated clarity**:
  - Header badge clearly shows `Live (<transport>)`, `Simulated`, or `Disconnected · Last reported readings`.

## 5. Measured Verification & Performance Evidence (Phases 5 & 7 — 2026-12-03)

- **Host**: Windows (`x86_64-pc-windows-msvc`), `rustc 1.99.1`, GPU `Intel(R) UHD Graphics` (Direct3D 11.1).
- **Benchmark Commands**:
  - Debug: `cargo test --manifest-path UI_GPUI/Cargo.toml --locked --test lidar_viz_and_bench full_181x181 -- --nocapture`
  - Release: `cargo test --manifest-path UI_GPUI/Cargo.toml --release --locked --test lidar_viz_and_bench full_181x181 -- --nocapture`
- **Measured Results (`32,761` cells / `328` 100-point serpentine chunks — 100% saturated 181×181 sweep)**:
  - Full 328-chunk `LidarState::apply` ingestion: **`93.88 ms`** (debug) / **`31.07 ms`** (release)
  - Full `RangeGrid::rebuild` + horizontal scanline run compression: **`0.65 ms`** (debug) / **`0.11 ms`** (release; >9,000 rebuilds/sec headroom)
  - Compressed GPU draw quads: **`6,079` horizontal runs** vs `32,761` raw cells (**`5.4×` quad reduction** even on a worst-case radial gradient at 100% grid fill)
  - Heap memory (`RangeGrid` fixed lookup + run cache): **`191 KiB`** total (well below 512 KiB budget)
- **Headless GPUI UI Test (`tests/lidar_viz_and_bench.rs`)**: Verified `MockTransport` LiDAR + 3 child module registration (`parent_id`-first), zoom in/out/reset, `Use reported` ROI sync, `Start scan` (`Roi` → `SetStep` → `StartScan`) ingesting 247 serpentine samples across 3 chunks, and `Stop scan`.
- **Hardware Limitation**: Physical VL53L1X + pan/tilt servo scan verification remains pending attached ESP32 hardware (`ISS-0046`).
