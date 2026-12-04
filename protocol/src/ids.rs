//! Centralized shared protocol identifiers, module lookup IDs, and strongly typed
//! command/event routing enums.
//!
//! This module is the authoritative source of truth for shared device-level identifiers
//! consumed across `protocol`, `Firmware_Templates`, and `UI_GPUI`. Desktop-only UI
//! element IDs remain inside `UI_GPUI`.
//!
//! All definitions here are wire-compatible with protocol v2 (contract C-01 / C-05)
//! and introduce zero changes to JSON serialization formats.

use core::fmt;
use serde::{Deserialize, Serialize};

use crate::{ModuleCommand, ModuleEvent, ModuleType};

/// Reserved command ID for [`crate::SystemCommand`]s (contract C-05).
pub const SYSTEM_COMMAND_ID: &str = "SSI";

/// Reserved event source ID for firmware-level `SysLog` messages (contract C-05).
pub const SYSTEM_LOG_SOURCE_ID: &str = "log";

/// Well-known lookup IDs shared by composite hardware assemblies and standard board
/// wiring (`Firmware_Templates` and desktop resolution).
pub mod lookup {
    /// Default top-level lookup ID for the composite LiDAR assembly.
    pub const LIDAR: &str = "lidar";
    /// Child pan servo lookup ID owned by a composite LiDAR module.
    pub const LIDAR_SERVO_X: &str = "servo_x";
    /// Child tilt servo lookup ID owned by a composite LiDAR module.
    pub const LIDAR_SERVO_Y: &str = "servo_y";
    /// Child VL53L1X rangefinder lookup ID owned by a composite LiDAR module.
    pub const LIDAR_RANGEFINDER: &str = "rangefinder";
}

/// Strongly typed lookup identifier attached to a registered module (`Registration::lool_up_id`).
///
/// Distinct from the per-boot runtime UUID (`Registration::id`), lookup IDs identify
/// modules by their stable functional role or board name (for example `"lidar"`,
/// `"servo_x"`, `"led1"`).
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModuleLookupId(pub String);

impl ModuleLookupId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }

    pub fn eq_ignore_ascii_case(&self, other: &str) -> bool {
        self.0.eq_ignore_ascii_case(other)
    }
}

impl AsRef<str> for ModuleLookupId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ModuleLookupId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for ModuleLookupId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Display for ModuleLookupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Strongly typed child roles inside a composite LiDAR module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LidarChildRole {
    ServoX,
    ServoY,
    Rangefinder,
}

impl LidarChildRole {
    pub const ALL: [Self; 3] = [Self::ServoX, Self::ServoY, Self::Rangefinder];

    pub const fn lookup_id(self) -> &'static str {
        match self {
            Self::ServoX => lookup::LIDAR_SERVO_X,
            Self::ServoY => lookup::LIDAR_SERVO_Y,
            Self::Rangefinder => lookup::LIDAR_RANGEFINDER,
        }
    }

    pub const fn module_type(self) -> ModuleType {
        match self {
            Self::ServoX | Self::ServoY => ModuleType::Servo,
            Self::Rangefinder => ModuleType::Rangefinder,
        }
    }

    /// Resolves a LiDAR child role from its lookup ID (case-insensitive, supporting
    /// `*_x` / `*_y` suffixes for custom servo lookup names).
    pub fn from_lookup_id(id: &str) -> Option<Self> {
        let trimmed = id.trim();
        if trimmed.eq_ignore_ascii_case(lookup::LIDAR_SERVO_X)
            || trimmed.to_ascii_lowercase().ends_with("_x")
        {
            Some(Self::ServoX)
        } else if trimmed.eq_ignore_ascii_case(lookup::LIDAR_SERVO_Y)
            || trimmed.to_ascii_lowercase().ends_with("_y")
        {
            Some(Self::ServoY)
        } else if trimmed.eq_ignore_ascii_case(lookup::LIDAR_RANGEFINDER) {
            Some(Self::Rangefinder)
        } else {
            None
        }
    }
}

/// Strongly typed command family identifier corresponding 1:1 with [`ModuleCommand`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandId {
    Led,
    Servo,
    Lidar,
    Rangefinder,
    StepperMotor,
    Rfid,
    System,
}

impl CommandId {
    pub const ALL: [Self; 7] = [
        Self::Led,
        Self::Servo,
        Self::Lidar,
        Self::Rangefinder,
        Self::StepperMotor,
        Self::Rfid,
        Self::System,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Led => "Led",
            Self::Servo => "Servo",
            Self::Lidar => "Lidar",
            Self::Rangefinder => "Rangefinder",
            Self::StepperMotor => "StepperMotor",
            Self::Rfid => "Rfid",
            Self::System => "System",
        }
    }

    /// Returns the target [`ModuleType`] for module-scoped commands, or `None` for
    /// firmware-level [`CommandId::System`] commands.
    pub const fn target_module_type(self) -> Option<ModuleType> {
        match self {
            Self::Led => Some(ModuleType::Led),
            Self::Servo => Some(ModuleType::Servo),
            Self::Lidar => Some(ModuleType::Lidar),
            Self::Rangefinder => Some(ModuleType::Rangefinder),
            Self::StepperMotor => Some(ModuleType::StepperMotor),
            Self::Rfid => Some(ModuleType::Rfid),
            Self::System => None,
        }
    }
}

/// Strongly typed event family identifier corresponding 1:1 with [`ModuleEvent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventId {
    Led,
    Servo,
    Lidar,
    Button,
    SysLog,
    Rangefinder,
    StepperMotor,
    Imu,
    Rfid,
    RemoteReceiver,
}

impl EventId {
    pub const ALL: [Self; 10] = [
        Self::Led,
        Self::Servo,
        Self::Lidar,
        Self::Button,
        Self::SysLog,
        Self::Rangefinder,
        Self::StepperMotor,
        Self::Imu,
        Self::Rfid,
        Self::RemoteReceiver,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Led => "Led",
            Self::Servo => "Servo",
            Self::Lidar => "Lidar",
            Self::Button => "Button",
            Self::SysLog => "SysLog",
            Self::Rangefinder => "Rangefinder",
            Self::StepperMotor => "StepperMotor",
            Self::Imu => "Imu",
            Self::Rfid => "Rfid",
            Self::RemoteReceiver => "RemoteReceiver",
        }
    }

    pub const fn module_type(self) -> ModuleType {
        match self {
            Self::Led => ModuleType::Led,
            Self::Servo => ModuleType::Servo,
            Self::Lidar => ModuleType::Lidar,
            Self::Button => ModuleType::Button,
            Self::SysLog => ModuleType::SysLog,
            Self::Rangefinder => ModuleType::Rangefinder,
            Self::StepperMotor => ModuleType::StepperMotor,
            Self::Imu => ModuleType::Imu,
            Self::Rfid => ModuleType::Rfid,
            Self::RemoteReceiver => ModuleType::RemoteReceiver,
        }
    }
}

impl ModuleCommand {
    /// Returns the strongly typed [`CommandId`] for routing and inspection.
    pub const fn command_id(&self) -> CommandId {
        match self {
            Self::Led(_) => CommandId::Led,
            Self::Servo(_) => CommandId::Servo,
            Self::Lidar(_) => CommandId::Lidar,
            Self::Rangefinder(_) => CommandId::Rangefinder,
            Self::StepperMotor(_) => CommandId::StepperMotor,
            Self::Rfid(_) => CommandId::Rfid,
            Self::System(_) => CommandId::System,
        }
    }

    /// Returns the target [`ModuleType`], or `None` for system commands.
    pub const fn target_module_type(&self) -> Option<ModuleType> {
        self.command_id().target_module_type()
    }
}

impl ModuleEvent {
    /// Returns the strongly typed [`EventId`] for routing and log classification.
    pub const fn event_id(&self) -> EventId {
        match self {
            Self::Led(_) => EventId::Led,
            Self::Servo(_) => EventId::Servo,
            Self::Lidar(_) => EventId::Lidar,
            Self::Button(_) => EventId::Button,
            Self::SysLog(_) => EventId::SysLog,
            Self::Rangefinder(_) => EventId::Rangefinder,
            Self::StepperMotor(_) => EventId::StepperMotor,
            Self::Imu(_) => EventId::Imu,
            Self::Rfid(_) => EventId::Rfid,
            Self::RemoteReceiver(_) => EventId::RemoteReceiver,
        }
    }

    /// Returns the [`ModuleType`] associated with this event.
    pub const fn module_type(&self) -> ModuleType {
        self.event_id().module_type()
    }
}

impl ModuleType {
    /// Stable protocol label for this module family.
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Servo => "Servo",
            Self::Led => "LED",
            Self::Imu => "IMU",
            Self::LedCluster => "LED cluster",
            Self::Button => "Button",
            Self::Lidar => "LiDAR",
            Self::Rangefinder => "Rangefinder",
            Self::SysLog => "System log",
            Self::JoyStick => "Joystick",
            Self::StepperMotor => "Stepper motor",
            Self::Rfid => "RFID",
            Self::RemoteReceiver => "Remote receiver",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LedCommandPayload, LedEvent, SystemCommand};

    #[test]
    fn shared_ids_match_wire_contract_c05() {
        assert_eq!(SYSTEM_COMMAND_ID, "SSI");
        assert_eq!(SYSTEM_LOG_SOURCE_ID, "log");
        assert_eq!(LidarChildRole::ServoX.lookup_id(), "servo_x");
        assert_eq!(LidarChildRole::ServoY.lookup_id(), "servo_y");
        assert_eq!(LidarChildRole::Rangefinder.lookup_id(), "rangefinder");
    }

    #[test]
    fn lidar_child_role_resolves_standard_and_suffixed_lookup_ids() {
        assert_eq!(
            LidarChildRole::from_lookup_id("servo_x"),
            Some(LidarChildRole::ServoX)
        );
        assert_eq!(
            LidarChildRole::from_lookup_id("pan_X"),
            Some(LidarChildRole::ServoX)
        );
        assert_eq!(
            LidarChildRole::from_lookup_id("tilt_y"),
            Some(LidarChildRole::ServoY)
        );
        assert_eq!(
            LidarChildRole::from_lookup_id("RANGEFINDER"),
            Some(LidarChildRole::Rangefinder)
        );
        assert_eq!(LidarChildRole::from_lookup_id("led1"), None);
    }

    #[test]
    fn command_and_event_ids_map_cleanly_to_module_types() {
        let led_cmd = ModuleCommand::Led(LedCommandPayload::Toggle {});
        assert_eq!(led_cmd.command_id(), CommandId::Led);
        assert_eq!(led_cmd.target_module_type(), Some(ModuleType::Led));

        let sys_cmd = ModuleCommand::System(SystemCommand::Rediscover {});
        assert_eq!(sys_cmd.command_id(), CommandId::System);
        assert_eq!(sys_cmd.target_module_type(), None);

        let led_ev = ModuleEvent::Led(LedEvent::Brightness { level: 50 });
        assert_eq!(led_ev.event_id(), EventId::Led);
        assert_eq!(led_ev.module_type(), ModuleType::Led);
    }
}
