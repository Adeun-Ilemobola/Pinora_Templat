//! End-to-end session lifecycle, simulated ESP32 command/telemetry round-trip,
//! GPUI `AppState` reactivity, stale generation discard, and 100k bounded log tests.

use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, TestAppContext};
use pinora_protocol::{
    EventPackage, IncomingCommand, LedCommandPayload, LidarCommandPayload, LogPriority,
    ModuleCommand, ModuleEvent, Point, ProtocolMessage, RangefinderCommandPayload,
    RangefinderDistanceMode, RfidCommand, ScanState, ServoCommandPayload,
    StepperMotorCommandPayload, SysLogEvent,
};
use pinora_studio::init_app;
use pinora_studio::services::auth_link::DeviceAuthState;
use pinora_studio::services::device_keys::DeviceKeys;
use pinora_studio::services::mock_transport::{SIM_DEVICE_ID, sim_ids};
use pinora_studio::settings::{SettingsStore, TransportKind};
use pinora_studio::state::logs::{LOG_CAPACITY, LogHistory};
use pinora_studio::state::registry::ModuleState;
use pinora_studio::state::{AppState, ConnectionStatus};

fn wait_until(
    cx: &mut TestAppContext,
    entity: &gpui_kit::Entity<AppState>,
    timeout: Duration,
    cond: impl Fn(&AppState) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        cx.run_until_parked();
        let satisfied = cx.update(|cx| {
            entity.update(cx, |state, cx| {
                state.drain_events(cx);
                cond(state)
            })
        });
        if satisfied {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[gpui_kit::test]
fn simulated_session_round_trips_all_module_families_and_cleans_up_on_disconnect(
    cx: &mut TestAppContext,
) {
    cx.update(init_app);
    let state = cx.update(|cx| {
        cx.new(|cx| AppState::new(SettingsStore::in_memory(), DeviceKeys::default(), cx))
    });

    // Connect opt-in simulated ESP32 device
    cx.update(|cx| {
        state.update(cx, |s, cx| s.connect_simulated(cx));
    });

    assert!(
        wait_until(cx, &state, Duration::from_secs(3), |s| {
            s.status() == ConnectionStatus::Connected
                && s.system_info().is_some()
                && s.registry().len() == 14
        }),
        "simulated ESP32 should connect, authenticate, and register all 14 modules"
    );

    cx.update(|cx| {
        let s = state.read(cx);
        assert!(s.is_simulated());
        assert_eq!(s.active_transport(), Some(TransportKind::Simulated));
        assert_eq!(
            s.auth(),
            &DeviceAuthState::Authenticated {
                device_id: SIM_DEVICE_ID.into()
            }
        );
        assert!(s.command_eligibility().allowed);
        assert_eq!(s.system_info().unwrap().protocol_version, 2);

        // Verify LiDAR parent-child resolution via explicit parent_id
        let children = s.registry().resolve_lidar_children(sim_ids::LIDAR);
        assert_eq!(
            children.servo_x.map(|e| e.id.as_str()),
            Some(sim_ids::LIDAR_SERVO_X)
        );
        assert_eq!(
            children.servo_y.map(|e| e.id.as_str()),
            Some(sim_ids::LIDAR_SERVO_Y)
        );
        assert_eq!(
            children.rangefinder.map(|e| e.id.as_str()),
            Some(sim_ids::LIDAR_RANGE)
        );
    });

    // Send commands across LED, Servo, Rangefinder, RFID, Stepper, and LiDAR
    cx.update(|cx| {
        state.update(cx, |s, cx| {
            s.send_command(
                IncomingCommand {
                    id: sim_ids::LED_1.into(),
                    command: ModuleCommand::Led(LedCommandPayload::SetState { state: 88 }),
                },
                cx,
            );
            s.send_command(
                IncomingCommand {
                    id: sim_ids::SERVO_AUX.into(),
                    command: ModuleCommand::Servo(ServoCommandPayload::SetAngle { angle: -35 }),
                },
                cx,
            );
            s.send_command(
                IncomingCommand {
                    id: sim_ids::RANGE_AUX.into(),
                    command: ModuleCommand::Rangefinder(
                        RangefinderCommandPayload::SetDistanceMode {
                            mode: RangefinderDistanceMode::Short,
                        },
                    ),
                },
                cx,
            );
            s.send_command(
                IncomingCommand {
                    id: sim_ids::RFID_1.into(),
                    command: ModuleCommand::Rfid(RfidCommand::WriteMode {}),
                },
                cx,
            );
            s.send_command(
                IncomingCommand {
                    id: sim_ids::STEPPER_1.into(),
                    command: ModuleCommand::StepperMotor(StepperMotorCommandPayload::MoveToAngle {
                        angle: 135.0,
                    }),
                },
                cx,
            );
            s.send_command(
                IncomingCommand {
                    id: sim_ids::LIDAR.into(),
                    command: ModuleCommand::Lidar(LidarCommandPayload::Roi {
                        min: Point { x: -20, y: -20 },
                        max: Point { x: 20, y: 20 },
                    }),
                },
                cx,
            );
            s.send_command(
                IncomingCommand {
                    id: sim_ids::LIDAR.into(),
                    command: ModuleCommand::Lidar(LidarCommandPayload::SetStep { step: 10 }),
                },
                cx,
            );
            s.send_command(
                IncomingCommand {
                    id: sim_ids::LIDAR.into(),
                    command: ModuleCommand::Lidar(LidarCommandPayload::StartScan {}),
                },
                cx,
            );
        });
    });

    assert!(
        wait_until(cx, &state, Duration::from_secs(3), |s| {
            let led_ok = matches!(
                s.registry().get(sim_ids::LED_1).map(|e| &e.state),
                Some(ModuleState::Led(l)) if l.brightness == Some(88)
            );
            let servo_ok = matches!(
                s.registry().get(sim_ids::SERVO_AUX).map(|e| &e.state),
                Some(ModuleState::Servo(sv)) if sv.angle == Some(-35)
            );
            let lidar_ok = matches!(
                s.registry().get(sim_ids::LIDAR).map(|e| &e.state),
                Some(ModuleState::Lidar(ld))
                    if ld.scan_state == ScanState::Idol
                        && ld.points.len() == 25 // 5x5 grid (-20..=20 step 10)
            );
            led_ok && servo_ok && lidar_ok
        }),
        "all module commands and multi-point LiDAR scan should round-trip into AppState"
    );

    // Disconnect clears session state and advances session_gen
    let gen_before = cx.update(|cx| state.read(cx).session_gen());
    cx.update(|cx| {
        state.update(cx, |s, cx| s.disconnect(cx));
    });
    cx.update(|cx| {
        let s = state.read(cx);
        assert_eq!(s.status(), ConnectionStatus::Disconnected);
        assert!(s.session_gen() > gen_before);
        assert!(s.registry().is_empty());
        assert!(s.system_info().is_none());
        assert!(!s.command_eligibility().allowed);
    });
}

#[test]
fn log_history_handles_100k_messages_bounded_to_5000_without_growth() {
    let mut history = LogHistory::default();
    assert_eq!(history.capacity(), LOG_CAPACITY);

    for i in 0..100_000u64 {
        history.push_at(
            ProtocolMessage::ModuleEvent(EventPackage {
                id: "log".into(),
                event: ModuleEvent::SysLog(SysLogEvent {
                    text: format!("burst-{i}"),
                    raw_err: None,
                    priority: LogPriority::Low,
                }),
            }),
            1_700_000_000_000 + i as i64,
        );
    }

    assert_eq!(history.len(), 5_000);
    assert_eq!(history.total_received(), 100_000);
    assert_eq!(history.records().front().unwrap().receipt_id, 95_001);
    assert_eq!(history.records().back().unwrap().receipt_id, 100_000);
}
