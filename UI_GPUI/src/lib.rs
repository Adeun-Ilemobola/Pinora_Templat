//! Pinora Studio native GPUI desktop application.
//!
//! Built directly on `gpui-kit` and the shared `pinora-protocol` crate without
//! WebView or IPC serialization layers.

use gpui_kit::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, StyledExt as _, Theme, ThemeMode, button::Button, h_flex, tag::Tag,
        v_flex,
    },
    div, px,
};

/// Package version aligned with Pinora first-party workspace metadata (`pinora.toml`).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Initial Phase 1 foundation shell verifying GPUI Kit rendering, theme switching,
/// icon assets, and direct `pinora-protocol` integration.
pub struct FoundationShell {
    dark_mode: bool,
}

impl FoundationShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let dark_mode = cx.theme().is_dark();
        Self { dark_mode }
    }

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        let mode = if self.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, Some(window), cx);
        cx.notify();
    }
}

impl Render for FoundationShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let mode_label: SharedString = if self.dark_mode {
            "Dark".into()
        } else {
            "Light".into()
        };
        let protocol_badge = format!(
            "Protocol v{} · {}",
            pinora_protocol::PROTOCOL_VERSION,
            APP_VERSION
        );

        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .p_6()
            .gap_5()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .pb_4()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_3()
                            .child(Icon::new(IconName::Cpu).size(px(24.)))
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .items_baseline()
                                            .child(
                                                div()
                                                    .text_xl()
                                                    .font_semibold()
                                                    .child("Pinora"),
                                            )
                                            .child(
                                                div()
                                                    .text_xl()
                                                    .font_semibold()
                                                    .text_color(theme.primary)
                                                    .child("."),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Native GPUI Device Workspace"),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_3()
                            .child(Tag::secondary().child(protocol_badge))
                            .child(
                                Button::new("theme-toggle")
                                    .outline()
                                    .label(format!("Mode: {mode_label}"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_theme(window, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .p_5()
                    .gap_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.group_box)
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .child("CANOPY Phase 1 — Native Foundation Ready"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(
                                "GPUI Kit 0.11.0 window, assets, theme engine, and shared pinora-protocol crate are linked natively.",
                            ),
                    )
                    .child(
                        div()
                            .id("foundation-status")
                            .role(Role::Status)
                            .test_support()
                            .aria_label(mode_label.clone())
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format!(
                                "Active appearance: {mode_label} · Default SPP device: {}",
                                pinora_protocol::bluetooth_config::DEVICE_NAME
                            )),
                    ),
            )
    }
}

/// Initializes GPUI Kit services for Pinora Studio.
pub fn init_app(cx: &mut App) {
    gpui_kit::init(cx);
}
