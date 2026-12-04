//! Self-contained composite LiDAR desktop module: ROI, target, scan state, and
//! chunked serpentine `PointMap` accumulation.
//!
//! Because LiDAR occupies its own dedicated spatial workspace (`pages::lidar::LidarPage`),
//! [`LidarModule::is_visible_on_dashboard`] returns `false` while still participating
//! fully in [`crate::modules::ModuleHandler`] registration, event routing, and lifecycle.

use std::any::Any;
use std::collections::BTreeMap;

use pinora_protocol::{LidarEvent, ModuleEvent, Point, RangPoint, Registration, ScanState};

use crate::modules::{Module, ModuleMeta};

/// LiDAR telemetry and accumulated 181×181 scan buffer reported by the ESP32.
#[derive(Debug, Clone, PartialEq)]
pub struct LidarState {
    pub roi_min: Point,
    pub roi_max: Point,
    pub target: Point,
    pub target_reported: bool,
    pub scan_state: ScanState,
    pub scan_time: f32,
    pub max_chunk: i32,
    pub curr_chunk: i32,
    pub chunks: BTreeMap<i32, Vec<RangPoint>>,
    pub points: Vec<RangPoint>,
    /// Incremented whenever `points` changes so canvas caches detect updates in O(1).
    pub points_revision: u64,
}

impl Default for LidarState {
    fn default() -> Self {
        Self {
            roi_min: Point { x: 0, y: 0 },
            roi_max: Point { x: 0, y: 0 },
            target: Point { x: 0, y: 0 },
            target_reported: false,
            scan_state: ScanState::Idol,
            scan_time: 0.0,
            max_chunk: 0,
            curr_chunk: 0,
            chunks: BTreeMap::new(),
            points: Vec::new(),
            points_revision: 0,
        }
    }
}

impl LidarState {
    pub fn apply(&mut self, event: &LidarEvent) {
        match event {
            LidarEvent::Roi { min, max } => {
                self.roi_min = min.clone();
                self.roi_max = max.clone();
            }
            LidarEvent::Target { point } => {
                self.target = point.clone();
                self.target_reported = true;
            }
            LidarEvent::ScanState { state, scan_time } => {
                // A replayed `Scanning` after rediscovery belongs to the same scan.
                let starting =
                    *state == ScanState::Scanning && self.scan_state != ScanState::Scanning;
                if starting {
                    self.chunks.clear();
                    self.points.clear();
                    self.max_chunk = 0;
                    self.curr_chunk = 0;
                    self.points_revision += 1;
                }
                self.scan_state = *state;
                self.scan_time = *scan_time;
            }
            LidarEvent::PointMap {
                max_chunk,
                curr_chunk,
                map,
            } => {
                if *curr_chunk < 1 {
                    return;
                }
                // Recover if `ScanState::Scanning` was missed: chunk 1 starts a fresh scan map.
                if *curr_chunk == 1 {
                    self.chunks.clear();
                }
                self.chunks.insert(*curr_chunk, map.clone());
                self.max_chunk = *max_chunk;
                self.curr_chunk = *curr_chunk;
                self.points = self.chunks.values().flatten().cloned().collect();
                self.points_revision += 1;
            }
        }
    }
}

/// Self-contained composite LiDAR desktop module.
pub struct LidarModule {
    meta: ModuleMeta,
    state: LidarState,
}

impl LidarModule {
    pub fn new(reg: &Registration) -> Self {
        Self {
            meta: ModuleMeta::from_registration(reg),
            state: LidarState::default(),
        }
    }

    pub fn state(&self) -> &LidarState {
        &self.state
    }
}

impl Module for LidarModule {
    fn meta(&self) -> &ModuleMeta {
        &self.meta
    }

    fn meta_mut(&mut self) -> &mut ModuleMeta {
        &mut self.meta
    }

    fn is_visible_on_dashboard(&self) -> bool {
        // LiDAR renders on its dedicated spatial workspace route (`Route::Lidar`).
        false
    }

    fn handle_event(&mut self, event: &ModuleEvent) -> bool {
        let ModuleEvent::Lidar(ev) = event else {
            return false;
        };
        self.state.apply(ev);
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
