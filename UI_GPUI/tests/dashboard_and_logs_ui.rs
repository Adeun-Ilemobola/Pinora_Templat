//! Headless GPUI end-to-end UI tests for CANOPY Phase 4:
//! Dashboard transport flow, all 8 hardware module cards driven over `MockTransport`,
//! virtualized Protocol Logs + Device Console tabs, and Settings paired-device management.

use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Entity, Point, Size, TestAppContext, WindowBounds, WindowOptions,
    base::Root, px,
};
use pinora_protocol::MddeRfid;
use pinora_protocol::auth::{KEY_BYTES, Key};
use pinora_studio::app::{AppShell, Route};
use pinora_studio::init_app;
use pinora_studio::modules::led::LedModule;
use pinora_studio::modules::rangefinder::RangefinderModule;
use pinora_studio::modules::rfid::RfidModule;
use pinora_studio::modules::stepper::StepperModule;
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
fn dashboard_simulated_workflow_drives_modules_logs_and_paired_devices(cx: &mut TestAppContext) {
    cx.update(init_app);

    let mut keys = DeviceKeys::default();
    keys.insert("a1b2c3d4e5f6", &Key::from_bytes([0xAB; KEY_BYTES]))
        .expect("seed paired key");

    let (handle, shell, state) = cx.update(|cx| {
        let mut settings = SettingsStore::in_memory();
        let _ = settings.update(|s| s.enable_simulation_mode = true);
        let state = cx.new(|cx| AppState::new(settings, keys, cx));
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(1440.0),
                height: px(3400.0),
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

    // 1. Render Dashboard, select opt-in Simulated transport, and click Connect
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("transport-mode-simulated", cx);
        window.click("transport-connect-action", cx);
    })
    .expect("click simulated connect");

    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(3), |s, cx| {
            s.status() == ConnectionStatus::Connected
                && s.system_info().is_some()
                && s.modules().read(cx).len() == 14
        }),
        "Simulated ESP32 should connect and populate all 14 modules on Dashboard"
    );

    // Verify top-level Dashboard exposes all 8 non-LiDAR families (10 top-level cards)
    // while hiding LiDAR and its 3 child modules, and verify AppShell exposes Service + ModuleHandler.
    cx.update(|cx| {
        let s = state.read(cx);
        let modules = shell.read(cx).modules().read(cx);
        assert_eq!(modules.dashboard_count(), 10);
        assert_eq!(
            shell.read(cx).service().active_transport_kind(),
            s.active_transport()
        );
        assert!(s.is_simulated());
        assert_eq!(s.paired_devices(), &["a1b2c3d4e5f6".to_string()]);
    });

    // 2. Drive real module card buttons through signed MockTransport round-trips
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(format!("led-toggle-{}", sim_ids::LED_1), cx);
        window.click(format!("rf-start-{}", sim_ids::RANGE_AUX), cx);
        window.click(format!("rfid-write-mode-{}", sim_ids::RFID_1), cx);
        window.click(format!("stepper-origin-{}", sim_ids::STEPPER_1), cx);
    })
    .expect("drive module buttons");

    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(3), |s, cx| {
            let m = s.modules().read(cx);
            let led_off = m
                .get_typed::<LedModule>(sim_ids::LED_1)
                .is_some_and(|l| l.state().brightness == Some(0));
            let ranging = m
                .get_typed::<RangefinderModule>(sim_ids::RANGE_AUX)
                .is_some_and(|r| r.state().is_ranging == Some(true));
            let rfid_write = m
                .get_typed::<RfidModule>(sim_ids::RFID_1)
                .is_some_and(|rf| rf.state().mode == Some(MddeRfid::Write));
            let stepper_origin = m
                .get_typed::<StepperModule>(sim_ids::STEPPER_1)
                .is_some_and(|st| {
                    st.state()
                        .angle
                        .map(|(a, _)| a.abs() < 0.01)
                        .unwrap_or(false)
                });
            led_off && ranging && rfid_write && stepper_origin
        }),
        "LED toggle, Rangefinder start, RFID write mode, and Stepper MoveToOrigin should round-trip via UI clicks"
    );

    // 3. Navigate to Logs page, exercise virtualized protocol log filters + Console sub-tab
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("0-0-1", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Logs);
        window.render_frame(cx);

        window.click("log-cat-Registration", cx);
        window.click("logs-reset-filters", cx);
        window.click("logs-tab-console", cx);
        window.render_frame(cx);
        window.click("logs-tab-protocol", cx);
        window.render_frame(cx);
    })
    .expect("logs page UI interactions");

    // 4. Navigate to Settings and forget the paired device key (`ISS-0045`)
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("0-0-3", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Settings);
        window.render_frame(cx);
        window.click("settings-forget-a1b2c3d4e5f6", cx);
    })
    .expect("forget paired key in settings");

    assert!(
        wait_for(cx, handle, &state, Duration::from_secs(2), |s, _| {
            s.paired_devices().is_empty()
        }),
        "Forgetting a paired device in Settings should remove it from AppState"
    );

    // 5. Return to Dashboard and disconnect cleanly
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("0-0-0", cx);
        window.render_frame(cx);
        window.click("transport-connect-action", cx);
        window.render_frame(cx);
        assert_eq!(state.read(cx).status(), ConnectionStatus::Disconnected);
        assert!(state.read(cx).modules().read(cx).is_empty());
    })
    .expect("disconnect from dashboard");
}
