//! Hardware modules, grouped by role. Each implements `core::module::Module`.
//!
//! Active startup wiring lives in `board/mod.rs` (currently LEDs and the LiDAR
//! composite with its child servos and rangefinder).

pub mod actuators;
pub mod composite;
pub mod sensors;
