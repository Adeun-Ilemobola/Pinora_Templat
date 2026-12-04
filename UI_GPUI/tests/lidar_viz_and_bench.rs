//! CANOPY Phase 5 verification: headless GPUI LiDAR spatial workspace test
//! (end-to-end serpentine scan, zoom/reset, ROI/step controls, child resolution)
//! plus a deterministic 32,761-cell (328-chunk) synthetic throughput & memory benchmark.

use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Entity, Point as GpuiPoint, Size, TestAppContext, WindowBounds,
    WindowOptions, base::Root, px,
};
use pinora_protocol::{
    EventPackage, IncomingCommand, LidarCommandPayload, LidarEvent, ModuleCommand, ModuleEvent,
    Point, ProtocolMessage, RangPoint, ScanState,
};
use pinora_studio::app::{AppShell, Route};
use pinora_studio::init_app;
use pinora_studio::lidar::LidarVisualizationMode;
use pinora_studio::lidar::geometry::{GRID_CELL_COUNT, RangeGrid, Roi};
use pinora_studio::lidar::point_cloud::{
    OrbitCamera, PointCloud, PointSizePreset, ProjectionScratch,
};
use pinora_studio::modules::lidar::{LidarModule, LidarState};
use pinora_studio::modules::servo::ServoModule;
use pinora_studio::services::device_keys::DeviceKeys;
use pinora_studio::services::mock_transport::sim_ids;
use pinora_studio::settings::SettingsStore;
use pinora_studio::state::{AppState, ConnectionStatus};

fn wait_for(
    cx: &mut TestAppContext,
    handle: gpui_kit::WindowHandle<Root>,
    state: &Entity<AppState>,
    timeout: Duration,
    cond: impl Fn(&AppState, &gpui_kit::App) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        cx.run_until_parked();
        let met = cx
            .update_window(handle.into(), |_, window, cx| {
                state.update(cx, |s, cx| {
                    s.drain_events(cx);
                });
                let satisfied = cond(state.read(cx), cx);
                window.render_frame(cx);
                satisfied
            })
            .expect("window update");
        if met {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[gpui_kit::test]
fn lidar_workspace_executes_scan_zoom_and_roi_controls_end_to_end(cx: &mut TestAppContext) {
    cx.update(init_app);

    let (handle, shell, state) = cx.update(|cx| {
        let mut settings = SettingsStore::in_memory();
        let _ = settings.update(|s| s.enable_simulation_mode = true);
        let state = cx.new(|cx| AppState::new(settings, DeviceKeys::default(), cx));
        let bounds = Bounds {
            origin: GpuiPoint::default(),
            size: Size {
                width: px(1440.0),
                height: px(1100.0),
            },
        };
        let state_clone = state.clone();
        let (window, shell) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| AppShell::with_state(state_clone, window, cx)),
        )
        .expect("open headless window");
        (window.downcast::<Root>().expect("Root"), shell, state)
    });

    // Connect Simulated ESP32 and wait for LiDAR + all 3 child modules
    cx.update(|cx| {
        state.update(cx, |s, cx| s.connect_simulated(cx));
    });
    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(3), |s, cx| {
            s.status() == ConnectionStatus::Connected
                && s.modules().read(cx).first_lidar().is_some()
        }),
        "Simulated ESP32 should register LiDAR and child servos/rangefinder"
    );

    // Navigate to LiDAR workspace
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("0-0-2", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Lidar);
        window.render_frame(cx);

        // Exercise zoom in/out/reset controls and start a real serpentine scan
        window.click("lidar-zoom-in", cx);
        window.click("lidar-zoom-in", cx);
        window.click("lidar-zoom-out", cx);
        window.click("lidar-zoom-reset", cx);
        window.click("lidar-use-reported-roi", cx);
        window.click("lidar-start-scan", cx);
    })
    .expect("drive LiDAR controls");

    // Default simulated ROI is (-45,-30)..(45,30) with step 5 -> 19 * 13 = 247 points across 3 chunks!
    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(3), |s, cx| {
            s.modules()
                .read(cx)
                .get_typed::<LidarModule>(sim_ids::LIDAR)
                .is_some_and(|ld| {
                    ld.state().scan_state == ScanState::Idol && ld.state().points.len() == 247
                })
        }),
        "LiDAR Start Scan should send Roi -> SetStep -> StartScan and ingest all 247 serpentine samples"
    );

    // Stop scan button dispatches StopScan cleanly
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("lidar-stop-scan", cx);
    })
    .expect("click stop scan");

    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(2), |s, cx| {
            s.modules()
                .read(cx)
                .get_typed::<LidarModule>(sim_ids::LIDAR)
                .is_some_and(|ld| ld.state().scan_state == ScanState::StopScan)
        }),
        "Stop scan should update LiDAR scan_state to StopScan"
    );

    // Move motors off-center, then click the Home sensors (0°, 0°) button and verify both servos return to 0°
    cx.update(|cx| {
        state.update(cx, |s, cx| {
            s.send_command(
                IncomingCommand {
                    id: sim_ids::LIDAR.into(),
                    command: ModuleCommand::Lidar(LidarCommandPayload::MovePos {
                        p: Point { x: 35, y: -25 },
                    }),
                },
                cx,
            );
        });
    });
    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(2), |s, cx| {
            let m = s.modules().read(cx);
            m.get_typed::<ServoModule>(sim_ids::LIDAR_SERVO_X)
                .is_some_and(|sv| sv.state().angle == Some(35))
                && m.get_typed::<ServoModule>(sim_ids::LIDAR_SERVO_Y)
                    .is_some_and(|sv| sv.state().angle == Some(-25))
        }),
        "LiDAR servos should move to off-center test position before homing"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("lidar-home-sensors", cx);
    })
    .expect("click home sensors");

    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(2), |s, cx| {
            let m = s.modules().read(cx);
            m.get_typed::<ServoModule>(sim_ids::LIDAR_SERVO_X)
                .is_some_and(|sv| sv.state().angle == Some(0))
                && m.get_typed::<ServoModule>(sim_ids::LIDAR_SERVO_Y)
                    .is_some_and(|sv| sv.state().angle == Some(0))
                && m.get_typed::<LidarModule>(sim_ids::LIDAR)
                    .is_some_and(|ld| {
                        ld.state().target_reported && ld.state().target == Point { x: 0, y: 0 }
                    })
        }),
        "Home sensors button should return both X and Y LiDAR servos and target to (0, 0)"
    );
}

#[gpui_kit::test]
fn lidar_3d_point_map_mode_switching_roi_handoff_and_clear_scan_end_to_end(
    cx: &mut TestAppContext,
) {
    cx.update(init_app);

    let (handle, shell, state) = cx.update(|cx| {
        let mut settings = SettingsStore::in_memory();
        let _ = settings.update(|s| s.enable_simulation_mode = true);
        let state = cx.new(|cx| AppState::new(settings, DeviceKeys::default(), cx));
        let bounds = Bounds {
            origin: GpuiPoint::default(),
            size: Size {
                width: px(1440.0),
                height: px(1100.0),
            },
        };
        let state_clone = state.clone();
        let (window, shell) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| AppShell::with_state(state_clone, window, cx)),
        )
        .expect("open headless window");
        (window.downcast::<Root>().expect("Root"), shell, state)
    });

    cx.update(|cx| {
        state.update(cx, |s, cx| s.connect_simulated(cx));
    });
    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(3), |s, cx| {
            s.status() == ConnectionStatus::Connected
                && s.modules().read(cx).first_lidar().is_some()
        }),
        "Simulated ESP32 should register LiDAR"
    );

    // Navigate to LiDAR workspace and trigger a complete 247-point serpentine scan
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("0-0-2", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Lidar);
        window.render_frame(cx);
        window.click("lidar-start-scan", cx);
    })
    .expect("start LiDAR scan");

    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(3), |s, cx| {
            s.modules()
                .read(cx)
                .get_typed::<LidarModule>(sim_ids::LIDAR)
                .is_some_and(|ld| {
                    ld.state().scan_state == ScanState::Idol && ld.state().points.len() == 247
                })
        }),
        "Simulated scan should complete with 247 samples"
    );

    // 1. Both Heatmap & 3D Point Map synchronize from the exact same shared RangeGrid
    let camera_after_fit = cx
        .update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            let lidar_page = shell.read(cx).lidar_page().clone();
            assert_eq!(
                lidar_page.read(cx).viz_mode(),
                LidarVisualizationMode::Heatmap
            );
            assert_eq!(
                lidar_page.read(cx).viewport().read(cx).populated_count(),
                247
            );
            assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 247);

            // Switch to 3D Point Map mode
            window.click("lidar-mode-point-map", cx);
            window.render_frame(cx);
            assert_eq!(
                lidar_page.read(cx).viz_mode(),
                LidarVisualizationMode::PointMap
            );
            assert!(window.try_find("lidar-point-map-canvas").is_some());
            assert!(window.try_find("lidar-point-map-empty").is_none());
            assert_eq!(state.read(cx).status(), ConnectionStatus::Connected);

            // Exercise 3D camera, point size, ROI toggle, zoom, Fit, and Reset Camera
            window.click("lidar-3d-size-l", cx);
            assert_eq!(
                lidar_page.read(cx).point_map().read(cx).point_size(),
                PointSizePreset::Large
            );
            window.click("lidar-3d-size-s", cx);
            assert_eq!(
                lidar_page.read(cx).point_map().read(cx).point_size(),
                PointSizePreset::Small
            );
            window.click("lidar-3d-size-m", cx);
            assert_eq!(
                lidar_page.read(cx).point_map().read(cx).point_size(),
                PointSizePreset::Medium
            );

            assert!(lidar_page.read(cx).point_map().read(cx).show_roi());
            window.click("lidar-3d-toggle-roi", cx);
            assert!(!lidar_page.read(cx).point_map().read(cx).show_roi());
            window.click("lidar-3d-toggle-roi", cx);
            assert!(lidar_page.read(cx).point_map().read(cx).show_roi());

            window.click("lidar-3d-zoom-in", cx);
            window.click("lidar-3d-zoom-out", cx);

            // Exercise keyboard orbit, zoom, and Fit directly on the focused 3D canvas
            let before_kb = lidar_page.read(cx).point_map().read(cx).camera();
            let pm_focus = {
                use gpui_kit::Focusable as _;
                lidar_page.read(cx).point_map().read(cx).focus_handle(cx)
            };
            window.focus(&pm_focus, cx);
            window.press("left", cx);
            window.press("up", cx);
            let after_kb = lidar_page.read(cx).point_map().read(cx).camera();
            assert_ne!(after_kb.yaw_rad, before_kb.yaw_rad);
            assert_ne!(after_kb.pitch_rad, before_kb.pitch_rad);

            window.click("lidar-3d-fit", cx);
            window.render_frame(cx);
            let fitted = lidar_page.read(cx).point_map().read(cx).camera();
            assert_ne!(fitted, OrbitCamera::default());

            // 2. Activating ROI from 3D Point Map automatically switches to Heatmap with ROI mode active
            window.click("lidar-toolbar-roi", cx);
            window.render_frame(cx);
            assert_eq!(
                lidar_page.read(cx).viz_mode(),
                LidarVisualizationMode::Heatmap
            );
            assert!(lidar_page.read(cx).roi_mode());
            assert_eq!(
                lidar_page.read(cx).viewport().read(cx).populated_count(),
                247
            );

            // Returning to 3D Point Map exits ROI editing without losing scan data, ROI, or camera framing
            window.click("lidar-mode-point-map", cx);
            window.render_frame(cx);
            assert_eq!(
                lidar_page.read(cx).viz_mode(),
                LidarVisualizationMode::PointMap
            );
            assert!(!lidar_page.read(cx).roi_mode());
            assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 247);
            assert_eq!(lidar_page.read(cx).point_map().read(cx).camera(), fitted);

            // Toggling the Scan Controls ROI switch from 3D Point Map also auto-switches to Heatmap
            window.click("lidar-roi-mode-switch", cx);
            window.render_frame(cx);
            assert_eq!(
                lidar_page.read(cx).viz_mode(),
                LidarVisualizationMode::Heatmap
            );
            assert!(lidar_page.read(cx).roi_mode());

            window.click("lidar-mode-point-map", cx);
            window.render_frame(cx);
            assert_eq!(
                lidar_page.read(cx).viz_mode(),
                LidarVisualizationMode::PointMap
            );
            assert!(!lidar_page.read(cx).roi_mode());

            fitted
        })
        .expect("exercise 3D Point Map controls and ROI handoff");

    // 3. Clear Scan is disabled while ScanState::Scanning is active
    cx.update_window(handle.into(), |_, window, cx| {
        state.update(cx, |s, cx| {
            s.ingest_protocol_message(
                ProtocolMessage::ModuleEvent(EventPackage {
                    id: sim_ids::LIDAR.into(),
                    event: ModuleEvent::Lidar(LidarEvent::ScanState {
                        state: ScanState::Scanning,
                        scan_time: 0.2,
                    }),
                }),
                cx,
            );
        });
        window.render_frame(cx);
        assert_eq!(
            window.find("lidar-clear-scan").disabled(),
            Some(true),
            "Clear Scan must be disabled during active ScanState::Scanning"
        );

        // Re-populate and return to Idle so we verify Clear Scan on full data
        state.update(cx, |s, cx| {
            s.ingest_protocol_message(
                ProtocolMessage::ModuleEvent(EventPackage {
                    id: sim_ids::LIDAR.into(),
                    event: ModuleEvent::Lidar(LidarEvent::PointMap {
                        max_chunk: 1,
                        curr_chunk: 1,
                        map: vec![
                            RangPoint {
                                x: 0,
                                y: 0,
                                distant: 1200,
                            },
                            RangPoint {
                                x: -20,
                                y: 15,
                                distant: 2400,
                            },
                        ],
                    }),
                }),
                cx,
            );
            s.ingest_protocol_message(
                ProtocolMessage::ModuleEvent(EventPackage {
                    id: sim_ids::LIDAR.into(),
                    event: ModuleEvent::Lidar(LidarEvent::ScanState {
                        state: ScanState::Idol,
                        scan_time: 0.5,
                    }),
                }),
                cx,
            );
        });
        window.render_frame(cx);

        let lidar_page = shell.read(cx).lidar_page().clone();
        assert_eq!(lidar_page.read(cx).viewport().read(cx).populated_count(), 2);
        assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 2);

        // 4. Clear Scan from 3D Point Map clears BOTH visualizations, resets stats, and preserves mode/camera/ROI/connection
        let log_count_before = state.read(cx).logs().total_received();
        let roi_before = {
            let m = state.read(cx).modules().read(cx);
            let ld = m.get_typed::<LidarModule>(sim_ids::LIDAR).expect("lidar");
            (ld.state().roi_min.clone(), ld.state().roi_max.clone())
        };

        window.click("lidar-clear-scan", cx);
        window.render_frame(cx);

        assert_eq!(lidar_page.read(cx).viewport().read(cx).populated_count(), 0);
        assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 0);
        assert!(window.try_find("lidar-point-map-empty").is_some());
        assert_eq!(
            lidar_page.read(cx).viz_mode(),
            LidarVisualizationMode::PointMap
        );
        assert_eq!(
            lidar_page.read(cx).point_map().read(cx).camera(),
            camera_after_fit
        );
        assert_eq!(state.read(cx).status(), ConnectionStatus::Connected);
        assert_eq!(
            state.read(cx).logs().total_received(),
            log_count_before,
            "Clear Scan must not send hardware reset commands"
        );
        {
            let m = state.read(cx).modules().read(cx);
            let ld = m.get_typed::<LidarModule>(sim_ids::LIDAR).expect("lidar");
            assert!(ld.state().points.is_empty());
            assert_eq!(ld.state().scan_time, 0.0);
            assert_eq!(ld.state().roi_min, roi_before.0);
            assert_eq!(ld.state().roi_max, roi_before.1);
        }

        // Repeated Clear Scan on empty dataset is safe and never errors
        window.click("lidar-clear-scan", cx);
        window.render_frame(cx);
        assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 0);

        // Switching modes after Clear Scan must never resurrect old points
        window.click("lidar-mode-heatmap", cx);
        window.render_frame(cx);
        assert_eq!(lidar_page.read(cx).viewport().read(cx).populated_count(), 0);
        window.click("lidar-mode-point-map", cx);
        window.render_frame(cx);
        assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 0);

        // Reset camera button returns camera cleanly to default framing
        window.click("lidar-3d-reset-camera", cx);
        window.render_frame(cx);
        assert_eq!(
            lidar_page.read(cx).point_map().read(cx).camera(),
            OrbitCamera::default()
        );

        // 5. Starting a fresh scan after Clear Scan repopulates both visualizations cleanly
        window.click("lidar-start-scan", cx);
    })
    .expect("verify Clear Scan behavior from Point Map");

    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(3), |s, cx| {
            s.modules()
                .read(cx)
                .get_typed::<LidarModule>(sim_ids::LIDAR)
                .is_some_and(|ld| {
                    ld.state().scan_state == ScanState::Idol && ld.state().points.len() == 247
                })
        }),
        "Fresh scan after Clear Scan should ingest all 247 samples"
    );

    // 6. Clear Scan from Heatmap also immediately clears 3D Point Map
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let lidar_page = shell.read(cx).lidar_page().clone();
        assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 247);
        assert_eq!(
            lidar_page.read(cx).viewport().read(cx).populated_count(),
            247
        );

        window.click("lidar-mode-heatmap", cx);
        window.render_frame(cx);
        window.click("lidar-clear-scan", cx);
        window.render_frame(cx);

        assert_eq!(lidar_page.read(cx).viewport().read(cx).populated_count(), 0);
        assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 0);

        window.click("lidar-mode-point-map", cx);
        window.render_frame(cx);
        assert_eq!(lidar_page.read(cx).point_map().read(cx).point_count(), 0);
        assert!(window.try_find("lidar-point-map-empty").is_some());
    })
    .expect("verify Clear Scan from Heatmap clears 3D Point Map immediately");
}

#[test]
fn full_181x181_synthetic_sweep_benchmark_and_memory_budget() {
    // Build a dense 181x181 serpentine sweep = 32,761 points split into 328 100-point chunks
    let mut all_points = Vec::with_capacity(GRID_CELL_COUNT);
    for y in (-90..=90).rev() {
        let forward = (90 - y) % 2 == 0;
        if forward {
            for x in -90..=90 {
                let d = (((x * x + y * y) as f32).sqrt() * 28.0).min(4000.0) as u16;
                all_points.push(RangPoint { x, y, distant: d });
            }
        } else {
            for x in (-90..=90).rev() {
                let d = (((x * x + y * y) as f32).sqrt() * 28.0).min(4000.0) as u16;
                all_points.push(RangPoint { x, y, distant: d });
            }
        }
    }
    assert_eq!(all_points.len(), GRID_CELL_COUNT);

    let chunk_size = 100usize;
    let max_chunk = all_points.len().div_ceil(chunk_size) as i32;
    assert_eq!(max_chunk, 328);

    // Measure full 328-chunk ingestion through LidarState::apply + RangeGrid::rebuild
    let mut lidar = LidarState::default();
    let mut grid = RangeGrid::default();

    let ingest_start = Instant::now();
    lidar.apply(&LidarEvent::ScanState {
        state: ScanState::Scanning,
        scan_time: 0.0,
    });
    for (idx, chunk) in all_points.chunks(chunk_size).enumerate() {
        lidar.apply(&LidarEvent::PointMap {
            max_chunk,
            curr_chunk: (idx + 1) as i32,
            map: chunk.to_vec(),
        });
    }
    let ingest_elapsed = ingest_start.elapsed();

    let rebuild_start = Instant::now();
    grid.rebuild(&lidar.points, lidar.points_revision);
    let rebuild_elapsed = rebuild_start.elapsed();

    assert_eq!(lidar.points.len(), GRID_CELL_COUNT);
    assert_eq!(grid.populated_count(), GRID_CELL_COUNT);
    let compressed_runs = grid.runs().len();
    assert!(
        compressed_runs < GRID_CELL_COUNT / 2,
        "horizontal run compression should significantly reduce draw quads ({compressed_runs} runs vs {} cells)",
        GRID_CELL_COUNT
    );

    // Fixed lookup table + run cache should stay well under 512 KiB even at 100% full-grid saturation
    let mem_bytes = grid.memory_bytes();
    assert!(
        mem_bytes < 512 * 1024,
        "RangeGrid memory budget exceeded: {mem_bytes} bytes"
    );

    // Measure 3D PointCloud reconstruction & O(N) depth-bucketed projection at 32,761 points
    let mut cloud = PointCloud::default();
    let cloud_start = Instant::now();
    cloud.rebuild_from_grid(&grid);
    let cloud_elapsed = cloud_start.elapsed();
    assert_eq!(cloud.len(), GRID_CELL_COUNT);

    let cloud_mem_bytes = cloud.memory_bytes();
    assert!(
        cloud_mem_bytes < 1024 * 1024,
        "PointCloud memory budget exceeded: {cloud_mem_bytes} bytes"
    );

    let camera = OrbitCamera::default();
    let basis = camera.basis(800.0, 800.0);
    let roi = Roi {
        min: Point { x: -45, y: -30 },
        max: Point { x: 45, y: 30 },
    };
    let mut scratch = ProjectionScratch::default();
    // Warm up projection scratch buffers once, then measure 10 steady-state frames
    scratch.project_cloud(&cloud, Some(&roi), &basis, 800.0, 800.0);
    let visible_pts = scratch.ordered().len();
    assert!(visible_pts > 0);

    let proj_frames = 10usize;
    let proj_start = Instant::now();
    for _ in 0..proj_frames {
        scratch.project_cloud(&cloud, Some(&roi), &basis, 800.0, 800.0);
    }
    let proj_avg_ms = proj_start.elapsed().as_secs_f64() * 1000.0 / proj_frames as f64;

    // Verify Clear Scan resets both RangeGrid and PointCloud cleanly in sub-millisecond time
    let clear_start = Instant::now();
    lidar.clear_scan();
    grid.rebuild(&lidar.points, lidar.points_revision);
    cloud.rebuild_from_grid(&grid);
    let clear_elapsed = clear_start.elapsed();
    assert_eq!(grid.populated_count(), 0);
    assert_eq!(cloud.len(), 0);

    eprintln!(
        "[POLISH-3D-BENCH] 32,761-cell (328-chunk) LiDAR sweep: ingest={:.2} ms, grid_rebuild={:.2} ms, cloud_rebuild={:.2} ms, project_3d_avg={:.2} ms/frame ({visible_pts} visible pts), clear_both={:.2} ms, compressed_runs={compressed_runs} ({:.1}x quad reduction), range_grid_mem={} KiB, point_cloud_mem={} KiB",
        ingest_elapsed.as_secs_f64() * 1000.0,
        rebuild_elapsed.as_secs_f64() * 1000.0,
        cloud_elapsed.as_secs_f64() * 1000.0,
        proj_avg_ms,
        clear_elapsed.as_secs_f64() * 1000.0,
        GRID_CELL_COUNT as f64 / compressed_runs.max(1) as f64,
        mem_bytes / 1024,
        cloud_mem_bytes / 1024,
    );
}
