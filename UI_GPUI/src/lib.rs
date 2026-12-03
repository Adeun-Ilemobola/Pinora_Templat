//! Pinora Studio native GPUI desktop application.
//!
//! Built directly on `gpui-kit` and the shared `pinora-protocol` crate without
//! WebView or IPC serialization layers.

pub mod app;
pub mod components;
pub mod lidar;
pub mod pages;
pub mod services;
pub mod settings;
pub mod state;
pub mod theme;

use gpui_kit::App;

/// Package version aligned with Pinora first-party workspace metadata (`pinora.toml`).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Initializes GPUI Kit services, keybindings, and initial Pinora theme state.
pub fn init_app(cx: &mut App) {
    gpui_kit::init(cx);
    app::register_keybindings(cx);
    theme::apply_theme(
        theme::AppearanceMode::System,
        theme::ColorPalette::PinoraSage,
        None,
        cx,
    );
}
