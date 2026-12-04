//! Self-contained IR Remote Receiver desktop module: last key & event counter
//! state, `RemoteButtonEvent::Click` handling, and stateless GPUI card rendering.

use std::any::Any;

use gpui_kit::{
    AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window,
    assets::IconName,
    component::{ActiveTheme as _, StyledExt as _, h_flex, tag::Tag, v_flex},
    div, px,
};
use pinora_protocol::{ModuleEvent, Registration, RemoteButton, RemoteButtonEvent};

use crate::components::module_card::{module_card, parent_controlled_banner, telemetry_panel};
use crate::modules::{Module, ModuleMeta};
use crate::state::AppState;

/// Human-readable label for every protocol `RemoteButton` variant.
pub fn format_remote_button(button: RemoteButton) -> &'static str {
    match button {
        RemoteButton::None => "None",
        RemoteButton::Power => "Power",
        RemoteButton::VolumeUp => "Volume Up",
        RemoteButton::FunctionStop => "Function Stop",
        RemoteButton::Previous => "Previous",
        RemoteButton::PlayPause => "Play Pause",
        RemoteButton::Next => "Next",
        RemoteButton::Down => "Down",
        RemoteButton::VolumeDown => "Volume Down",
        RemoteButton::Up => "Up",
        RemoteButton::Zero => "Zero",
        RemoteButton::Equalizer => "Equalizer",
        RemoteButton::StopRepeat => "Stop Repeat",
        RemoteButton::One => "One",
        RemoteButton::Two => "Two",
        RemoteButton::Three => "Three",
        RemoteButton::Four => "Four",
        RemoteButton::Five => "Five",
        RemoteButton::Six => "Six",
        RemoteButton::Seven => "Seven",
        RemoteButton::Eight => "Eight",
        RemoteButton::Nine => "Nine",
    }
}

/// IR remote receiver state reported by the ESP32.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteReceiverState {
    pub last_key: Option<RemoteButton>,
    pub click_count: u64,
}

/// Self-contained read-only IR Remote Receiver desktop module.
pub struct RemoteReceiverModule {
    meta: ModuleMeta,
    state: RemoteReceiverState,
}

impl RemoteReceiverModule {
    pub fn new(reg: &Registration) -> Self {
        Self {
            meta: ModuleMeta::from_registration(reg),
            state: RemoteReceiverState::default(),
        }
    }

    pub fn state(&self) -> &RemoteReceiverState {
        &self.state
    }
}

impl Module for RemoteReceiverModule {
    fn meta(&self) -> &ModuleMeta {
        &self.meta
    }

    fn meta_mut(&mut self) -> &mut ModuleMeta {
        &mut self.meta
    }

    fn handle_event(&mut self, event: &ModuleEvent) -> bool {
        let ModuleEvent::RemoteReceiver(ev) = event else {
            return false;
        };
        match ev {
            RemoteButtonEvent::Click { key } => {
                self.state.last_key = Some(*key);
                self.state.click_count += 1;
            }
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
        let key_text = self
            .state
            .last_key
            .map(format_remote_button)
            .unwrap_or("Awaiting input");

        let body = v_flex()
            .w_full()
            .gap_4()
            .children(
                self.meta
                    .has_parent()
                    .then(|| parent_controlled_banner(&self.meta.id, cx)),
            )
            .child(
                telemetry_panel(cx)
                    .min_h(px(96.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_2xl()
                            .font_semibold()
                            .text_color(if self.state.last_key.is_some() {
                                theme.foreground
                            } else {
                                theme.muted_foreground
                            })
                            .child(key_text),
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
                            .child("Received events"),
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
                    .child("Latest received key · Physical IR remote input"),
            );

        Some(
            module_card(
                IconName::Radio,
                "Remote receiver",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_remote_button_variants_format_cleanly() {
        assert_eq!(format_remote_button(RemoteButton::PlayPause), "Play Pause");
        assert_eq!(format_remote_button(RemoteButton::VolumeUp), "Volume Up");
        assert_eq!(
            format_remote_button(RemoteButton::FunctionStop),
            "Function Stop"
        );
        assert_eq!(format_remote_button(RemoteButton::None), "None");
    }
}
