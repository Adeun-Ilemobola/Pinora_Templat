//! CANOPY Phase 6 cross-feature integration & regression hardening tests:
//! - Disconnect mid-scan recovery & clean reconnect
//! - Partial LiDAR registration notice rendering (`PartialLidarNotice`)
//! - Global keyboard shortcuts (`Ctrl+1..4`, `Ctrl+B`, `Ctrl+Shift+T`)
//! - Responsive window rendering across `800×600`, `1280×800`, and `1440×900`
//!   across all 4 routes and both Light & Dark theme modes.

use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Entity, Focusable as _, Point, Size, TestAppContext, WindowBounds,
    WindowOptions, base::Root, px,
};
use pinora_protocol::{ModuleType, ProtocolMessage, Registration, ScanState};
use pinora_studio::app::{AppShell, Route};
use pinora_studio::init_app;
use pinora_studio::modules::lidar::LidarModule;
use pinora_studio::services::device_keys::DeviceKeys;
use pinora_studio::services::mock_transport::sim_ids;
use pinora_studio::settings::SettingsStore;
use pinora_studio::state::{AppState, ConnectionStatus};
use pinora_studio::theme::{AppearanceMode, ColorPalette, PinoraThemeState};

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
fn disconnect_mid_scan_recovers_cleanly_and_partial_lidar_shows_notice(cx: &mut TestAppContext) {
    cx.update(init_app);

    let (handle, shell, state) = cx.update(|cx| {
        let mut settings = SettingsStore::in_memory();
        let _ = settings.update(|s| s.enable_simulation_mode = true);
        let state = cx.new(|cx| AppState::new(settings, DeviceKeys::default(), cx));
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(1280.0),
                height: px(900.0),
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
        .expect("open window");
        (window.downcast::<Root>().expect("Root"), shell, state)
    });

    // 1. Connect simulated board, open LiDAR, trigger scan, disconnect immediately
    cx.update(|cx| state.update(cx, |s, cx| s.connect_simulated(cx)));
    assert!(wait_for(
        cx,
        handle,
        &state,
        Duration::from_secs(3),
        |s, cx| {
            s.status() == ConnectionStatus::Connected
                && s.modules().read(cx).first_lidar().is_some()
        }
    ));

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("0-0-2", cx);
        window.render_frame(cx);
        window.click("lidar-start-scan", cx);
        // Disconnect immediately during/after scan dispatch
        state.update(cx, |s, cx| s.disconnect(cx));
        window.render_frame(cx);
        assert_eq!(state.read(cx).status(), ConnectionStatus::Disconnected);
        assert!(state.read(cx).modules().read(cx).is_empty());
    })
    .expect("disconnect mid-scan");

    // 2. Inject partial LiDAR registration (parent only, missing child servos & rangefinder)
    // and verify LidarPage displays PartialLidarNotice cleanly without panicking.
    cx.update_window(handle.into(), |_, window, cx| {
        state.update(cx, |s, cx| {
            s.ingest_protocol_message(
                ProtocolMessage::Registration(Registration {
                    id: "partial-lidar-id".into(),
                    module_type: ModuleType::Lidar,
                    lool_up_id: "lidar_only".into(),
                    parent_id: String::new(),
                }),
                cx,
            );
        });
        window.render_frame(cx);
        assert_eq!(shell.read(cx).active_route(), Route::Lidar);
        assert_eq!(
            window.find("lidar-partial-notice").label(),
            Some("LiDAR registration incomplete")
        );
    })
    .expect("partial lidar notice check");

    // 3. Reconnect full simulated board and verify scan succeeds after recovery
    cx.update(|cx| state.update(cx, |s, cx| s.connect_simulated(cx)));
    assert!(wait_for(
        cx,
        handle,
        &state,
        Duration::from_secs(3),
        |s, cx| {
            s.status() == ConnectionStatus::Connected
                && s.modules()
                    .read(cx)
                    .get_typed::<LidarModule>(sim_ids::LIDAR)
                    .is_some_and(|ld| ld.state().scan_state == ScanState::Idol)
        }
    ));
}

#[gpui_kit::test]
fn keyboard_shortcuts_and_responsive_viewports_work_across_all_routes_and_themes(
    cx: &mut TestAppContext,
) {
    cx.update(init_app);

    let (handle, shell, state) = cx.update(|cx| {
        let mut settings = SettingsStore::in_memory();
        let _ = settings.update(|s| s.enable_simulation_mode = true);
        let state = cx.new(|cx| AppState::new(settings, DeviceKeys::default(), cx));
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(1280.0),
                height: px(800.0),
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
        .expect("open window");
        (window.downcast::<Root>().expect("Root"), shell, state)
    });

    // Connect simulated device so all routes render rich live content
    cx.update(|cx| state.update(cx, |s, cx| s.connect_simulated(cx)));
    assert!(wait_for(
        cx,
        handle,
        &state,
        Duration::from_secs(3),
        |s, cx| { s.status() == ConnectionStatus::Connected && s.modules().read(cx).len() == 14 }
    ));

    // Verify real global keyboard shortcuts on focused AppShell
    cx.update_window(handle.into(), |_, window, cx| {
        let focus = shell.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        window.render_frame(cx);

        window.press("ctrl-3", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Logs);

        window.press("ctrl-2", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Lidar);

        window.press("ctrl-4", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Settings);

        window.press("ctrl-1", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Dashboard);

        window.press("ctrl-b", cx);
        assert!(shell.read(cx).settings(cx).sidebar_collapsed);
        window.press("ctrl-b", cx);
        assert!(!shell.read(cx).settings(cx).sidebar_collapsed);

        let before_mode = PinoraThemeState::global(cx).appearance;
        window.press("ctrl-shift-t", cx);
        assert_ne!(PinoraThemeState::global(cx).appearance, before_mode);
    })
    .expect("keyboard shortcuts");

    // Verify all 4 routes render cleanly at 800×600, 1280×800, and 1440×900 across themes
    let viewports = [(800.0, 600.0), (1280.0, 800.0), (1440.0, 900.0)];
    let routes = [Route::Dashboard, Route::Lidar, Route::Logs, Route::Settings];

    for (w, h) in viewports {
        let viewport = Size {
            width: px(w),
            height: px(h),
        };
        cx.simulate_window_resize(handle.into(), viewport);
        cx.update_window(handle.into(), |_, window, cx| {
            assert_eq!(window.viewport_size(), viewport);
            for appearance in AppearanceMode::ALL {
                for palette in ColorPalette::ALL {
                    shell.update(cx, |sh, cx| {
                        sh.set_appearance(appearance, window, cx);
                        sh.set_palette(palette, window, cx);
                    });
                    for route in routes {
                        shell.update(cx, |sh, cx| sh.navigate(route, cx));
                        window.render_frame(cx);
                        assert_eq!(
                            window.find("active-route-breadcrumb").label(),
                            Some(route.breadcrumb())
                        );
                        let theme_button = window.find("header-theme-cycle").bounds();
                        assert!(theme_button.origin.x + theme_button.size.width <= viewport.width);
                        if route == Route::Lidar {
                            let map = window.find("lidar-heatmap-canvas").bounds().size;
                            assert!(map.width > px(0.0));
                            assert!(f32::from(map.width - map.height).abs() <= 1.0);

                            // Also verify 3D Point Map renders cleanly across every viewport size & theme
                            window.click("lidar-mode-point-map", cx);
                            window.render_frame(cx);
                            let pm = window.find("lidar-point-map-canvas").bounds().size;
                            assert!(pm.width > px(0.0));
                            assert!(f32::from(pm.width - pm.height).abs() <= 1.0);

                            window.click("lidar-mode-heatmap", cx);
                            window.render_frame(cx);
                        }
                    }
                }
            }
        })
        .expect("responsive viewport render sweep");
    }

    cx.simulate_window_resize(
        handle.into(),
        Size {
            width: px(800.0),
            height: px(600.0),
        },
    );
    for (scale, collapsed) in [(1.25, false), (1.5, true)] {
        cx.simulate_window_scale_factor_change(handle.into(), scale);
        cx.update_window(handle.into(), |_, window, cx| {
            let focus = shell.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            if shell.read(cx).settings(cx).sidebar_collapsed != collapsed {
                window.press("ctrl-b", cx);
            }
            window.render_frame(cx);
            assert!(f32::abs(window.scale_factor() - scale) < f32::EPSILON);
            assert_eq!(shell.read(cx).settings(cx).sidebar_collapsed, collapsed);
            let theme_button = window.find("header-theme-cycle").bounds();
            assert!(theme_button.origin.x + theme_button.size.width <= px(800.0));
        })
        .expect("minimum viewport at Windows scaling factors");
    }
}
