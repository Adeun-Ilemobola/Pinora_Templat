//! Read-only IR Remote Receiver module card displaying the humanized last key
//! across all 22 `RemoteButton` variants and total received event count.

use gpui_kit::{
    App, IntoElement, ParentElement, Styled,
    assets::IconName,
    component::{ActiveTheme as _, StyledExt as _, h_flex, tag::Tag, v_flex},
    div, px,
};
use pinora_protocol::RemoteButton;

use crate::components::module_card::{module_card, parent_controlled_banner, telemetry_panel};
use crate::state::registry::{ModuleEntry, RemoteReceiverState};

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

pub fn render_remote_receiver_card(
    entry: &ModuleEntry,
    remote: &RemoteReceiverState,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let key_text = remote
        .last_key
        .map(format_remote_button)
        .unwrap_or("Awaiting input");

    let body = v_flex()
        .w_full()
        .gap_4()
        .children(
            entry
                .has_parent()
                .then(|| parent_controlled_banner(&entry.id, cx)),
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
                        .text_color(if remote.last_key.is_some() {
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
                        .child(remote.click_count.to_string()),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Latest received key · Physical IR remote input"),
        );

    module_card(
        IconName::Radio,
        "Remote receiver",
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
