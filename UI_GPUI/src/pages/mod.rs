//! Top-level feature pages rendered inside [`crate::app::AppShell`].

pub mod dashboard;
pub mod lidar;
pub mod logs;
pub mod settings;

use gpui_kit::{
    App, IntoElement, ParentElement, Styled,
    component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex},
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
        .flex_wrap()
        .items_start()
        .justify_between()
        .gap_4()
        .pb_2()
        .child(
            v_flex()
                .flex_grow_1()
                .flex_basis(px(260.0))
                .min_w_0()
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
