//! Read-only physical Button module card showing observed click count.

use gpui_kit::{
    App, IntoElement, ParentElement, Styled,
    assets::IconName,
    component::{ActiveTheme as _, Icon, StyledExt as _, h_flex, tag::Tag, v_flex},
    div, px,
};

use crate::components::module_card::{module_card, parent_controlled_banner, telemetry_panel};
use crate::state::registry::{ButtonState, ModuleEntry};

pub fn render_button_card(entry: &ModuleEntry, button: &ButtonState, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let has_clicks = button.click_count > 0;

    let body = v_flex()
        .w_full()
        .gap_4()
        .children(
            entry
                .has_parent()
                .then(|| parent_controlled_banner(&entry.id, cx)),
        )
        .child(
            telemetry_panel(cx).child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .p_3()
                            .rounded_full()
                            .border_2()
                            .border_color(if has_clicks {
                                theme.primary
                            } else {
                                theme.border
                            })
                            .bg(if has_clicks {
                                theme.primary.opacity(0.12)
                            } else {
                                theme.group_box
                            })
                            .child(Icon::new(IconName::CircleDot).size(px(18.0)).text_color(
                                if has_clicks {
                                    theme.primary
                                } else {
                                    theme.muted_foreground
                                },
                            )),
                    )
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child(if has_clicks {
                                        "Input received"
                                    } else {
                                        "Monitoring input"
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Pressed / released state: unavailable"),
                            ),
                    ),
            ),
        )
        .child(
            h_flex()
                .w_full()
                .items_baseline()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Observed events"),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_semibold()
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.foreground)
                        .child(button.click_count.to_string()),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("The device reports click events without a pressed or released value."),
        );

    module_card(
        IconName::CircleDot,
        "Button",
        &entry.lookup_id,
        &entry.id,
        Some(
            Tag::secondary()
                .outline()
                .child("Read only")
                .into_any_element(),
        ),
        body,
        cx,
    )
}
