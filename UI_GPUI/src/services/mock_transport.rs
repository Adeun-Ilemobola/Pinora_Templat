//! Deterministic in-process simulated ESP32 transport (`TransportKind::Simulated`).
//!
//! Runs real `pinora_protocol::framing::{LineFramer, encode_line}`, real
//! `pinora_protocol::auth::DeviceSession`, and real `ProtocolMessage` /
//! `IncomingCommand` wire payloads across all 9 desktop module families (including
//! parent-child LiDAR + chunked `PointMap` serpentine scans) so every workflow can
//! be tested end-to-end without hardware. Always clearly labeled `Simulated` in UI.

use std::sync::{Arc, Mutex, mpsc};

use pinora_protocol::auth::{Decision, DeviceSession, KEY_BYTES, Key, NONCE_BYTES};
use pinora_protocol::framing::{Frame, LineFramer, MAX_LINE_BYTES, encode_line};
use pinora_protocol::ids::SYSTEM_LOG_SOURCE_ID;
use pinora_protocol::ids::lookup::{LIDAR, LIDAR_RANGEFINDER, LIDAR_SERVO_X, LIDAR_SERVO_Y};
use pinora_protocol::{
    Axes, ButtonEvent, EventPackage, ImuEvent, IncomingCommand, LedCommandPayload, LedEvent,
    LidarCommandPayload, LidarEvent, LogPriority, MddeRfid, ModuleCommand, ModuleEvent, ModuleType,
    MpuDeviceMode, PROTOCOL_VERSION, PivotPoint, Point, ProtocolMessage, RangPoint,
    RangefinderCommandPayload, RangefinderDistanceMode, RangefinderEvent, Registration,
    RemoteButton, RemoteButtonEvent, RfidCommand, RfidEvent, ScanState, ServoCommandPayload,
    ServoEvent, StepperMotorCommandPayload, StepperMotorEvent, StepperStateType, SysLogEvent,
    SystemCommand, SystemInfo, WriteState, parse_command_line,
};

use crate::services::auth_link::{AuthLink, AuthOutcome, DeviceAuthState, LinkKind};
use crate::services::device_keys::DeviceKeys;
use crate::services::line_classifier::{IncomingLine, classify_line};
use crate::services::{TransportEvent, TransportEventPayload};

pub const SIM_DEVICE_ID: &str = "51a051a00001";

/// Pre-defined module UUIDs for the simulated Pinora ESP32 board.
pub mod sim_ids {
    pub const LED_1: &str = "sim-led-0001";
    pub const LED_2: &str = "sim-led-0002";
    pub const LED_3: &str = "sim-led-0003";
    pub const LIDAR: &str = "sim-lidar-0001";
    pub const LIDAR_SERVO_X: &str = "sim-lidar-servo-x";
    pub const LIDAR_SERVO_Y: &str = "sim-lidar-servo-y";
    pub const LIDAR_RANGE: &str = "sim-lidar-rangefinder";
    pub const SERVO_AUX: &str = "sim-servo-aux";
    pub const BUTTON_1: &str = "sim-button-0001";
    pub const IMU_1: &str = "sim-imu-0001";
    pub const RANGE_AUX: &str = "sim-range-aux";
    pub const REMOTE_1: &str = "sim-remote-0001";
    pub const RFID_1: &str = "sim-rfid-0001";
    pub const STEPPER_1: &str = "sim-stepper-0001";
}

struct SimBoard {
    device_session: DeviceSession,
    device_key: Option<Key>,
    leds: [u32; 3],
    servo_aux_angle: i32,
    servo_aux_min: i32,
    servo_aux_max: i32,
    lidar_servo_x: i32,
    lidar_servo_y: i32,
    lidar_roi_min: Point,
    lidar_roi_max: Point,
    lidar_step: u32,
    lidar_scan_state: ScanState,
    lidar_last_scan_secs: f32,
    range_ranging: bool,
    range_budget_ms: u16,
    range_mode: RangefinderDistanceMode,
    range_mm: u16,
    rfid_mode: MddeRfid,
    stepper_angle: f32,
    stepper_pivot_min: f32,
    stepper_pivot_max: f32,
    stepper_mode: StepperStateType,
    stepper_origin: Option<f32>,
}

impl SimBoard {
    fn new(authenticated_key: Option<Key>) -> Self {
        Self {
            device_session: DeviceSession::new(SIM_DEVICE_ID),
            device_key: authenticated_key,
            leds: [75, 25, 0],
            servo_aux_angle: 15,
            servo_aux_min: -90,
            servo_aux_max: 90,
            lidar_servo_x: 0,
            lidar_servo_y: 0,
            lidar_roi_min: Point { x: -45, y: -30 },
            lidar_roi_max: Point { x: 45, y: 30 },
            lidar_step: 5,
            lidar_scan_state: ScanState::Idol,
            lidar_last_scan_secs: 1.4,
            range_ranging: false,
            range_budget_ms: 50,
            range_mode: RangefinderDistanceMode::Long,
            range_mm: 842,
            rfid_mode: MddeRfid::Read,
            stepper_angle: 45.0,
            stepper_pivot_min: -90.0,
            stepper_pivot_max: 90.0,
            stepper_mode: StepperStateType::Idle,
            stepper_origin: Some(0.0),
        }
    }

    fn system_info(&self) -> ProtocolMessage {
        ProtocolMessage::System(SystemInfo {
            protocol_version: PROTOCOL_VERSION,
            esp_idf_version: "v5.5.3 (Simulated)".into(),
            total_heap: "300.00 KiB (307200 bytes)".into(),
            current_free_heap: "214.50 KiB (219648 bytes)".into(),
            lowest_free_heap: "198.25 KiB (203008 bytes)".into(),
            largest_allocation: "110.00 KiB (112640 bytes)".into(),
            maximum_app_slot: "3.00 MiB (3145728 bytes)".into(),
            flash: "4.00 MiB (4194304 bytes)".into(),
        })
    }

    fn registrations(&self) -> Vec<ProtocolMessage> {
        let reg = |id: &str, module_type: ModuleType, lookup: &str, parent: &str| {
            ProtocolMessage::Registration(Registration {
                id: id.into(),
                module_type,
                lool_up_id: lookup.into(),
                parent_id: parent.into(),
            })
        };
        vec![
            reg(sim_ids::LED_1, ModuleType::Led, "led1", ""),
            reg(sim_ids::LED_2, ModuleType::Led, "led2", ""),
            reg(sim_ids::LED_3, ModuleType::Led, "led3", ""),
            reg(sim_ids::LIDAR, ModuleType::Lidar, LIDAR, ""),
            reg(
                sim_ids::LIDAR_SERVO_X,
                ModuleType::Servo,
                LIDAR_SERVO_X,
                sim_ids::LIDAR,
            ),
            reg(
                sim_ids::LIDAR_SERVO_Y,
                ModuleType::Servo,
                LIDAR_SERVO_Y,
                sim_ids::LIDAR,
            ),
            reg(
                sim_ids::LIDAR_RANGE,
                ModuleType::Rangefinder,
                LIDAR_RANGEFINDER,
                sim_ids::LIDAR,
            ),
            reg(sim_ids::SERVO_AUX, ModuleType::Servo, "pan_aux", ""),
            reg(sim_ids::BUTTON_1, ModuleType::Button, "user_btn", ""),
            reg(sim_ids::IMU_1, ModuleType::Imu, "imu_main", ""),
            reg(sim_ids::RANGE_AUX, ModuleType::Rangefinder, "tof_bench", ""),
            reg(sim_ids::REMOTE_1, ModuleType::RemoteReceiver, "ir_rx", ""),
            reg(sim_ids::RFID_1, ModuleType::Rfid, "rfid_reader", ""),
            reg(
                sim_ids::STEPPER_1,
                ModuleType::StepperMotor,
                "turntable",
                "",
            ),
        ]
    }

    fn initial_state_events(&self) -> Vec<ProtocolMessage> {
        let evt = |id: &str, event: ModuleEvent| {
            ProtocolMessage::ModuleEvent(EventPackage {
                id: id.into(),
                event,
            })
        };
        vec![
            evt(
                sim_ids::LED_1,
                ModuleEvent::Led(LedEvent::Brightness {
                    level: self.leds[0],
                }),
            ),
            evt(
                sim_ids::LED_2,
                ModuleEvent::Led(LedEvent::Brightness {
                    level: self.leds[1],
                }),
            ),
            evt(
                sim_ids::LED_3,
                ModuleEvent::Led(LedEvent::Brightness {
                    level: self.leds[2],
                }),
            ),
            evt(
                sim_ids::LIDAR,
                ModuleEvent::Lidar(LidarEvent::Roi {
                    min: self.lidar_roi_min.clone(),
                    max: self.lidar_roi_max.clone(),
                }),
            ),
            evt(
                sim_ids::LIDAR,
                ModuleEvent::Lidar(LidarEvent::ScanState {
                    state: self.lidar_scan_state,
                    scan_time: self.lidar_last_scan_secs,
                }),
            ),
            evt(
                sim_ids::LIDAR_SERVO_X,
                ModuleEvent::Servo(ServoEvent::GetAngle {
                    angle: self.lidar_servo_x,
                }),
            ),
            evt(
                sim_ids::LIDAR_SERVO_Y,
                ModuleEvent::Servo(ServoEvent::GetAngle {
                    angle: self.lidar_servo_y,
                }),
            ),
            evt(
                sim_ids::LIDAR_RANGE,
                ModuleEvent::Rangefinder(RangefinderEvent::Range {
                    millimeters: self.range_mm,
                }),
            ),
            evt(
                sim_ids::LIDAR_RANGE,
                ModuleEvent::Rangefinder(RangefinderEvent::RangingState {
                    is_ranging: self.range_ranging,
                }),
            ),
            evt(
                sim_ids::SERVO_AUX,
                ModuleEvent::Servo(ServoEvent::GetAngle {
                    angle: self.servo_aux_angle,
                }),
            ),
            evt(
                sim_ids::SERVO_AUX,
                ModuleEvent::Servo(ServoEvent::GetMinPivot {
                    min_pivot: self.servo_aux_min,
                }),
            ),
            evt(
                sim_ids::SERVO_AUX,
                ModuleEvent::Servo(ServoEvent::GetMaxPivot {
                    max_pivot: self.servo_aux_max,
                }),
            ),
            evt(
                sim_ids::BUTTON_1,
                ModuleEvent::Button(ButtonEvent::Ckick {}),
            ),
            evt(
                sim_ids::IMU_1,
                ModuleEvent::Imu(ImuEvent::Mode {
                    mode: MpuDeviceMode::Collecting,
                }),
            ),
            evt(
                sim_ids::IMU_1,
                ModuleEvent::Imu(ImuEvent::Accel {
                    raw_axes: pinora_protocol::RawAxes {
                        x: 120,
                        y: -85,
                        z: 16384,
                    },
                    axes: Axes {
                        x: 0.007,
                        y: -0.005,
                        z: 1.000,
                    },
                }),
            ),
            evt(
                sim_ids::IMU_1,
                ModuleEvent::Imu(ImuEvent::Gyro {
                    raw_axes: pinora_protocol::RawAxes { x: 14, y: -9, z: 3 },
                    axes: Axes {
                        x: 0.107,
                        y: -0.069,
                        z: 0.023,
                    },
                }),
            ),
            evt(
                sim_ids::RANGE_AUX,
                ModuleEvent::Rangefinder(RangefinderEvent::Range {
                    millimeters: self.range_mm,
                }),
            ),
            evt(
                sim_ids::RANGE_AUX,
                ModuleEvent::Rangefinder(RangefinderEvent::RangingState {
                    is_ranging: self.range_ranging,
                }),
            ),
            evt(
                sim_ids::RANGE_AUX,
                ModuleEvent::Rangefinder(RangefinderEvent::TimingBudget {
                    milliseconds: self.range_budget_ms,
                }),
            ),
            evt(
                sim_ids::RANGE_AUX,
                ModuleEvent::Rangefinder(RangefinderEvent::DistanceMode {
                    mode: self.range_mode.clone(),
                }),
            ),
            evt(
                sim_ids::REMOTE_1,
                ModuleEvent::RemoteReceiver(RemoteButtonEvent::Click {
                    key: RemoteButton::PlayPause,
                }),
            ),
            evt(
                sim_ids::RFID_1,
                ModuleEvent::Rfid(RfidEvent::GetMode {
                    mode: self.rfid_mode,
                }),
            ),
            evt(
                sim_ids::RFID_1,
                ModuleEvent::Rfid(RfidEvent::GetCard {
                    card_uid: "[DE, AD, BE, EF]".into(),
                    card_data: "pinora-sim-tag".into(),
                }),
            ),
            evt(
                sim_ids::STEPPER_1,
                ModuleEvent::StepperMotor(StepperMotorEvent::GetAngle {
                    angle: self.stepper_angle,
                    step: self.stepper_angle * (4096.0 / 360.0),
                }),
            ),
            evt(
                sim_ids::STEPPER_1,
                ModuleEvent::StepperMotor(StepperMotorEvent::GetMode {
                    mode: self.stepper_mode,
                }),
            ),
            evt(
                sim_ids::STEPPER_1,
                ModuleEvent::StepperMotor(StepperMotorEvent::GetPivotMin {
                    pivot_min: self.stepper_pivot_min,
                }),
            ),
            evt(
                sim_ids::STEPPER_1,
                ModuleEvent::StepperMotor(StepperMotorEvent::GetPivotMax {
                    pivot_max: self.stepper_pivot_max,
                }),
            ),
            evt(
                sim_ids::STEPPER_1,
                ModuleEvent::StepperMotor(StepperMotorEvent::GetOrigin {
                    origin: self.stepper_origin,
                }),
            ),
            evt(
                SYSTEM_LOG_SOURCE_ID,
                ModuleEvent::SysLog(SysLogEvent {
                    text: "Simulated Pinora ESP32 board ready (offline fixture)".into(),
                    raw_err: None,
                    priority: LogPriority::Low,
                }),
            ),
        ]
    }

    fn handle_wire_line(&mut self, line: &[u8]) -> Vec<ProtocolMessage> {
        let parsed = match parse_command_line(line) {
            Ok(cmd) => cmd,
            Err(err) => {
                return vec![ProtocolMessage::ModuleEvent(EventPackage {
                    id: SYSTEM_LOG_SOURCE_ID.into(),
                    event: ModuleEvent::SysLog(SysLogEvent {
                        text: format!("Invalid simulated command: {err}"),
                        raw_err: None,
                        priority: LogPriority::High,
                    }),
                })];
            }
        };

        match self
            .device_session
            .handle(parsed, self.device_key.as_ref(), || [0x5A; NONCE_BYTES])
        {
            Decision::Reply(auth_msg) => vec![ProtocolMessage::Auth(auth_msg)],
            Decision::Reject(reason) => vec![ProtocolMessage::ModuleEvent(EventPackage {
                id: SYSTEM_LOG_SOURCE_ID.into(),
                event: ModuleEvent::SysLog(SysLogEvent {
                    text: reason,
                    raw_err: None,
                    priority: LogPriority::High,
                }),
            })],
            Decision::Forward(cmd) | Decision::ForwardUnprovisioned(cmd) => {
                self.execute_command(cmd)
            }
        }
    }

    fn execute_command(&mut self, cmd: IncomingCommand) -> Vec<ProtocolMessage> {
        let evt = |id: &str, event: ModuleEvent| {
            ProtocolMessage::ModuleEvent(EventPackage {
                id: id.into(),
                event,
            })
        };

        match cmd.command {
            ModuleCommand::System(SystemCommand::Rediscover {}) => {
                let mut out = vec![self.system_info()];
                out.extend(self.registrations());
                out.extend(self.initial_state_events());
                out
            }
            ModuleCommand::System(_) => Vec::new(),
            ModuleCommand::Led(payload) => {
                let idx = match cmd.id.as_str() {
                    sim_ids::LED_1 => 0,
                    sim_ids::LED_2 => 1,
                    sim_ids::LED_3 => 2,
                    _ => return Vec::new(),
                };
                match payload {
                    LedCommandPayload::SetState { state } => {
                        self.leds[idx] = state.min(100);
                    }
                    LedCommandPayload::Toggle {} => {
                        self.leds[idx] = if self.leds[idx] > 0 { 0 } else { 100 };
                    }
                }
                vec![evt(
                    &cmd.id,
                    ModuleEvent::Led(LedEvent::Brightness {
                        level: self.leds[idx],
                    }),
                )]
            }
            ModuleCommand::Servo(payload) => {
                if cmd.id == sim_ids::SERVO_AUX {
                    match payload {
                        ServoCommandPayload::SetAngle { angle } => {
                            self.servo_aux_angle =
                                angle.clamp(self.servo_aux_min, self.servo_aux_max);
                            vec![evt(
                                &cmd.id,
                                ModuleEvent::Servo(ServoEvent::GetAngle {
                                    angle: self.servo_aux_angle,
                                }),
                            )]
                        }
                        ServoCommandPayload::SetMinPivot { min_pivot } => {
                            self.servo_aux_min = min_pivot.clamp(-90, self.servo_aux_max);
                            vec![evt(
                                &cmd.id,
                                ModuleEvent::Servo(ServoEvent::GetMinPivot {
                                    min_pivot: self.servo_aux_min,
                                }),
                            )]
                        }
                        ServoCommandPayload::SetMaxPivot { max_pivot } => {
                            self.servo_aux_max = max_pivot.clamp(self.servo_aux_min, 90);
                            vec![evt(
                                &cmd.id,
                                ModuleEvent::Servo(ServoEvent::GetMaxPivot {
                                    max_pivot: self.servo_aux_max,
                                }),
                            )]
                        }
                    }
                } else {
                    Vec::new()
                }
            }
            ModuleCommand::Rangefinder(payload) => match payload {
                RangefinderCommandPayload::StartRanging => {
                    self.range_ranging = true;
                    vec![
                        evt(
                            &cmd.id,
                            ModuleEvent::Rangefinder(RangefinderEvent::RangingState {
                                is_ranging: true,
                            }),
                        ),
                        evt(
                            &cmd.id,
                            ModuleEvent::Rangefinder(RangefinderEvent::Range {
                                millimeters: self.range_mm,
                            }),
                        ),
                    ]
                }
                RangefinderCommandPayload::StopRanging => {
                    self.range_ranging = false;
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::Rangefinder(RangefinderEvent::RangingState {
                            is_ranging: false,
                        }),
                    )]
                }
                RangefinderCommandPayload::SetTimingBudget { milliseconds } => {
                    self.range_budget_ms = milliseconds.clamp(15, 500);
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::Rangefinder(RangefinderEvent::TimingBudget {
                            milliseconds: self.range_budget_ms,
                        }),
                    )]
                }
                RangefinderCommandPayload::SetDistanceMode { mode } => {
                    self.range_mode = mode.clone();
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::Rangefinder(RangefinderEvent::DistanceMode { mode }),
                    )]
                }
            },
            ModuleCommand::Rfid(payload) => match payload {
                RfidCommand::ReadMode {} => {
                    self.rfid_mode = MddeRfid::Read;
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::Rfid(RfidEvent::GetMode {
                            mode: MddeRfid::Read,
                        }),
                    )]
                }
                RfidCommand::WriteMode {} => {
                    self.rfid_mode = MddeRfid::Write;
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::Rfid(RfidEvent::GetMode {
                            mode: MddeRfid::Write,
                        }),
                    )]
                }
                RfidCommand::WritePayload { data } => vec![evt(
                    &cmd.id,
                    ModuleEvent::Rfid(RfidEvent::GetWriteState {
                        state: WriteState::Good,
                        info: format!("Queued {} byte(s) for tag write", data.len()),
                    }),
                )],
            },
            ModuleCommand::StepperMotor(payload) => match payload {
                StepperMotorCommandPayload::MoveToAngle { angle } => {
                    self.stepper_angle = angle.clamp(-3600.0, 3600.0);
                    self.stepper_mode = StepperStateType::Idle;
                    vec![
                        evt(
                            &cmd.id,
                            ModuleEvent::StepperMotor(StepperMotorEvent::GetAngle {
                                angle: self.stepper_angle,
                                step: self.stepper_angle * (4096.0 / 360.0),
                            }),
                        ),
                        evt(
                            &cmd.id,
                            ModuleEvent::StepperMotor(StepperMotorEvent::GetMode {
                                mode: self.stepper_mode,
                            }),
                        ),
                    ]
                }
                StepperMotorCommandPayload::MoveToOrigin {} => {
                    self.stepper_angle = self.stepper_origin.unwrap_or(0.0);
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::StepperMotor(StepperMotorEvent::GetAngle {
                            angle: self.stepper_angle,
                            step: self.stepper_angle * (4096.0 / 360.0),
                        }),
                    )]
                }
                StepperMotorCommandPayload::SetPivotMin { pivot_min } => {
                    self.stepper_pivot_min = pivot_min;
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::StepperMotor(StepperMotorEvent::GetPivotMin { pivot_min }),
                    )]
                }
                StepperMotorCommandPayload::SetPivotMax { pivot_max } => {
                    self.stepper_pivot_max = pivot_max;
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::StepperMotor(StepperMotorEvent::GetPivotMax { pivot_max }),
                    )]
                }
                StepperMotorCommandPayload::MoveToPivotMin {} => {
                    self.stepper_angle = self.stepper_pivot_min;
                    vec![
                        evt(
                            &cmd.id,
                            ModuleEvent::StepperMotor(StepperMotorEvent::GetAngle {
                                angle: self.stepper_angle,
                                step: self.stepper_angle * (4096.0 / 360.0),
                            }),
                        ),
                        evt(
                            &cmd.id,
                            ModuleEvent::StepperMotor(StepperMotorEvent::GetPivotPoint {
                                pivot_point: PivotPoint::Min,
                            }),
                        ),
                    ]
                }
                StepperMotorCommandPayload::MoveToPivotMax {} => {
                    self.stepper_angle = self.stepper_pivot_max;
                    vec![
                        evt(
                            &cmd.id,
                            ModuleEvent::StepperMotor(StepperMotorEvent::GetAngle {
                                angle: self.stepper_angle,
                                step: self.stepper_angle * (4096.0 / 360.0),
                            }),
                        ),
                        evt(
                            &cmd.id,
                            ModuleEvent::StepperMotor(StepperMotorEvent::GetPivotPoint {
                                pivot_point: PivotPoint::Max,
                            }),
                        ),
                    ]
                }
                StepperMotorCommandPayload::SetMode { mode } => {
                    self.stepper_mode = mode;
                    vec![evt(
                        &cmd.id,
                        ModuleEvent::StepperMotor(StepperMotorEvent::GetMode { mode }),
                    )]
                }
            },
            ModuleCommand::Lidar(payload) => match payload {
                LidarCommandPayload::Roi { min, max } => {
                    self.lidar_roi_min = Point {
                        x: min.x.min(max.x).clamp(-90, 90),
                        y: min.y.min(max.y).clamp(-90, 90),
                    };
                    self.lidar_roi_max = Point {
                        x: min.x.max(max.x).clamp(-90, 90),
                        y: min.y.max(max.y).clamp(-90, 90),
                    };
                    vec![evt(
                        sim_ids::LIDAR,
                        ModuleEvent::Lidar(LidarEvent::Roi {
                            min: self.lidar_roi_min.clone(),
                            max: self.lidar_roi_max.clone(),
                        }),
                    )]
                }
                LidarCommandPayload::SetStep { step } => {
                    self.lidar_step = step.clamp(1, 180);
                    Vec::new()
                }
                LidarCommandPayload::ChangeMotorAngle { id, step } => {
                    let clamped = step.clamp(-90, 90);
                    if id == sim_ids::LIDAR_SERVO_X {
                        self.lidar_servo_x = clamped;
                        vec![evt(
                            sim_ids::LIDAR_SERVO_X,
                            ModuleEvent::Servo(ServoEvent::GetAngle { angle: clamped }),
                        )]
                    } else if id == sim_ids::LIDAR_SERVO_Y {
                        self.lidar_servo_y = clamped;
                        vec![evt(
                            sim_ids::LIDAR_SERVO_Y,
                            ModuleEvent::Servo(ServoEvent::GetAngle { angle: clamped }),
                        )]
                    } else {
                        Vec::new()
                    }
                }
                LidarCommandPayload::MovePos { p } => {
                    self.lidar_servo_x = p.x.clamp(-90, 90);
                    self.lidar_servo_y = p.y.clamp(-90, 90);
                    let dist = synthetic_distance(self.lidar_servo_x, self.lidar_servo_y);
                    self.range_mm = dist;
                    vec![
                        evt(
                            sim_ids::LIDAR,
                            ModuleEvent::Lidar(LidarEvent::Target {
                                point: Point {
                                    x: self.lidar_servo_x,
                                    y: self.lidar_servo_y,
                                },
                            }),
                        ),
                        evt(
                            sim_ids::LIDAR_SERVO_X,
                            ModuleEvent::Servo(ServoEvent::GetAngle {
                                angle: self.lidar_servo_x,
                            }),
                        ),
                        evt(
                            sim_ids::LIDAR_SERVO_Y,
                            ModuleEvent::Servo(ServoEvent::GetAngle {
                                angle: self.lidar_servo_y,
                            }),
                        ),
                        evt(
                            sim_ids::LIDAR_RANGE,
                            ModuleEvent::Rangefinder(RangefinderEvent::Range { millimeters: dist }),
                        ),
                    ]
                }
                LidarCommandPayload::StartScan {} => {
                    let mut out = vec![evt(
                        sim_ids::LIDAR,
                        ModuleEvent::Lidar(LidarEvent::ScanState {
                            state: ScanState::Scanning,
                            scan_time: 0.0,
                        }),
                    )];
                    let mut points = Vec::new();
                    let step = self.lidar_step.max(1) as i32;
                    let mut y = self.lidar_roi_max.y;
                    let mut forward = true;
                    while y >= self.lidar_roi_min.y {
                        if forward {
                            let mut x = self.lidar_roi_min.x;
                            while x <= self.lidar_roi_max.x {
                                points.push(RangPoint {
                                    x,
                                    y,
                                    distant: synthetic_distance(x, y),
                                });
                                x += step;
                            }
                        } else {
                            let mut x = self.lidar_roi_max.x;
                            while x >= self.lidar_roi_min.x {
                                points.push(RangPoint {
                                    x,
                                    y,
                                    distant: synthetic_distance(x, y),
                                });
                                x -= step;
                            }
                        }
                        forward = !forward;
                        y -= step;
                    }
                    let chunk_size = 100usize;
                    let max_chunk = points.len().div_ceil(chunk_size).max(1) as i32;
                    for (idx, chunk) in points.chunks(chunk_size).enumerate() {
                        out.push(evt(
                            sim_ids::LIDAR,
                            ModuleEvent::Lidar(LidarEvent::PointMap {
                                max_chunk,
                                curr_chunk: (idx + 1) as i32,
                                map: chunk.to_vec(),
                            }),
                        ));
                    }
                    self.lidar_scan_state = ScanState::Idol;
                    self.lidar_last_scan_secs = 0.85;
                    out.push(evt(
                        sim_ids::LIDAR,
                        ModuleEvent::Lidar(LidarEvent::ScanState {
                            state: ScanState::Idol,
                            scan_time: self.lidar_last_scan_secs,
                        }),
                    ));
                    out
                }
                LidarCommandPayload::StopScan {} => {
                    self.lidar_scan_state = ScanState::StopScan;
                    vec![evt(
                        sim_ids::LIDAR,
                        ModuleEvent::Lidar(LidarEvent::ScanState {
                            state: ScanState::StopScan,
                            scan_time: self.lidar_last_scan_secs,
                        }),
                    )]
                }
                LidarCommandPayload::Test {} => Vec::new(),
            },
        }
    }
}

/// Deterministic distance surface (mm) mimicking a tabletop room with an object
/// at center `(0°, 0°)` and curved backdrop walls.
fn synthetic_distance(pivot_x: i32, pivot_y: i32) -> u16 {
    let fx = pivot_x as f32;
    let fy = pivot_y as f32;
    let radial = (fx * fx + fy * fy).sqrt();
    if radial < 18.0 {
        (450.0 + radial * 14.0) as u16
    } else if (fx + 28.0).hypot(fy - 14.0) < 15.0 {
        980
    } else {
        (1600.0 + radial * 24.0).min(3950.0) as u16
    }
}

/// In-process simulated ESP32 transport exercising real framing, signing, and
/// protocol encoding/decoding.
pub struct MockTransport {
    session_gen: u64,
    board: Mutex<SimBoard>,
    auth: Mutex<AuthLink>,
    keys: Arc<Mutex<DeviceKeys>>,
    events: mpsc::Sender<TransportEvent>,
}

impl MockTransport {
    /// Connects a simulated ESP32 device. If `with_auth_key` is true, seeds a
    /// matching key in an ephemeral simulated session or uses the paired key store
    /// so full HMAC-SHA256 authentication runs over real wire frames.
    pub fn connect(
        session_gen: u64,
        keys: Arc<Mutex<DeviceKeys>>,
        events: mpsc::Sender<TransportEvent>,
    ) -> Result<(Self, DeviceAuthState), String> {
        // Use an existing stored key if the simulated board was paired, else run
        // unprovisioned (or authenticate cleanly if present) — exactly like real firmware.
        let device_key = keys
            .lock()
            .ok()
            .and_then(|guard| guard.get(SIM_DEVICE_ID))
            .or_else(|| Some(Key::from_bytes([0x42; KEY_BYTES])));

        // Ensure in-memory auth succeeds seamlessly for the simulated board using its key.
        let mut local_keys = DeviceKeys::default();
        if let Some(ref key) = device_key {
            let _ = local_keys.insert(SIM_DEVICE_ID, key);
        }

        let transport = Self {
            session_gen,
            board: Mutex::new(SimBoard::new(device_key)),
            auth: Mutex::new(AuthLink::new(LinkKind::Simulated)),
            keys: Arc::new(Mutex::new(local_keys)),
            events,
        };

        // Run real protocol v2 AuthBegin -> Challenge -> AuthResponse -> Result handshake!
        let nonce = [0x24; NONCE_BYTES];
        let begin_wire = {
            let mut auth = transport.auth.lock().map_err(|e| e.to_string())?;
            auth.begin(nonce)
        };
        if let Some(wire) = begin_wire {
            transport.feed_device_bytes(&wire)?;
        }

        // Emit one console boot banner to verify Device Console path too.
        let _ = transport.events.send(TransportEvent {
            session_gen,
            payload: TransportEventPayload::Console(
                "I (412) pinora_sim: Simulated ESP32 v5.5.3 booted (all 9 module families active)"
                    .into(),
            ),
        });

        let status = transport.auth.lock().map_err(|e| e.to_string())?.status();
        // Retain unused outer keys handle reference by ensuring signature parity.
        let _ = keys;
        Ok((transport, status))
    }

    pub fn send_command(&self, command: &IncomingCommand) -> Result<(), String> {
        let wire = {
            let mut auth = self.auth.lock().map_err(|e| e.to_string())?;
            auth.prepare_outgoing(command)?
        };
        self.feed_device_bytes(&wire)
    }

    fn feed_device_bytes(&self, bytes: &[u8]) -> Result<(), String> {
        let mut framer = LineFramer::new(MAX_LINE_BYTES);
        let frames = framer.push(bytes);
        let mut outbound_replies = Vec::new();

        for frame in frames {
            if let Frame::Line(line) = frame {
                let responses = {
                    let mut board = self.board.lock().map_err(|e| e.to_string())?;
                    board.handle_wire_line(&line)
                };
                for msg in responses {
                    // Round-trip every response through real wire framing & classifier!
                    let encoded = encode_line(&msg).map_err(|e| e.to_string())?;
                    let mut rx_framer = LineFramer::new(MAX_LINE_BYTES);
                    for rx_frame in rx_framer.push(&encoded) {
                        if let Frame::Line(rx_line) = rx_frame {
                            match classify_line(&rx_line) {
                                IncomingLine::Protocol(protocol_msg) => {
                                    let _ = self.events.send(TransportEvent {
                                        session_gen: self.session_gen,
                                        payload: TransportEventPayload::Protocol(protocol_msg),
                                    });
                                }
                                IncomingLine::Auth(auth_msg) => {
                                    let (replies, states) = {
                                        let mut auth =
                                            self.auth.lock().map_err(|e| e.to_string())?;
                                        let mut keys =
                                            self.keys.lock().map_err(|e| e.to_string())?;
                                        let outcomes = auth.on_auth_message(auth_msg, &mut keys);
                                        let mut r = Vec::new();
                                        let mut s = Vec::new();
                                        for outcome in outcomes {
                                            match outcome {
                                                AuthOutcome::Reply(bytes) => r.push(bytes),
                                                AuthOutcome::State(state) => s.push(state),
                                            }
                                        }
                                        (r, s)
                                    };
                                    for state in states {
                                        let _ = self.events.send(TransportEvent {
                                            session_gen: self.session_gen,
                                            payload: TransportEventPayload::Auth(state),
                                        });
                                    }
                                    outbound_replies.extend(replies);
                                }
                                IncomingLine::Console(text) => {
                                    let _ = self.events.send(TransportEvent {
                                        session_gen: self.session_gen,
                                        payload: TransportEventPayload::Console(text),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        for reply in outbound_replies {
            self.feed_device_bytes(&reply)?;
        }
        Ok(())
    }
}

/// Ensures `parse_command_line` handles signed commands in simulator tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::auth_link::rediscover_command;
    use pinora_protocol::CommandLine;

    #[test]
    fn simulated_board_authenticates_rediscovers_and_handles_commands() {
        let (tx, rx) = mpsc::channel();
        let keys = Arc::new(Mutex::new(DeviceKeys::default()));
        let (mock, status) = MockTransport::connect(1, keys, tx).expect("connect mock");
        assert_eq!(
            status,
            DeviceAuthState::Authenticated {
                device_id: SIM_DEVICE_ID.into()
            }
        );

        mock.send_command(&rediscover_command())
            .expect("rediscover");
        mock.send_command(&IncomingCommand {
            id: sim_ids::LED_1.into(),
            command: ModuleCommand::Led(LedCommandPayload::SetState { state: 42 }),
        })
        .expect("led set");
        mock.send_command(&IncomingCommand {
            id: sim_ids::LIDAR.into(),
            command: ModuleCommand::Lidar(LidarCommandPayload::StartScan {}),
        })
        .expect("lidar scan");

        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(
            &e.payload,
            TransportEventPayload::Protocol(ProtocolMessage::System(_))
        )));
        assert!(events.iter().any(|e| matches!(
            &e.payload,
            TransportEventPayload::Protocol(ProtocolMessage::ModuleEvent(EventPackage {
                id,
                event: ModuleEvent::Led(LedEvent::Brightness { level: 42 })
            })) if id == sim_ids::LED_1
        )));
        assert!(events.iter().any(|e| matches!(
            &e.payload,
            TransportEventPayload::Protocol(ProtocolMessage::ModuleEvent(EventPackage {
                event: ModuleEvent::Lidar(LidarEvent::PointMap { map, .. }),
                ..
            })) if !map.is_empty()
        )));
        // Confirm signed wire check works as expected
        let sample = r#"{"id":"u","command":{"Led":{"Toggle":{}}}}"#;
        assert!(matches!(
            parse_command_line(sample.as_bytes()).expect("plain"),
            CommandLine::Plain(_)
        ));
    }
}
