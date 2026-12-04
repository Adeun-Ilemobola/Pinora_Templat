//! Native LiDAR visualization subsystem:
//! - [`geometry`]: 181×181 angular range grid, ROI/step validation, 40-band color scale,
//!   and 2D viewport transforms.
//! - [`point_cloud`]: 3D spherical-to-Cartesian conversion, shared `RangeGrid → PointCloud`
//!   cache, perspective [`point_cloud::OrbitCamera`], and O(N) depth-bucketed projection.
//! - [`viewport`]: 2D GPU `canvas` Heatmap viewport with 2-corner ROI selection.
//! - [`point_map_viewport`]: 3D GPU `canvas` interactive Point Map viewport.

pub mod geometry;
pub mod point_cloud;
pub mod point_map_viewport;
pub mod viewport;

/// Active visualization mode within the Pinora Studio LiDAR workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LidarVisualizationMode {
    /// Two-dimensional 181×181 angular range heatmap (also hosts 2D ROI selection).
    #[default]
    Heatmap,
    /// Interactive three-dimensional perspective point-cloud visualization.
    PointMap,
}

impl LidarVisualizationMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Heatmap => "Heatmap",
            Self::PointMap => "3D Point Map",
        }
    }
}
