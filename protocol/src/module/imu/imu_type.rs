use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
pub struct RawAxes {
    pub x: i16,
    pub y: i16,
    pub z: i16,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
pub struct Axes {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Axes {
    // Public API (contract C-08), so it keeps its name instead of implementing `Add`.
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, axes: &Axes) -> Axes {
        Axes {
            x: self.x + axes.x,
            y: self.y + axes.y,
            z: self.z + axes.z,
        }
    }

    pub fn divide(self, amount: u16) -> Axes {
        if amount == 0 {
            return Axes {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            };
        }
        Axes {
            x: self.x / amount as f32,
            y: self.y / amount as f32,
            z: self.z / amount as f32,
        }
    }
}

impl RawAxes {
    pub fn scale(self, sensitivity: f32) -> Axes {
        if sensitivity == 0.0 || !sensitivity.is_finite() {
            return Axes {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            };
        }
        Axes {
            x: self.x as f32 / sensitivity,
            y: self.y as f32 / sensitivity,
            z: self.z as f32 / sensitivity,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum MpuDeviceMode {
    Collecting,
    Idle,
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "event_type")]
pub enum ImuEvent {
    Gyro { raw_axes: RawAxes, axes: Axes },
    Accel { raw_axes: RawAxes, axes: Axes },
    Mode { mode: MpuDeviceMode },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divide_by_zero_returns_zero_axes() {
        let a = Axes {
            x: 1.0,
            y: -2.0,
            z: 3.0,
        };
        assert_eq!(
            a.divide(0),
            Axes {
                x: 0.0,
                y: 0.0,
                z: 0.0
            }
        );
    }

    #[test]
    fn scale_with_zero_or_non_finite_sensitivity_returns_zero_axes() {
        let r = RawAxes {
            x: 100,
            y: -200,
            z: 300,
        };
        let zero = Axes {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        assert_eq!(r.scale(0.0), zero);
        assert_eq!(r.scale(f32::NAN), zero);
        assert_eq!(r.scale(f32::INFINITY), zero);
    }
}
