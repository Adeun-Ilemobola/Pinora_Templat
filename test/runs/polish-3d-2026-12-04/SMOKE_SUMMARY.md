# Operation POLISH Phase 7 — Live Direct3D 11.1 Visual Capture & Smoke Summary (`2026-12-04`)

- **Binary**: `pinora-studio.exe --simulate` (`--release --locked`, `v0.8.0-alpha`, `gpui-kit 0.11.0`)
- **Host Environment**: Windows x86_64, Direct3D 11.1 renderer, Per-Monitor V2 HiDPI (`2264×1499` capture of `1280×820` logical window)
- **Exit Code**: `0` (clean auto-exit via `PINORA_SMOKE_EXIT_MS=11000`, zero orphan processes, zero console/runtime errors)

## Visually Inspected Captures

1. [`01-lidar-heatmap-populated.png`](./01-lidar-heatmap-populated.png)
   - Simulated ESP32 connected (`Connected (Simulated ESP32) · Authenticated · 14 module(s)`).
   - Visualization toolbar renders cleanly above viewport: `Heatmap` (active), `3D Point Map`, `Select ROI`, and dedicated `Clear scan`.
   - 2D Heatmap displays all `247` serpentine range samples (`0.9 s · 247 samples`) inside the `-45..45 × -30..30` ROI box using the 40-band cyan→violet scale.
2. [`02-lidar-3d-point-map.png`](./02-lidar-3d-point-map.png)
   - Switched to `3D Point Map` without restarting scan or losing connection/ROI.
   - Reconstructs all `247` shared `RangeGrid` points in native 3D perspective with sensor origin marker, `+X` (red) / `+Y` (green) / `+Z` (blue) axes, `1 m` horizontal reference grid, and curved spherical ROI frustum wireframe framed cleanly inside the canvas.
   - Displays `S / M / L` point size presets, `ROI` highlight toggle, `− / +` zoom, `Fit`, and `Reset camera` controls.
3. [`03-lidar-3d-orbited.png`](./03-lidar-3d-orbited.png)
   - Interactive left-drag orbit across the live canvas rotates smoothly to side-profile perspective, clearly showing foreground cyan target clusters separated in 3D depth from the distant violet curved dome inside the spherical ROI frustum.
4. [`04-lidar-3d-after-clear.png`](./04-lidar-3d-after-clear.png)
   - Clicking `Clear scan` from `3D Point Map` immediately clears all `247` points (`0.0 s · 0 samples`), shows the `"No 3D scan points yet"` empty-state badge above the fold, and preserves the orbited camera angle, ROI frustum, coordinate axes, reference grid, ROI draft inputs, and active simulated ESP32 connection.

## Verification Boundary

- **Verified**: Native Windows Direct3D 11.1 rendering, interactive mode switching, simulated 247-point serpentine scan, live mouse orbit drag, spherical 3D reconstruction, ROI frustum rendering, dedicated Clear Scan, and clean process exit.
- **Not verified here**: Live physical ESP32 hardware scan sweep (`ISS-0046` remains open pending an attached ESP32 board).
