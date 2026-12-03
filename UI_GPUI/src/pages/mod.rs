//! Top-level feature pages rendered inside [`crate::app::AppShell`].

pub mod dashboard;
pub mod logs;
pub mod settings;

use gpui_kit::{
    App, IntoElement, ParentElement, Styled,
    assets::IconName,
    component::{ActiveTheme as _, Icon, StyledExt as _, h_flex, tag::Tag, v_flex},
    div, px,
};

/// Shared page header matching Pinora's calm hardware workspace hierarchy.
pub fn page_header(
    eyebrow: &'static str,
    title: &'static str,
    description: &'static str,
    trailing: Option<gpui_kit::AnyElement>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .w_full()
        .items_start()
        .justify_between()
        .gap_4()
        .pb_2()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(theme.muted_foreground)
                        .child(eyebrow.to_uppercase()),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(description),
                ),
        )
        .children(trailing)
}

/// Standard empty/placeholder card used across workspace routes.
pub fn workspace_placeholder_card(
    icon: IconName,
    title: &'static str,
    description: &'static str,
    phase_note: &'static str,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_10()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(48.0))
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .child(
                    Icon::new(icon)
                        .size(px(22.0))
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(
            div()
                .text_base()
                .font_semibold()
                .text_color(theme.foreground)
                .child(title),
        )
        .child(
            div()
                .max_w(px(520.0))
                .text_center()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(description),
        )
        .child(Tag::secondary().outline().child(phase_note))
}
