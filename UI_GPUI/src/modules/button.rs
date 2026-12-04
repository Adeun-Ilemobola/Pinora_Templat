//! Self-contained Button desktop module: read-only click counter state,
//! `ButtonEvent::Ckick` handling, and stateless GPUI card rendering.

use std::any::Any;

use gpui_kit::{
    AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window,
    assets::IconName,
    component::{ActiveTheme as _, Icon, StyledExt as _, h_flex, tag::Tag, v_flex},
    div, px,
};
use pinora_protocol::{ButtonEvent, ModuleEvent, Registration};

use crate::components::module_card::{module_card, parent_controlled_banner, telemetry_panel};
use crate::modules::{Module, ModuleMeta};
use crate::state::AppState;

/// Physical button click counter reported by the ESP32.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub click_count: u64,
}

/// Self-contained read-only Button desktop module.
pub struct ButtonModule {
    meta: ModuleMeta,
    state: ButtonState,
}

impl ButtonModule {
    pub fn new(reg: &Registration) -> Self {
        Self {
            meta: ModuleMeta::from_registration(reg),
            state: ButtonState::default(),
        }
    }

    pub fn state(&self) -> &ButtonState {
        &self.state
    }
}

impl Module for ButtonModule {
    fn meta(&self) -> &ModuleMeta {
        &self.meta
    }

    fn meta_mut(&mut self) -> &mut ModuleMeta {
        &mut self.meta
    }

    fn handle_event(&mut self, event: &ModuleEvent) -> bool {
        let ModuleEvent::Button(ev) = event else {
            return false;
        };
        match ev {
            ButtonEvent::Ckick {} => self.state.click_count += 1,
        }
        true
    }

    fn render_card(
        &mut self,
        _state: &Entity<AppState>,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let theme = cx.theme();
        let has_clicks = self.state.click_count > 0;

        let body = v_flex()
            .w_full()
            .gap_4()
            .children(
                self.meta
                    .has_parent()
                    .then(|| parent_controlled_banner(&self.meta.id, cx)),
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
                            .child(self.state.click_count.to_string()),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("The device reports click events without a pressed or released value."),
            );

        Some(
            module_card(
                IconName::CircleDot,
                "Button",
                self.meta.lookup_id.as_str(),
                &self.meta.id,
                Some(
                    Tag::secondary()
                        .outline()
                        .child("Read only")
                        .into_any_element(),
                ),
                body,
                cx,
            )
            .into_any_element(),
        )
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
