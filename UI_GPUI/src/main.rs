#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    App, AppContext, Bounds, Point, Size, TitlebarOptions, WindowBounds, WindowOptions, px,
};
use pinora_studio::{
    app::AppShell, init_app, services::device_keys::DeviceKeys, settings::SettingsStore,
    state::AppState,
};

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let smoke_exit_ms = if let Some(raw) = std::env::var_os("PINORA_SMOKE_EXIT_MS") {
        let Some(delay) = raw.to_str().and_then(|raw| raw.trim().parse::<u64>().ok()) else {
            log::error!("PINORA_SMOKE_EXIT_MS must contain a nonnegative integer");
            return ExitCode::FAILURE;
        };
        Some(delay)
    } else {
        None
    };
    let simulated = std::env::args_os().any(|arg| arg == "--simulate");
    let startup_status = Rc::new(Cell::new(ExitCode::FAILURE));
    let window_status = Rc::clone(&startup_status);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            init_app(cx);
            let app_state = if simulated {
                cx.new(|cx| {
                    let mut state =
                        AppState::new(SettingsStore::in_memory(), DeviceKeys::default(), cx);
                    state.update_settings(|settings| settings.enable_simulation_mode = true, cx);
                    state.connect_simulated(cx);
                    state
                })
            } else {
                cx.new(AppState::load_default)
            };

            let bounds = Bounds::centered(
                None,
                Size {
                    width: px(1280.0),
                    height: px(820.0),
                },
                cx,
            );

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(Size {
                    width: px(800.0),
                    height: px(600.0),
                }),
                titlebar: Some(TitlebarOptions {
                    title: Some("Pinora Studio".into()),
                    appears_transparent: false,
                    traffic_light_position: Some(Point::default()),
                }),
                ..Default::default()
            };

            if let Err(error) = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| AppShell::with_state(app_state, window, cx))
            }) {
                log::error!("Failed to open Pinora Studio window: {error:#}");
                cx.quit();
                return;
            }
            window_status.set(ExitCode::SUCCESS);

            if let Some(delay_ms) = smoke_exit_ms {
                log::info!("Smoke-test auto-exit armed for {delay_ms} ms");
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(delay_ms))
                        .await;
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }
        });
    startup_status.get()
}
