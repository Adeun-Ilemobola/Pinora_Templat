#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::Duration;

use gpui_kit::{
    App, AppContext, Bounds, Point, Size, TitlebarOptions, WindowBounds, WindowOptions, px,
};
use pinora_studio::{app::AppShell, init_app, state::AppState};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let smoke_exit_ms = std::env::var("PINORA_SMOKE_EXIT_MS")
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok());

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            init_app(cx);
            let app_state = cx.new(AppState::load_default);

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
}
