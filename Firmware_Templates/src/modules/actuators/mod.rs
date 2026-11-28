//! Modules that drive outputs. `led` is instantiated directly and `servo` is
//! instantiated as children of the active `composite::lidar` module (see `board`).
//! `stepper` is not instantiated in the current image. Since Phase 1D no actuator
//! moves during construction (PIN-TPL-004).

pub mod led;
pub mod led_mapping;
pub mod servo;
pub mod servo_position;
pub mod stepper;
pub mod stepper_motion;
