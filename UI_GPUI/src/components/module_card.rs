//! Shared module card chrome (`ModuleCard`), parent-controlled notice banner,
//! and consistent command-status footer used by all 8 Dashboard module views.

use gpui_kit::{
    App, IntoElement, ParentElement, Styled,
    assets::IconName,
    component::{ActiveTheme as _, Icon, StyledExt as _, alert::Alert, h_flex, tag::Tag, v_flex},
    div, px,
};

use crate::state::auth::CommandEligibility;

/// Renders the consistent Pinora module card shell (`Type · lookup_id` + secondary UUID).
pub fn module_card(
    icon: IconName,
    module_type: &'static str,
    lookup_id: &str,
    uuid: &str,
    badge: Option<gpui_kit::AnyElement>,
    body: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let title = if lookup_id.trim().is_empty() {
        module_type.to_string()
    } else {
        format!("{module_type} · {lookup_id}")
    };

    v_flex()
        .w_full()
        .min_w(px(320.0))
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
                    h_flex()
                        .items_start()
                        .gap_2p5()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .flex_shrink_0()
                                .mt(px(2.0))
                                .child(Icon::new(icon).size(px(16.0)).text_color(theme.primary)),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(theme.foreground)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .child(uuid.to_string()),
                                ),
                        ),
                )
                .children(badge),
        )
        .child(div().w_full().h(px(1.0)).bg(theme.border.opacity(0.6)))
        .child(body)
}

/// Banner shown on modules controlled by a composite parent (e.g., LiDAR child servos).
pub fn parent_controlled_banner(id_prefix: &str, cx: &App) -> impl IntoElement {
    let _ = cx;
    Alert::info(
        format!("{id_prefix}-parent-controlled"),
        "Controlled by its parent module. Direct commands are disabled on this card.",
    )
    .title("Parent-controlled module")
}

/// Standard telemetry highlight panel inside module cards.
pub fn telemetry_panel(cx: &App) -> gpui_kit::Div {
    let theme = cx.theme();
    div()
        .w_full()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background.opacity(0.6))
}

/// Computes whether a module card's controls should be disabled and what reason to show.
pub fn module_command_gate(
    has_parent: bool,
    connected: bool,
    eligibility: &CommandEligibility,
) -> (bool, Option<String>) {
    if has_parent {
        return (
            true,
            Some("Controlled by parent module; direct commands are locked.".into()),
        );
    }
    if !connected {
        return (true, None);
    }
    if !eligibility.allowed {
        return (true, eligibility.reason.clone());
    }
    (false, None)
}

/// Renders standard disconnected / blocked / sent / error notices beneath module controls.
pub fn module_footer_notices(
    connected: bool,
    blocked_reason: Option<&str>,
    sent_notice: bool,
    local_error: Option<&str>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .gap_1p5()
        .children((!connected).then(|| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Disconnected · Showing last reported values")
        }))
        .children(blocked_reason.map(|reason| {
            div()
                .text_xs()
                .text_color(theme.warning)
                .child(reason.to_string())
        }))
        .children(sent_notice.then(|| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Command sent. Readings update when the device reports.")
        }))
        .children(local_error.map(|err| {
            div()
                .text_xs()
                .text_color(theme.danger)
                .child(err.to_string())
        }))
}

/// Reusable small status badge with semantic tone.
pub fn status_tag(label: impl Into<String>, active: bool) -> gpui_kit::AnyElement {
    let text = label.into();
    if active {
        Tag::success().outline().child(text).into_any_element()
    } else {
        Tag::secondary().outline().child(text).into_any_element()
    }
}
