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
    /// Set by [`Self::clear_scan`] so trailing buffered chunks (`curr_chunk > 1`) from
    /// an earlier scan cannot repopulate cleared visualizations until a fresh scan starts.
    pub awaiting_new_scan: bool,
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
            awaiting_new_scan: false,
        }
    }
}

impl LidarState {
    /// Clears all accumulated scan measurements and scan-derived statistics from
    /// this authoritative state while preserving configured ROI bounds and scan state.
    ///
    /// Sets `awaiting_new_scan` so stale trailing chunks (`curr_chunk > 1`) from
    /// a previous sweep are ignored until a new scan begins.
    pub fn clear_scan(&mut self) {
        self.chunks.clear();
        self.points.clear();
        self.max_chunk = 0;
        self.curr_chunk = 0;
        self.scan_time = 0.0;
        self.target_reported = false;
        self.awaiting_new_scan = true;
        self.points_revision = self.points_revision.wrapping_add(1);
    }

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
                    self.awaiting_new_scan = false;
                    self.points_revision = self.points_revision.wrapping_add(1);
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
                if self.awaiting_new_scan {
                    if *curr_chunk == 1 {
                        self.awaiting_new_scan = false;
                    } else {
                        return;
                    }
                }
                // Recover if `ScanState::Scanning` was missed: chunk 1 starts a fresh scan map.
                if *curr_chunk == 1 {
                    self.chunks.clear();
                }
                self.chunks.insert(*curr_chunk, map.clone());
                self.max_chunk = *max_chunk;
                self.curr_chunk = *curr_chunk;
                self.points.clear();
                self.points.extend(self.chunks.values().flatten().cloned());
                self.points_revision = self.points_revision.wrapping_add(1);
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

    /// Clears accumulated scan measurements without sending hardware commands.
    pub fn clear_scan(&mut self) {
        self.state.clear_scan();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_scan_resets_measurements_preserves_roi_and_drops_stale_chunks() {
        let mut state = LidarState::default();
        state.apply(&LidarEvent::Roi {
            min: Point { x: -45, y: -30 },
            max: Point { x: 45, y: 30 },
        });
        state.apply(&LidarEvent::Target {
            point: Point { x: 10, y: -5 },
        });
        state.apply(&LidarEvent::ScanState {
            state: ScanState::Scanning,
            scan_time: 0.0,
        });
        state.apply(&LidarEvent::PointMap {
            max_chunk: 3,
            curr_chunk: 1,
            map: vec![RangPoint {
                x: 0,
                y: 0,
                distant: 1200,
            }],
        });
        state.apply(&LidarEvent::ScanState {
            state: ScanState::StopScan,
            scan_time: 1.4,
        });

        let rev_before = state.points_revision;
        state.clear_scan();
        assert!(state.points.is_empty());
        assert!(state.chunks.is_empty());
        assert_eq!(state.max_chunk, 0);
        assert_eq!(state.curr_chunk, 0);
        assert_eq!(state.scan_time, 0.0);
        assert!(!state.target_reported);
        assert!(state.awaiting_new_scan);
        assert_eq!(state.points_revision, rev_before + 1);
        // Configured ROI and scan_state remain intact
        assert_eq!(state.roi_min, Point { x: -45, y: -30 });
        assert_eq!(state.roi_max, Point { x: 45, y: 30 });
        assert_eq!(state.scan_state, ScanState::StopScan);

        // Trailing buffered chunks (curr_chunk > 1) must be discarded after clear_scan
        state.apply(&LidarEvent::PointMap {
            max_chunk: 3,
            curr_chunk: 2,
            map: vec![RangPoint {
                x: 5,
                y: 5,
                distant: 900,
            }],
        });
        assert!(state.points.is_empty());
        assert!(state.awaiting_new_scan);

        // Repeated clear_scan on an already-empty state is safe & idempotent
        state.clear_scan();
        assert!(state.points.is_empty());
        assert!(state.awaiting_new_scan);

        // A fresh scan boundary (chunk 1 or ScanState::Scanning) re-opens accumulation
        state.apply(&LidarEvent::PointMap {
            max_chunk: 2,
            curr_chunk: 1,
            map: vec![RangPoint {
                x: -10,
                y: 15,
                distant: 1850,
            }],
        });
        assert!(!state.awaiting_new_scan);
        assert_eq!(state.points.len(), 1);
        assert_eq!(state.points[0].distant, 1850);
    }
}
