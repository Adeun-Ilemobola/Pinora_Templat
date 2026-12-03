//! ESP32 system telemetry card showing ESP-IDF version, protocol version mismatch
//! warning, duplicate lookup warning, 6 memory/flash tiles, waiting skeleton, and standby.

use gpui_kit::{
    App, IntoElement, ParentElement, Styled,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, StyledExt as _, alert::Alert, h_flex, skeleton::Skeleton, tag::Tag,
        v_flex,
    },
    div, px,
};
use pinora_protocol::{PROTOCOL_VERSION, SystemInfo};

use crate::state::ConnectionStatus;

/// Renders the ESP32 statistics card from authoritative [`crate::state::AppState`] data.
pub fn render_esp32_stats_card(
    status: ConnectionStatus,
    info: Option<&SystemInfo>,
    duplicate_lookups: &[String],
    is_simulated: bool,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let connected = status == ConnectionStatus::Connected;

    let subtitle = if let Some(sys) = info.filter(|_| connected) {
        format!(
            "ESP-IDF {} · protocol v{}",
            sys.esp_idf_version, sys.protocol_version
        )
    } else {
        "Memory and firmware reported by your device.".to_string()
    };

    let body: gpui_kit::AnyElement = if !connected {
        v_flex()
            .w_full()
            .flex_1()
            .items_center()
            .justify_center()
            .py_8()
            .gap_2()
            .child(
                div().p_3().rounded_full().bg(theme.secondary).child(
                    Icon::new(IconName::Cpu)
                        .size(px(20.0))
                        .text_color(theme.muted_foreground),
                ),
            )
            .child(
                div()
                    .text_sm()
                    .font_medium()
                    .text_color(theme.foreground)
                    .child("System standing by"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Connect to an ESP32 to view memory, firmware, and system statistics."),
            )
            .into_any_element()
    } else if let Some(sys) = info {
        let version_mismatch = sys.protocol_version != PROTOCOL_VERSION;
        let tiles = [
            ("Total heap", sys.total_heap.as_str()),
            ("Free heap at connect", sys.current_free_heap.as_str()),
            ("Lowest free heap", sys.lowest_free_heap.as_str()),
            ("Largest allocation", sys.largest_allocation.as_str()),
            ("Maximum app slot", sys.maximum_app_slot.as_str()),
            ("Flash", sys.flash.as_str()),
        ];

        v_flex()
            .w_full()
            .gap_3()
            .children(version_mismatch.then(|| {
                Alert::error(
                    "stats-protocol-mismatch",
                    format!(
                        "Firmware speaks protocol v{}; this app expects v{}. Some modules may not work until the firmware and app match.",
                        sys.protocol_version, PROTOCOL_VERSION
                    ),
                )
                .title("Protocol version mismatch")
            }))
            .children((!duplicate_lookups.is_empty()).then(|| {
                Alert::warning(
                    "stats-duplicate-lookups",
                    format!(
                        "Several modules share a lookup name ({}); lookup-based links resolve to the most recently registered module.",
                        duplicate_lookups.join(", ")
                    ),
                )
                .title("Duplicate lookup names")
            }))
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_3()
                    .children(tiles.into_iter().map(|(label, value)| {
                        v_flex()
                            .flex_1()
                            .min_w(px(175.0))
                            .p_3()
                            .gap_1()
                            .rounded_lg()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background.opacity(0.55))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.foreground)
                                    .child(value.to_string()),
                            )
                    })),
            )
            .into_any_element()
    } else {
        v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Waiting for system statistics…"),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_3()
                    .children((0..6).map(|_| {
                        Skeleton::new()
                            .h(px(54.0))
                            .flex_1()
                            .min_w(px(175.0))
                            .rounded_lg()
                    })),
            )
            .into_any_element()
    };

    v_flex()
        .flex_1()
        .min_w(px(340.0))
        .p_5()
        .gap_4()
        .rounded_xl()
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .child(
            h_flex()
                .w_full()
                .items_start()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(IconName::Cpu)
                                        .size(px(16.0))
                                        .text_color(theme.primary),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(theme.foreground)
                                        .child("ESP32 statistics"),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(subtitle),
                        ),
                )
                .children(is_simulated.then(|| Tag::info().outline().child("Simulated"))),
        )
        .child(body)
}
