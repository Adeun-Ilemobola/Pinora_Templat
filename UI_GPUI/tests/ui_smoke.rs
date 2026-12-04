use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Point, Role, Size, TestAppContext, WindowBounds, WindowOptions, base::Root,
    px,
};
use pinora_studio::{
    app::{AppShell, Route},
    init_app,
    settings::SettingsStore,
    theme::{AppearanceMode, ColorPalette, PinoraThemeState},
};

#[test]
fn protocol_crate_is_linked_directly() {
    assert_eq!(pinora_protocol::PROTOCOL_VERSION, 2);
    assert_eq!(pinora_protocol::SYSTEM_COMMAND_ID, "SSI");
    assert_eq!(
        pinora_protocol::bluetooth_config::DEVICE_NAME,
        "Pinora Dev ESP32"
    );
    assert_eq!(pinora_protocol::framing::MAX_LINE_BYTES, 8192);
}

fn open_shell(
    cx: &mut TestAppContext,
    settings: SettingsStore,
) -> (gpui_kit::WindowHandle<Root>, gpui_kit::Entity<AppShell>) {
    cx.update(init_app);
    cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(1200.0),
                height: px(780.0),
            },
        };
        let (window, view) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(settings, window, cx)),
        )
        .expect("open headless shell window");
        (window.downcast::<Root>().expect("Root wrapper"), view)
    })
}

#[gpui_kit::test]
fn shell_navigates_routes_and_toggles_sidebar(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, SettingsStore::in_memory());

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(
            window.find("active-route-breadcrumb").role(),
            Some(Role::Status)
        );
        assert_eq!(
            window.find("active-route-breadcrumb").label(),
            Some("Overview")
        );
        assert_eq!(
            window.find("shell-status-summary").label(),
            Some("route:dashboard|sidebar:expanded|appearance:system|palette:pinora-sage")
        );

        // Navigate via real Sidebar menu item clicks while expanded
        window.click("0-0-1", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Logs);
        assert_eq!(window.find("active-route-breadcrumb").label(), Some("Logs"));

        window.click("0-0-2", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Lidar);
        assert_eq!(
            window.find("active-route-breadcrumb").label(),
            Some("LiDAR")
        );

        window.click("0-0-3", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Settings);
        assert_eq!(
            window.find("active-route-breadcrumb").label(),
            Some("Settings")
        );

        window.click("0-0-0", cx);
        assert_eq!(shell.read(cx).active_route(), Route::Dashboard);
        assert_eq!(
            window.find("active-route-breadcrumb").label(),
            Some("Overview")
        );

        // Navigate via header palette button directly into Settings
        window.click("header-palette-shortcut", cx);
        assert_eq!(
            window.find("active-route-breadcrumb").label(),
            Some("Settings")
        );
        assert_eq!(shell.read(cx).active_route(), Route::Settings);

        // Toggle sidebar collapse via SidebarToggleButton ("collapse")
        window.click("collapse", cx);
        assert!(shell.read(cx).settings(cx).sidebar_collapsed);
        assert_eq!(
            window.find("shell-status-summary").label(),
            Some("route:settings|sidebar:collapsed|appearance:system|palette:pinora-sage")
        );

        // Expand sidebar back
        window.click("collapse", cx);
        assert!(!shell.read(cx).settings(cx).sidebar_collapsed);
        assert_eq!(
            window.find("shell-status-summary").label(),
            Some("route:settings|sidebar:expanded|appearance:system|palette:pinora-sage")
        );
    })
    .expect("shell navigation assertions");
}

#[gpui_kit::test]
fn settings_switches_appearance_and_all_five_palettes_live(cx: &mut TestAppContext) {
    let temp_dir = std::env::temp_dir().join(format!(
        "pinora-studio-ui-theme-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    let settings_path = temp_dir.join("settings.json");

    let (handle, shell) = open_shell(cx, SettingsStore::load(settings_path.clone()));
    cx.simulate_window_resize(
        handle.into(),
        Size {
            width: px(1440.0),
            height: px(900.0),
        },
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("header-palette-shortcut", cx);

        // Switch to Dark mode via Settings button
        window.click("appearance-dark", cx);
        assert_eq!(
            PinoraThemeState::global(cx).appearance,
            AppearanceMode::Dark
        );
        assert!(PinoraThemeState::global(cx).resolved_mode.is_dark());

        for _ in 0..24 {
            window.focus_next(cx);
            window.render_frame(cx);
            if window.find("palette-canopy-moss").focused() == Some(true) {
                break;
            }
        }
        assert_eq!(window.find("palette-canopy-moss").focused(), Some(true));
        window.press("space", cx);
        assert_eq!(
            PinoraThemeState::global(cx).palette,
            ColorPalette::CanopyMoss
        );

        // Switch across palettes and verify active theme updates live without restart
        for palette in [
            ColorPalette::CanopyMoss,
            ColorPalette::SlateBlueprint,
            ColorPalette::AmberLab,
            ColorPalette::CobaltTelemetry,
        ] {
            window.click(format!("palette-{}", palette.id()), cx);
            assert_eq!(PinoraThemeState::global(cx).palette, palette);
            assert_eq!(shell.read(cx).settings(cx).palette, palette);
        }

        // Switch to Light mode and verify persisted settings file on disk
        window.click("appearance-light", cx);
        assert_eq!(
            PinoraThemeState::global(cx).appearance,
            AppearanceMode::Light
        );
        assert!(!PinoraThemeState::global(cx).resolved_mode.is_dark());
        assert_eq!(
            window.find("settings-active-mode").label(),
            Some("light:cobalt-telemetry")
        );
    })
    .expect("multi-theme UI assertions");

    // Reload from disk to confirm restart persistence
    let reloaded = SettingsStore::load(settings_path);
    assert_eq!(reloaded.data().appearance, AppearanceMode::Light);
    assert_eq!(reloaded.data().palette, ColorPalette::CobaltTelemetry);
    let _ = std::fs::remove_dir_all(&temp_dir);
}
