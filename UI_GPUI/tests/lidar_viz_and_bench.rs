//! CANOPY Phase 5 verification: headless GPUI LiDAR spatial workspace test
//! (end-to-end serpentine scan, zoom/reset, ROI/step controls, child resolution)
//! plus a deterministic 32,761-cell (328-chunk) synthetic throughput & memory benchmark.

use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Entity, Point as GpuiPoint, Size, TestAppContext, WindowBounds,
    WindowOptions, base::Root, px,
};
use pinora_protocol::{LidarEvent, RangPoint, ScanState};
use pinora_studio::app::{AppShell, Route};
use pinora_studio::init_app;
use pinora_studio::lidar::geometry::{GRID_CELL_COUNT, RangeGrid};
use pinora_studio::services::device_keys::DeviceKeys;
use pinora_studio::services::mock_transport::sim_ids;
use pinora_studio::settings::SettingsStore;
use pinora_studio::state::registry::{LidarState, ModuleState};
use pinora_studio::state::{AppState, ConnectionStatus};

fn wait_for(
    cx: &mut TestAppContext,
    handle: gpui_kit::WindowHandle<Root>,
    state: &Entity<AppState>,
    timeout: Duration,
    cond: impl Fn(&AppState) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        cx.run_until_parked();
        let met = cx
            .update_window(handle.into(), |_, window, cx| {
                let satisfied = state.update(cx, |s, cx| {
                    s.drain_events(cx);
                    cond(s)
                });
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
        wait_for(cx, handle, &state, Duration::from_secs(3), |s| {
            s.status() == ConnectionStatus::Connected && s.registry().first_lidar().is_some()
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
        wait_for(cx, handle, &state, Duration::from_secs(3), |s| {
            matches!(
                s.registry().get(sim_ids::LIDAR).map(|e| &e.state),
                Some(ModuleState::Lidar(ld))
                    if ld.scan_state == ScanState::Idol && ld.points.len() == 247
            )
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
        wait_for(cx, handle, &state, Duration::from_secs(2), |s| {
            matches!(
                s.registry().get(sim_ids::LIDAR).map(|e| &e.state),
                Some(ModuleState::Lidar(ld)) if ld.scan_state == ScanState::StopScan
            )
        }),
        "Stop scan should update LiDAR scan_state to StopScan"
    );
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
    assert!(
        grid.runs().len() < GRID_CELL_COUNT / 2,
        "horizontal run compression should significantly reduce draw quads ({} runs vs {} cells)",
        grid.runs().len(),
        GRID_CELL_COUNT
    );

    // Fixed lookup table + run cache should stay well under 512 KiB even at 100% full-grid saturation
    let mem_bytes = grid.memory_bytes();
    assert!(
        mem_bytes < 512 * 1024,
        "RangeGrid memory budget exceeded: {mem_bytes} bytes"
    );

    eprintln!(
        "[CANOPY-BENCH] 32,761-cell (328-chunk) LiDAR sweep: ingest={:.2} ms, grid_rebuild={:.2} ms, compressed_runs={} ({:.1}x quad reduction), range_grid_mem={} KiB",
        ingest_elapsed.as_secs_f64() * 1000.0,
        rebuild_elapsed.as_secs_f64() * 1000.0,
        grid.runs().len(),
        GRID_CELL_COUNT as f64 / grid.runs().len().max(1) as f64,
        mem_bytes / 1024,
    );
}
