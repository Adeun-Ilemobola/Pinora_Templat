//! Pure 3D LiDAR spherical-to-Cartesian reconstruction, shared [`PointCloud`]
//! cache derived directly from [`RangeGrid`], [`OrbitCamera`], near-plane line
//! clipping, and zero-allocation O(N) depth-bucketed projection.
//!
//! Zero GPUI dependency so every coordinate, camera, ROI, and performance
//! invariant is directly unit-testable and benchmarkable.
//!
//! ## Coordinate Frame (`DEC-P11`)
//! Right-handed sensor frame in **meters** (`r = distance_mm / 1000.0`) with
//! origin `(0, 0, 0)` at the pan/tilt pivot:
//! - **`+X` (Right)**: lateral axis matching the 2D Heatmap left-to-right axis
//!   (`az = -pivot_x` in radians, so `pivot_x = -90°` is `+X` right).
//! - **`+Y` (Up)**: vertical elevation (`el = +pivot_y` in radians, so
//!   `pivot_y = +90°` is `+Y` up).
//! - **`+Z` (Forward)**: optical boresight at home `(pivot_x = 0°, pivot_y = 0°)`.

use std::ops::{Add, Sub};

use crate::lidar::geometry::{RangeGrid, Roi, grid_to_pivot, range_bucket};

pub const MIN_CAMERA_DISTANCE_M: f32 = 0.35;
pub const MAX_CAMERA_DISTANCE_M: f32 = 18.0;
pub const MAX_CAMERA_PITCH_RAD: f32 = 1.483_529_8; // 85 degrees
pub const NEAR_CLIP_M: f32 = 0.05;
const DEPTH_BUCKET_COUNT: usize = 256;

/// Minimal 3D vector in meters.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 1e-6 {
            self.scale(1.0 / len)
        } else {
            Self::ZERO
        }
    }

    pub fn min_components(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
        )
    }

    pub fn max_components(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
        )
    }
}

impl Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

/// Converts a single LiDAR spherical measurement `(pivot_x°, pivot_y°, distance_mm)`
/// into 3D Cartesian coordinates (meters) in the Pinora sensor frame.
///
/// `0 mm` maps cleanly to `(0.0, 0.0, 0.0)` as a valid zero-range reading.
pub fn spherical_to_cartesian(pivot_x: i32, pivot_y: i32, distance_mm: u16) -> Vec3 {
    let r = f32::from(distance_mm) / 1000.0;
    let az = (-pivot_x as f32).to_radians();
    let el = (pivot_y as f32).to_radians();
    let cos_el = el.cos();
    Vec3::new(r * cos_el * az.sin(), r * el.sin(), r * cos_el * az.cos())
}

/// Compact 3D measurement derived from one populated [`RangeGrid`] cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3D {
    pub pos: Vec3,
    pub pivot_x: i16,
    pub pivot_y: i16,
    pub distance_mm: u16,
    pub bucket: u8,
}

/// Summary statistics and 3D bounding box for a reconstructed [`PointCloud`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointCloudStats {
    pub count: usize,
    pub min_range_mm: Option<u16>,
    pub max_range_mm: Option<u16>,
    pub mean_range_mm: Option<f32>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
}

impl Default for PointCloudStats {
    fn default() -> Self {
        Self {
            count: 0,
            min_range_mm: None,
            max_range_mm: None,
            mean_range_mm: None,
            bounds_min: Vec3::ZERO,
            bounds_max: Vec3::ZERO,
        }
    }
}

/// Cached 3D point cloud built directly from the authoritative [`RangeGrid`].
///
/// Reuses its `Vec<Point3D>` backing buffer across updates and clears so active
/// scanning and `Clear Scan` perform zero avoidable heap reallocations.
#[derive(Debug, Clone)]
pub struct PointCloud {
    points: Vec<Point3D>,
    stats: PointCloudStats,
    revision: u64,
}

impl Default for PointCloud {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            stats: PointCloudStats::default(),
            revision: u64::MAX,
        }
    }
}

impl PointCloud {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn points(&self) -> &[Point3D] {
        &self.points
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn stats(&self) -> &PointCloudStats {
        &self.stats
    }

    /// Rebuilds the cached 3D cloud strictly from `grid`'s populated cells.
    pub fn rebuild_from_grid(&mut self, grid: &RangeGrid) {
        self.points.clear();
        let expected = grid.populated_count();
        if self.points.capacity() < expected {
            self.points.reserve(expected - self.points.capacity());
        }

        let mut min_r = u16::MAX;
        let mut max_r = 0u16;
        let mut sum_r = 0u64;
        let mut bmin = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut bmax = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);

        for (cell, dist) in grid.iter_populated() {
            let pivot = grid_to_pivot(cell);
            let pos = spherical_to_cartesian(pivot.x, pivot.y, dist);
            let bucket = range_bucket(dist) as u8;
            self.points.push(Point3D {
                pos,
                pivot_x: pivot.x as i16,
                pivot_y: pivot.y as i16,
                distance_mm: dist,
                bucket,
            });
            min_r = min_r.min(dist);
            max_r = max_r.max(dist);
            sum_r += u64::from(dist);
            bmin = bmin.min_components(pos);
            bmax = bmax.max_components(pos);
        }

        let count = self.points.len();
        self.stats = if count > 0 {
            PointCloudStats {
                count,
                min_range_mm: Some(min_r),
                max_range_mm: Some(max_r),
                mean_range_mm: Some(sum_r as f32 / count as f32),
                bounds_min: bmin,
                bounds_max: bmax,
            }
        } else {
            PointCloudStats::default()
        };
        self.revision = grid.revision();
    }

    /// Approximate heap bytes owned by the cached 3D point buffer.
    pub fn memory_bytes(&self) -> usize {
        self.points.capacity() * std::mem::size_of::<Point3D>()
    }
}

/// User-selectable point rendering size preset for the 3D Point Map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PointSizePreset {
    Small,
    #[default]
    Medium,
    Large,
}

impl PointSizePreset {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Small => "S",
            Self::Medium => "M",
            Self::Large => "L",
        }
    }

    pub const fn id_suffix(self) -> &'static str {
        match self {
            Self::Small => "s",
            Self::Medium => "m",
            Self::Large => "l",
        }
    }

    /// Nominal screen pixel diameter at reference viewing distance.
    pub const fn base_px(self) -> f32 {
        match self {
            Self::Small => 3.0,
            Self::Medium => 4.5,
            Self::Large => 6.5,
        }
    }
}

/// Interactive perspective orbit camera framing the 3D LiDAR Point Map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw_rad: f32,
    pub pitch_rad: f32,
    pub distance: f32,
    pub fov_y_rad: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 0.0, 1.35),
            yaw_rad: (-38.0_f32).to_radians(),
            pitch_rad: 22.0_f32.to_radians(),
            distance: 5.6,
            fov_y_rad: 45.0_f32.to_radians(),
        }
    }
}

impl OrbitCamera {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn eye(&self) -> Vec3 {
        let cos_p = self.pitch_rad.cos();
        let offset = Vec3::new(
            self.distance * cos_p * self.yaw_rad.sin(),
            self.distance * self.pitch_rad.sin(),
            -self.distance * cos_p * self.yaw_rad.cos(),
        );
        self.target.add(offset)
    }

    pub fn orbit(&mut self, delta_yaw_rad: f32, delta_pitch_rad: f32) {
        self.yaw_rad = (self.yaw_rad + delta_yaw_rad).rem_euclid(std::f32::consts::TAU);
        self.pitch_rad =
            (self.pitch_rad + delta_pitch_rad).clamp(-MAX_CAMERA_PITCH_RAD, MAX_CAMERA_PITCH_RAD);
    }

    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.distance =
                (self.distance * factor).clamp(MIN_CAMERA_DISTANCE_M, MAX_CAMERA_DISTANCE_M);
        }
    }

    /// Pans `target` parallel to the camera screen plane proportional to camera distance.
    pub fn pan(&mut self, dx_px: f32, dy_px: f32, viewport_height_px: f32) {
        if viewport_height_px <= 1.0 {
            return;
        }
        let basis = self.basis(viewport_height_px, viewport_height_px);
        let world_per_px = 2.0 * self.distance * (self.fov_y_rad * 0.5).tan() / viewport_height_px;
        let shift = basis
            .right
            .scale(-dx_px * world_per_px)
            .add(basis.up.scale(dy_px * world_per_px));
        self.target = self.target.add(shift);
    }

    /// Frames the camera comfortably around an axis-aligned 3D bounding box.
    pub fn fit_to_bounds(&mut self, bounds_min: Vec3, bounds_max: Vec3) {
        let center = bounds_min.add(bounds_max).scale(0.5);
        let half_extents = bounds_max.sub(bounds_min).scale(0.5);
        let radius = half_extents.length().max(0.25);
        let sin_half_fov = (self.fov_y_rad * 0.5).sin().max(0.15);
        self.target = center;
        self.distance =
            (radius / sin_half_fov * 1.35).clamp(MIN_CAMERA_DISTANCE_M, MAX_CAMERA_DISTANCE_M);
    }

    /// Precomputes the orthonormal camera basis and projection constants once per frame.
    pub fn basis(&self, viewport_width: f32, viewport_height: f32) -> CameraBasis {
        let eye = self.eye();
        let forward = self.target.sub(eye).normalized();
        let world_up = Vec3::new(0.0, 1.0, 0.0);
        let mut right = world_up.cross(forward).normalized();
        if right.length() < 1e-4 {
            right = Vec3::new(1.0, 0.0, 0.0);
        }
        let up = forward.cross(right).normalized();
        let focal_px = (viewport_height * 0.5) / (self.fov_y_rad * 0.5).tan().max(1e-4);

        CameraBasis {
            eye,
            right,
            up,
            forward,
            focal_px,
            half_w: viewport_width * 0.5,
            half_h: viewport_height * 0.5,
        }
    }
}

/// Precomputed per-frame orthonormal camera basis for fast perspective projection.
#[derive(Debug, Clone, Copy)]
pub struct CameraBasis {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
    pub focal_px: f32,
    pub half_w: f32,
    pub half_h: f32,
}

/// Projected 2D viewport coordinates (pixels relative to canvas origin) and camera depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectedPos {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
}

impl CameraBasis {
    /// Transforms a 3D world point into camera space `(cx_right, cy_up, cz_forward)`.
    pub fn world_to_camera(&self, world: Vec3) -> Vec3 {
        let rel = world.sub(self.eye);
        Vec3::new(rel.dot(self.right), rel.dot(self.up), rel.dot(self.forward))
    }

    /// Projects a camera-space point (`z >= NEAR_CLIP_M`) into local viewport pixel coordinates.
    pub fn project_camera_point(&self, cam: Vec3) -> Option<ProjectedPos> {
        if cam.z < NEAR_CLIP_M {
            return None;
        }
        let inv_z = self.focal_px / cam.z;
        Some(ProjectedPos {
            x: self.half_w + cam.x * inv_z,
            y: self.half_h - cam.y * inv_z,
            depth: cam.z,
        })
    }

    /// Projects a 3D world point into local viewport pixels, returning `None` if behind near plane.
    pub fn project(&self, world: Vec3) -> Option<ProjectedPos> {
        self.project_camera_point(self.world_to_camera(world))
    }

    /// Clips a 3D world segment against `z = NEAR_CLIP_M` and projects both endpoints.
    pub fn project_segment(&self, a: Vec3, b: Vec3) -> Option<(ProjectedPos, ProjectedPos)> {
        let mut ca = self.world_to_camera(a);
        let mut cb = self.world_to_camera(b);
        if ca.z < NEAR_CLIP_M && cb.z < NEAR_CLIP_M {
            return None;
        }
        if ca.z < NEAR_CLIP_M {
            let t = (NEAR_CLIP_M - ca.z) / (cb.z - ca.z);
            ca = Vec3::new(
                ca.x + (cb.x - ca.x) * t,
                ca.y + (cb.y - ca.y) * t,
                NEAR_CLIP_M,
            );
        } else if cb.z < NEAR_CLIP_M {
            let t = (NEAR_CLIP_M - cb.z) / (ca.z - cb.z);
            cb = Vec3::new(
                cb.x + (ca.x - cb.x) * t,
                cb.y + (ca.y - cb.y) * t,
                NEAR_CLIP_M,
            );
        }
        Some((
            self.project_camera_point(ca)?,
            self.project_camera_point(cb)?,
        ))
    }
}

/// One projected 3D point ready for GPU quad painting and hover hit-testing.
#[derive(Debug, Clone, Copy)]
pub struct ProjectedPoint {
    pub screen_x: f32,
    pub screen_y: f32,
    pub depth: f32,
    pub bucket: u8,
    pub in_roi: bool,
    pub cloud_index: u32,
}

/// Reusable zero-allocation projection & O(N) far-to-near depth ordering workspace.
#[derive(Debug, Default)]
pub struct ProjectionScratch {
    raw: Vec<ProjectedPoint>,
    ordered: Vec<ProjectedPoint>,
}

impl ProjectionScratch {
    pub fn ordered(&self) -> &[ProjectedPoint] {
        &self.ordered
    }

    pub fn clear(&mut self) {
        self.raw.clear();
        self.ordered.clear();
    }

    /// Projects all visible points in `cloud` into far-to-near painter's order
    /// using an O(N) 256-bucket depth radix pass (zero per-frame heap allocation
    /// after initial capacity warmup).
    pub fn project_cloud(
        &mut self,
        cloud: &PointCloud,
        roi: Option<&Roi>,
        basis: &CameraBasis,
        viewport_width: f32,
        viewport_height: f32,
    ) {
        self.raw.clear();
        self.ordered.clear();
        if cloud.is_empty() || viewport_width <= 2.0 || viewport_height <= 2.0 {
            return;
        }

        let margin = 12.0;
        let mut min_depth = f32::INFINITY;
        let mut max_depth = 0.0_f32;

        for (idx, pt) in cloud.points().iter().enumerate() {
            let Some(proj) = basis.project(pt.pos) else {
                continue;
            };
            if proj.x < -margin
                || proj.x > viewport_width + margin
                || proj.y < -margin
                || proj.y > viewport_height + margin
            {
                continue;
            }
            min_depth = min_depth.min(proj.depth);
            max_depth = max_depth.max(proj.depth);
            let in_roi = roi
                .map(|r| r.contains_pivot(i32::from(pt.pivot_x), i32::from(pt.pivot_y)))
                .unwrap_or(false);
            self.raw.push(ProjectedPoint {
                screen_x: proj.x,
                screen_y: proj.y,
                depth: proj.depth,
                bucket: pt.bucket,
                in_roi,
                cloud_index: idx as u32,
            });
        }

        let count = self.raw.len();
        if count == 0 {
            return;
        }

        // Far-to-near O(N) bucket pass: bucket 0 = farthest, bucket 255 = nearest.
        let span = (max_depth - min_depth).max(1e-4);
        let inv_span = (DEPTH_BUCKET_COUNT - 1) as f32 / span;
        let mut counts = [0usize; DEPTH_BUCKET_COUNT];

        for pt in &self.raw {
            let b = ((max_depth - pt.depth) * inv_span).clamp(0.0, (DEPTH_BUCKET_COUNT - 1) as f32)
                as usize;
            counts[b] += 1;
        }

        let mut offsets = [0usize; DEPTH_BUCKET_COUNT];
        let mut sum = 0usize;
        for i in 0..DEPTH_BUCKET_COUNT {
            offsets[i] = sum;
            sum += counts[i];
        }

        // Fill `ordered` via precomputed offsets with zero reallocation.
        self.ordered.resize(count, self.raw[0]);
        for pt in &self.raw {
            let b = ((max_depth - pt.depth) * inv_span).clamp(0.0, (DEPTH_BUCKET_COUNT - 1) as f32)
                as usize;
            let dst = offsets[b];
            self.ordered[dst] = *pt;
            offsets[b] = dst + 1;
        }
    }

    /// Finds the front-most projected point within `max_radius_px` of `(cursor_x, cursor_y)`.
    pub fn pick_point(&self, cursor_x: f32, cursor_y: f32, max_radius_px: f32) -> Option<usize> {
        let max_r2 = max_radius_px * max_radius_px;
        let mut best: Option<(usize, f32, f32)> = None; // (cloud_index, depth, dist2)
        for pt in &self.ordered {
            let dx = pt.screen_x - cursor_x;
            let dy = pt.screen_y - cursor_y;
            let d2 = dx * dx + dy * dy;
            if d2 <= max_r2 {
                let replace = match best {
                    None => true,
                    Some((_, best_depth, best_d2)) => {
                        pt.depth < best_depth - 0.05
                            || ((pt.depth - best_depth).abs() <= 0.05 && d2 < best_d2)
                    }
                };
                if replace {
                    best = Some((pt.cloud_index as usize, pt.depth, d2));
                }
            }
        }
        best.map(|(idx, _, _)| idx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinora_protocol::{Point, RangPoint};

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn spherical_to_cartesian_matches_heatmap_axes_and_handles_zero_mm() {
        // Center boresight (0°, 0°) at 1000 mm -> (0, 0, +1.0 m)
        let center = spherical_to_cartesian(0, 0, 1000);
        assert!(approx(center.x, 0.0) && approx(center.y, 0.0) && approx(center.z, 1.0));

        // Right edge of heatmap (pivot_x = -90°, pivot_y = 0°) at 2000 mm -> (+2.0, 0, 0)
        let right = spherical_to_cartesian(-90, 0, 2000);
        assert!(approx(right.x, 2.0) && approx(right.y, 0.0) && approx(right.z, 0.0));

        // Left edge of heatmap (pivot_x = +90°, pivot_y = 0°) at 2000 mm -> (-2.0, 0, 0)
        let left = spherical_to_cartesian(90, 0, 2000);
        assert!(approx(left.x, -2.0) && approx(left.y, 0.0) && approx(left.z, 0.0));

        // Top edge of heatmap (pivot_x = 0°, pivot_y = +90°) at 1500 mm -> (0, +1.5, 0)
        let up = spherical_to_cartesian(0, 90, 1500);
        assert!(approx(up.x, 0.0) && approx(up.y, 1.5) && approx(up.z, 0.0));

        // 0 mm valid measurement maps cleanly to origin
        let zero = spherical_to_cartesian(25, -15, 0);
        assert_eq!(zero, Vec3::ZERO);

        // Diagonal preserves exact Euclidean radial distance
        let diag = spherical_to_cartesian(-30, 45, 2500);
        assert!((diag.length() - 2.5).abs() < 1e-4);
    }

    #[test]
    fn point_cloud_syncs_with_range_grid_and_clears_cleanly() {
        let mut grid = RangeGrid::default();
        grid.rebuild(
            &[
                RangPoint {
                    x: 0,
                    y: 0,
                    distant: 1000,
                },
                RangPoint {
                    x: -45,
                    y: 30,
                    distant: 2000,
                },
                RangPoint {
                    x: 0,
                    y: 0,
                    distant: 1500,
                }, // overwrites duplicate cell (0, 0) in RangeGrid
            ],
            1,
        );

        let mut cloud = PointCloud::default();
        cloud.rebuild_from_grid(&grid);
        assert_eq!(cloud.len(), 2);
        assert_eq!(cloud.revision(), 1);
        assert_eq!(cloud.stats().min_range_mm, Some(1500));
        assert_eq!(cloud.stats().max_range_mm, Some(2000));

        // Clearing RangeGrid clears PointCloud immediately
        grid.rebuild(&[], 2);
        cloud.rebuild_from_grid(&grid);
        assert!(cloud.is_empty());
        assert_eq!(cloud.revision(), 2);
        assert_eq!(cloud.stats().count, 0);
        assert_eq!(cloud.stats().min_range_mm, None);
    }

    #[test]
    fn orbit_camera_projects_heatmap_orientation_consistently_and_fits_bounds() {
        // Looking straight along +Z from (0, 0, -2) toward (0, 0, 1)
        let mut cam = OrbitCamera {
            target: Vec3::new(0.0, 0.0, 1.0),
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            distance: 3.0,
            fov_y_rad: 45.0_f32.to_radians(),
        };
        let basis = cam.basis(600.0, 600.0);

        let center = basis.project(Vec3::new(0.0, 0.0, 1.0)).expect("center");
        let right = basis.project(Vec3::new(1.0, 0.0, 1.0)).expect("right");
        let top = basis.project(Vec3::new(0.0, 1.0, 1.0)).expect("top");

        assert!(approx(center.x, 300.0) && approx(center.y, 300.0));
        assert!(right.x > center.x, "+X should project to right of screen");
        assert!(top.y < center.y, "+Y should project toward top of screen");
        assert!(basis.project(Vec3::new(0.0, 0.0, -5.0)).is_none());

        // Pitch clamp & zoom bounds
        cam.orbit(1.0, 10.0);
        assert!(cam.pitch_rad <= MAX_CAMERA_PITCH_RAD + 1e-5);
        cam.zoom_by(0.001);
        assert!(cam.distance >= MIN_CAMERA_DISTANCE_M);
        cam.zoom_by(1000.0);
        assert!(cam.distance <= MAX_CAMERA_DISTANCE_M);

        // Fit-to-bounds centers target and picks reasonable framing distance
        cam.fit_to_bounds(Vec3::new(-1.0, -0.5, 0.5), Vec3::new(1.0, 0.5, 2.5));
        assert!(approx(cam.target.x, 0.0));
        assert!(approx(cam.target.y, 0.0));
        assert!(approx(cam.target.z, 1.5));
        assert!(cam.distance > 1.5 && cam.distance < 8.0);
    }

    #[test]
    fn projection_orders_far_to_near_and_flags_exact_roi_containment() {
        let mut grid = RangeGrid::default();
        grid.rebuild(
            &[
                RangPoint {
                    x: 0,
                    y: 0,
                    distant: 3000,
                }, // far, inside ROI
                RangPoint {
                    x: 0,
                    y: 10,
                    distant: 1000,
                }, // near, inside ROI
                RangPoint {
                    x: -60,
                    y: 0,
                    distant: 2000,
                }, // outside ROI
            ],
            1,
        );
        let mut cloud = PointCloud::default();
        cloud.rebuild_from_grid(&grid);

        let cam = OrbitCamera::default();
        let basis = cam.basis(600.0, 600.0);
        let roi = Roi {
            min: Point { x: -20, y: -20 },
            max: Point { x: 20, y: 20 },
        };
        let mut scratch = ProjectionScratch::default();
        scratch.project_cloud(&cloud, Some(&roi), &basis, 600.0, 600.0);

        assert_eq!(scratch.ordered().len(), 3);
        // Farther point must appear before nearer point (painter's order)
        assert!(scratch.ordered()[0].depth >= scratch.ordered()[2].depth);
        let in_roi_count = scratch.ordered().iter().filter(|p| p.in_roi).count();
        assert_eq!(in_roi_count, 2);
    }
}
