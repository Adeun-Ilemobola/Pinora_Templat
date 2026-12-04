//! Pure 181×181 angular LiDAR geometry, validation, 40-band cyan→violet color
//! mapping, fixed-memory range grid with horizontal run compression, and
//! zoom/pan viewport coordinate transforms.
//!
//! Zero GPUI rendering dependency so every mathematical invariant is directly
//! unit-testable and benchmarkable.

use pinora_protocol::{Point, RangPoint};

pub const MIN_ANGLE: i32 = 0;
pub const MAX_ANGLE: i32 = 180;
pub const GRID_WIDTH: usize = (MAX_ANGLE - MIN_ANGLE + 1) as usize; // 181
pub const GRID_CELL_COUNT: usize = GRID_WIDTH * GRID_WIDTH; // 32,761
pub const MAX_RANGE_MM: u16 = 4000;
pub const GAP_BETWEEN_COLORS_MM: u16 = 100;
pub const RANGE_BUCKET_COUNT: usize = 40;

pub const MIN_ZOOM: f32 = 1.0;
pub const MAX_ZOOM: f32 = 4.0;

/// Inclusive integer cell coordinate on the `0..=180` × `0..=180` angular grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridCoord {
    pub x: i32,
    pub y: i32,
}

/// Normalized pivot-angle Region of Interest (`-90..=+90` inclusive on both axes).
#[derive(Debug, Clone, PartialEq)]
pub struct Roi {
    pub min: Point,
    pub max: Point,
}

impl Roi {
    /// Returns `true` iff the integer firmware pivot `(pivot_x, pivot_y)` lies
    /// inclusively within this Region of Interest. Shared by both the 2D Heatmap
    /// and 3D Point Map so ROI highlighting matches underlying measurements 1:1.
    pub fn contains_pivot(&self, pivot_x: i32, pivot_y: i32) -> bool {
        pivot_x >= self.min.x
            && pivot_x <= self.max.x
            && pivot_y >= self.min.y
            && pivot_y <= self.max.y
    }
}

/// Converts a grid coordinate (`0..=180`) into a firmware pivot angle (`-90..=+90`).
///
/// Matches legacy `AngleToPivot`: `pivot = 90 - grid`. Because this is an
/// involution (`90 - (90 - v) == v`), `pivot_to_grid` uses the identical formula.
pub fn grid_to_pivot(grid: GridCoord) -> Point {
    Point {
        x: 90 - grid.x,
        y: 90 - grid.y,
    }
}

/// Converts a firmware pivot angle (`-90..=+90`) into a canvas grid coordinate (`0..=180`).
pub fn pivot_to_grid(pivot: &Point) -> GridCoord {
    GridCoord {
        x: 90 - pivot.x,
        y: 90 - pivot.y,
    }
}

/// Converts a grid coordinate into a flat `[0..32_761)` index if in bounds.
pub fn point_to_index(grid: GridCoord) -> Option<usize> {
    if grid.x < 0 || grid.y < 0 {
        return None;
    }
    let ux = grid.x as usize;
    let uy = grid.y as usize;
    if ux < GRID_WIDTH && uy < GRID_WIDTH {
        Some(ux + GRID_WIDTH * uy)
    } else {
        None
    }
}

/// Converts a flat `[0..32_761)` index back into `(gx, gy)`.
pub fn index_to_grid(index: usize) -> GridCoord {
    GridCoord {
        x: (index % GRID_WIDTH) as i32,
        y: (index / GRID_WIDTH) as i32,
    }
}

/// Orders two pivot corners into a canonical `min <= max` [`Roi`].
pub fn normalize_roi(a: &Point, b: &Point) -> Roi {
    Roi {
        min: Point {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
        },
        max: Point {
            x: a.x.max(b.x),
            y: a.y.max(b.y),
        },
    }
}

/// Returns true iff all ROI bounds lie within `[-90, 90]` and `min <= max`.
pub fn valid_roi(roi: &Roi) -> bool {
    (-90..=90).contains(&roi.min.x)
        && (-90..=90).contains(&roi.min.y)
        && (-90..=90).contains(&roi.max.x)
        && (-90..=90).contains(&roi.max.y)
        && roi.min.x <= roi.max.x
        && roi.min.y <= roi.max.y
}

/// Returns true iff `step` is in `1..=180` and evenly divides both ROI spans.
pub fn valid_scan_step(step: i32, roi: &Roi) -> bool {
    valid_roi(roi)
        && (1..=MAX_ANGLE).contains(&step)
        && (roi.max.x - roi.min.x) % step == 0
        && (roi.max.y - roi.min.y) % step == 0
}

/// Maps a measured distance in millimeters (`0..=4000+`, with `0 mm` valid) to
/// one of the 40 discrete 100 mm color bands (`0..39`).
pub fn range_bucket(distance_mm: u16) -> usize {
    let clamped = distance_mm.min(MAX_RANGE_MM);
    let bucket = (clamped / GAP_BETWEEN_COLORS_MM) as usize;
    bucket.min(RANGE_BUCKET_COUNT - 1)
}

/// Returns normalized `(hue [0..1], saturation [0..1], lightness [0..1])` for a
/// color bucket `0..39`, matching legacy `hsl(185 + f*95, 75%, 62% - f*12%)`.
pub fn range_bucket_hsl(bucket: usize) -> (f32, f32, f32) {
    let b = bucket.min(RANGE_BUCKET_COUNT - 1) as f32;
    let frac = b / (RANGE_BUCKET_COUNT - 1) as f32;
    let hue_deg = 185.0 + frac * 95.0;
    let lightness_pct = 62.0 - frac * 12.0;
    (hue_deg / 360.0, 0.75, lightness_pct / 100.0)
}

/// Visual priority role of a single LiDAR grid cell (`ISS-0020`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellColorRole {
    Hover,
    Roi,
    RangeBucket(usize),
    Empty,
}

/// Evaluates exact legacy cell color precedence:
/// `Hover > ROI > Measured range (including 0 mm) > Empty`.
pub fn resolve_cell_role(
    grid: GridCoord,
    distance_mm: Option<u16>,
    roi: Option<&Roi>,
    hovered: Option<usize>,
) -> CellColorRole {
    let idx = point_to_index(grid);
    if hovered.is_some() && idx == hovered {
        return CellColorRole::Hover;
    }

    if let Some(r) = roi {
        let pivot = grid_to_pivot(grid);
        if r.contains_pivot(pivot.x, pivot.y) {
            return CellColorRole::Roi;
        }
    }

    if let Some(dist) = distance_mm {
        return CellColorRole::RangeBucket(range_bucket(dist));
    }

    CellColorRole::Empty
}

/// Contiguous horizontal scanline run of populated cells sharing one color bucket.
///
/// Compresses GPU quad draw calls dramatically on both sparse and dense scans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeRun {
    pub y: u16,
    pub x_start: u16,
    pub len: u16,
    pub bucket: u8,
}

/// Fixed-capacity `181 × 181` measured range lookup buffer (~131 KiB fixed) paired
/// with compressed horizontal [`RangeRun`] draw spans.
#[derive(Debug, Clone)]
pub struct RangeGrid {
    cells: Vec<Option<u16>>,
    runs: Vec<RangeRun>,
    populated_count: usize,
    revision: u64,
}

impl Default for RangeGrid {
    fn default() -> Self {
        Self {
            cells: vec![None; GRID_CELL_COUNT],
            runs: Vec::new(),
            populated_count: 0,
            revision: u64::MAX,
        }
    }
}

impl RangeGrid {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn populated_count(&self) -> usize {
        self.populated_count
    }

    pub fn runs(&self) -> &[RangeRun] {
        &self.runs
    }

    pub fn get(&self, index: usize) -> Option<u16> {
        self.cells.get(index).copied().flatten()
    }

    /// Iterates every populated `(GridCoord, distance_mm)` cell in deterministic
    /// row-major order so downstream visualizations (such as the 3D Point Map)
    /// share the exact deduplicated authoritative measurement grid.
    pub fn iter_populated(&self) -> impl Iterator<Item = (GridCoord, u16)> + '_ {
        self.cells
            .iter()
            .enumerate()
            .filter_map(|(idx, dist)| dist.map(|d| (index_to_grid(idx), d)))
    }

    /// Rebuilds the flat lookup table and horizontal run cache in O(`GRID_CELL_COUNT`)
    /// without reallocating the fixed `cells` backing buffer.
    pub fn rebuild(&mut self, points: &[RangPoint], revision: u64) {
        self.cells.fill(None);
        let mut populated = 0usize;

        for point in points {
            let grid = pivot_to_grid(&Point {
                x: point.x,
                y: point.y,
            });
            if let Some(idx) = point_to_index(grid) {
                if self.cells[idx].is_none() {
                    populated += 1;
                }
                self.cells[idx] = Some(point.distant);
            }
        }

        self.populated_count = populated;
        self.runs.clear();
        if populated > 0 {
            for y in 0..GRID_WIDTH {
                let row_offset = y * GRID_WIDTH;
                let mut x = 0usize;
                while x < GRID_WIDTH {
                    let Some(dist) = self.cells[row_offset + x] else {
                        x += 1;
                        continue;
                    };
                    let bucket = range_bucket(dist) as u8;
                    let start = x;
                    x += 1;
                    while x < GRID_WIDTH {
                        match self.cells[row_offset + x] {
                            Some(next_d) if range_bucket(next_d) as u8 == bucket => x += 1,
                            _ => break,
                        }
                    }
                    self.runs.push(RangeRun {
                        y: y as u16,
                        x_start: start as u16,
                        len: (x - start) as u16,
                        bucket,
                    });
                }
            }
        }
        self.revision = revision;
    }

    /// Approximate heap bytes owned by the fixed lookup buffer and active run cache.
    pub fn memory_bytes(&self) -> usize {
        self.cells.capacity() * std::mem::size_of::<Option<u16>>()
            + self.runs.capacity() * std::mem::size_of::<RangeRun>()
    }
}

/// Interactive camera transform for zooming (`1.0×..=4.0×`) and panning the 181×181 map.
///
/// `pan_x` / `pan_y` are normalized top-left offsets in `[0.0, 1.0 - 1.0 / zoom]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportTransform {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
}

impl Default for ViewportTransform {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        }
    }
}

impl ViewportTransform {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn clamp_pan(&mut self) {
        self.zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let max_pan = (1.0 - 1.0 / self.zoom).max(0.0);
        self.pan_x = self.pan_x.clamp(0.0, max_pan);
        self.pan_y = self.pan_y.clamp(0.0, max_pan);
    }

    /// Zooms around a normalized viewport anchor `(anchor_u, anchor_v)` in `[0.0, 1.0]`.
    pub fn zoom_at(&mut self, next_zoom: f32, anchor_u: f32, anchor_v: f32) {
        let old_zoom = self.zoom;
        let new_zoom = next_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let au = anchor_u.clamp(0.0, 1.0);
        let av = anchor_v.clamp(0.0, 1.0);

        let world_x = self.pan_x + au / old_zoom;
        let world_y = self.pan_y + av / old_zoom;
        self.zoom = new_zoom;
        self.pan_x = world_x - au / new_zoom;
        self.pan_y = world_y - av / new_zoom;
        self.clamp_pan();
    }

    /// Pans by normalized viewport drag deltas `(du, dv)`.
    pub fn pan_by(&mut self, du: f32, dv: f32) {
        self.pan_x -= du / self.zoom;
        self.pan_y -= dv / self.zoom;
        self.clamp_pan();
    }

    /// Maps a local pixel pointer `(rel_x, rel_y)` inside a `width × height` canvas
    /// into an inclusive `0..=180` grid cell coordinate.
    pub fn pointer_to_grid(&self, rel_x: f32, rel_y: f32, width: f32, height: f32) -> GridCoord {
        if width <= 0.0 || height <= 0.0 {
            return GridCoord { x: 90, y: 90 };
        }
        let u = (rel_x / width).clamp(0.0, 0.999_99);
        let v = (rel_y / height).clamp(0.0, 0.999_99);
        let world_u = (self.pan_x + u / self.zoom).clamp(0.0, 0.999_99);
        let world_v = (self.pan_y + v / self.zoom).clamp(0.0, 0.999_99);
        GridCoord {
            x: ((world_u * GRID_WIDTH as f32).floor() as i32).clamp(0, MAX_ANGLE),
            y: ((world_v * GRID_WIDTH as f32).floor() as i32).clamp(0, MAX_ANGLE),
        }
    }

    /// Projects a grid cell rectangle `(gx, gy, w_cells, h_cells)` into local pixel
    /// coordinates `(px_x, px_y, px_w, px_h)` inside a `width × height` viewport.
    pub fn project_rect(
        &self,
        gx: f32,
        gy: f32,
        w_cells: f32,
        h_cells: f32,
        width: f32,
        height: f32,
    ) -> (f32, f32, f32, f32) {
        let gw = GRID_WIDTH as f32;
        let x0 = ((gx / gw - self.pan_x) * self.zoom) * width;
        let y0 = ((gy / gw - self.pan_y) * self.zoom) * height;
        let pw = (w_cells / gw) * self.zoom * width;
        let ph = (h_cells / gw) * self.zoom * height;
        (x0, y0, pw, ph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_conversions_are_exact_involutions() {
        for gx in [0, 45, 90, 135, 180] {
            for gy in [0, 30, 90, 150, 180] {
                let g = GridCoord { x: gx, y: gy };
                let p = grid_to_pivot(g);
                assert_eq!(p.x, 90 - gx);
                assert_eq!(p.y, 90 - gy);
                assert_eq!(pivot_to_grid(&p), g);
                let idx = point_to_index(g).expect("valid index");
                assert_eq!(index_to_grid(idx), g);
            }
        }
        assert!(point_to_index(GridCoord { x: -1, y: 0 }).is_none());
        assert!(point_to_index(GridCoord { x: 181, y: 0 }).is_none());
    }

    #[test]
    fn roi_and_scan_step_validation_matches_legacy_rules() {
        let roi = normalize_roi(&Point { x: 45, y: -30 }, &Point { x: -45, y: 30 });
        assert_eq!(roi.min, Point { x: -45, y: -30 });
        assert_eq!(roi.max, Point { x: 45, y: 30 });
        assert!(valid_roi(&roi));
        assert!(valid_scan_step(1, &roi));
        assert!(valid_scan_step(5, &roi));
        assert!(valid_scan_step(15, &roi));
        assert!(valid_scan_step(30, &roi));
        assert!(!valid_scan_step(7, &roi));
        assert!(!valid_scan_step(0, &roi));
        assert!(!valid_scan_step(181, &roi));

        let bad_roi = Roi {
            min: Point { x: -91, y: 0 },
            max: Point { x: 90, y: 0 },
        };
        assert!(!valid_roi(&bad_roi));
        assert!(!valid_scan_step(1, &bad_roi));
    }

    #[test]
    fn cell_color_precedence_and_zero_mm_validity() {
        let center = GridCoord { x: 90, y: 90 };
        let center_idx = point_to_index(center).unwrap();
        let roi = normalize_roi(&Point { x: -10, y: -10 }, &Point { x: 10, y: 10 });

        // 1. Hover wins over ROI and range
        assert_eq!(
            resolve_cell_role(center, Some(0), Some(&roi), Some(center_idx)),
            CellColorRole::Hover
        );
        // 2. ROI wins over measured range
        assert_eq!(
            resolve_cell_role(center, Some(0), Some(&roi), None),
            CellColorRole::Roi
        );
        // 3. 0 mm is a valid measured reading (bucket 0), NOT empty!
        assert_eq!(
            resolve_cell_role(center, Some(0), None, None),
            CellColorRole::RangeBucket(0)
        );
        // 4. >= 4000 mm clamps to bucket 39
        assert_eq!(range_bucket(4000), 39);
        assert_eq!(range_bucket(9999), 39);
        // 5. No data -> Empty
        assert_eq!(
            resolve_cell_role(center, None, None, None),
            CellColorRole::Empty
        );
    }

    #[test]
    fn range_grid_compresses_horizontal_runs_and_skips_out_of_bounds() {
        let mut grid = RangeGrid::default();
        grid.rebuild(
            &[
                RangPoint {
                    x: 10,
                    y: 0,
                    distant: 510,
                },
                RangPoint {
                    x: 9,
                    y: 0,
                    distant: 520,
                },
                RangPoint {
                    x: 8,
                    y: 0,
                    distant: 599,
                },
                RangPoint {
                    x: 999,
                    y: 0,
                    distant: 100,
                }, // out of bounds, ignored
            ],
            1,
        );
        assert_eq!(grid.populated_count(), 3);
        // grid x = 80, 81, 82 all share bucket 5 -> merged into 1 run of len 3!
        assert_eq!(grid.runs().len(), 1);
        assert_eq!(
            grid.runs()[0],
            RangeRun {
                y: 90,
                x_start: 80,
                len: 3,
                bucket: 5
            }
        );
    }

    #[test]
    fn viewport_transform_zoom_and_pointer_mapping() {
        let mut vt = ViewportTransform::default();
        assert_eq!(
            vt.pointer_to_grid(250.0, 250.0, 500.0, 500.0),
            GridCoord { x: 90, y: 90 }
        );

        vt.zoom_at(2.0, 0.5, 0.5);
        assert!((vt.zoom - 2.0).abs() < 1e-4);
        assert!((vt.pan_x - 0.25).abs() < 1e-4);
        assert!((vt.pan_y - 0.25).abs() < 1e-4);
        // Center still maps to (90, 90) after zooming around center!
        assert_eq!(
            vt.pointer_to_grid(250.0, 250.0, 500.0, 500.0),
            GridCoord { x: 90, y: 90 }
        );
        vt.reset();
        assert_eq!(vt, ViewportTransform::default());
    }
}
