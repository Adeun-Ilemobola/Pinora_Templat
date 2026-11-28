//! Modules that read inputs. `rangefinder` is instantiated as a child of the active
//! LiDAR composite in `board/mod.rs`; the remaining sensor modules are compiled but
//! inactive in the current image.

pub mod button;
pub mod imu;
pub mod joystick;
pub mod nec;
pub mod rangefinder;
pub mod remote_receiver;
pub mod rfid;
pub mod rfid_record;
