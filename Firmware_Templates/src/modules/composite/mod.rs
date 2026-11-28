//! Modules that own other modules. Children are registered and directly routable via
//! `Module::child_mut` from the main dispatcher (PIN-TPL-017).

pub mod lidar;
pub mod lidar_scan;
