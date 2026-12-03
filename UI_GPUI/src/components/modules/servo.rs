//! Servo module card: reported angle, neutral-center −90°..+90° [`PivotSlider`],
//! and collapsible min/max pivot limit controls (`SetMinPivot`/`SetMaxPivot`, `ISS-0045`).

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription,
    Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputState},
        v_flex,
    },
    div,
};
use pinora_protocol::{IncomingCommand, ModuleCommand, ServoCommandPayload};

use crate::components::module_card::{
    module_card, module_command_gate, module_footer_notices, parent_controlled_banner,
    telemetry_panel,
};
use crate::components::pivot_slider::{PivotGeometry, PivotSlider, PivotSliderEvent};
use crate::state::registry::ModuleState;
use crate::state::{AppState, ConnectionStatus};

/// Parses a valid servo pivot angle (`-90..=90`).
pub fn parse_servo_limit(raw: &str) -> Option<i32> {
    raw.trim()
        .parse::<i32>()
        .ok()
        .filter(|&v| (-90..=90).contains(&v))
}

pub struct ServoCard {
    state: Entity<AppState>,
    module_id: String,
    slider: Entity<PivotSlider>,
    min_input: Entity<InputState>,
    max_input: Entity<InputState>,
    limits_open: bool,
    sent: bool,
    _subscriptions: Vec<Subscription>,
}

impl ServoCard {
    pub fn new(
        state: Entity<AppState>,
        module_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial = match state.read(cx).registry().get(&module_id).map(|e| &e.state) {
            Some(ModuleState::Servo(sv)) => sv.angle.unwrap_or(0),
            _ => 0,
        };
        let slider = cx.new(|cx| {
            PivotSlider::new(
                format!("servo-slider-{module_id}"),
                "Set angle",
                PivotGeometry::new(-90, 90, 0, 1),
                initial,
                cx,
            )
        });
        let min_input = cx.new(|cx| InputState::new(window, cx).placeholder("-90"));
        let max_input = cx.new(|cx| InputState::new(window, cx).placeholder("90"));

        let sub_slider = cx.subscribe(&slider, |this, _, event: &PivotSliderEvent, cx| {
            if let PivotSliderEvent::Commit(angle) = *event {
                this.send_command(ServoCommandPayload::SetAngle { angle }, cx);
            }
        });
        let sub_state = cx.observe(&state, |_, _, cx| cx.notify());

        Self {
            state,
            module_id,
            slider,
            min_input,
            max_input,
            limits_open: false,
            sent: false,
            _subscriptions: vec![sub_slider, sub_state],
        }
    }

    fn send_command(&mut self, payload: ServoCommandPayload, cx: &mut Context<Self>) {
        self.sent = true;
        let id = self.module_id.clone();
        self.state.update(cx, |s, cx| {
            s.send_command(
                IncomingCommand {
                    id,
                    command: ModuleCommand::Servo(payload),
                },
                cx,
            );
        });
        cx.notify();
    }
}

impl Render for ServoCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let Some(entry) = s.registry().get(&self.module_id) else {
            return div().into_any_element();
        };
        let ModuleState::Servo(servo) = &entry.state else {
            return div().into_any_element();
        };

        let angle = servo.angle;
        let min_pivot = servo.min_pivot;
        let max_pivot = servo.max_pivot;
        let offset = servo.offset;
        let lookup = entry.lookup_id.clone();
        let has_parent = entry.has_parent();
        let connected = s.status() == ConnectionStatus::Connected;
        let eligibility = s.command_eligibility();
        let (disabled, blocked_reason) = module_command_gate(has_parent, connected, &eligibility);
        let cmd_err = s.command_error().map(str::to_string);

        self.slider.update(cx, |sl, cx| {
            sl.set_disabled(disabled, cx);
            if let Some(a) = angle {
                sl.sync_reported(a, cx);
            }
        });

        let min_draft = parse_servo_limit(&self.min_input.read(cx).value());
        let max_draft = parse_servo_limit(&self.max_input.read(cx).value());
        let theme = cx.theme();

        let readout = angle
            .map(|a| format!("{a:.1}°"))
            .unwrap_or_else(|| "Not reported".into());

        let body = v_flex()
            .w_full()
            .gap_4()
            .children(has_parent.then(|| parent_controlled_banner(&self.module_id, cx)))
            .child(
                telemetry_panel(cx).child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Reported angle"),
                        )
                        .child(
                            div()
                                .text_3xl()
                                .font_semibold()
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.foreground)
                                .child(readout),
                        ),
                ),
            )
            .child(
                v_flex().w_full().gap_1().child(self.slider.clone()).child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("-90°")
                        .child("0° · Center")
                        .child("+90°"),
                ),
            )
            .child(
                v_flex()
                    .w_full()
                    .p_3()
                    .gap_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .child("Pivot limits & offset"),
                            )
                            .child(
                                Button::new(format!("servo-limits-toggle-{}", self.module_id))
                                    .ghost()
                                    .label(if self.limits_open {
                                        "Hide"
                                    } else {
                                        "Configure"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.limits_open = !this.limits_open;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .children(self.limits_open.then(|| {
                        v_flex()
                            .w_full()
                            .gap_3()
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "Reported min: {}",
                                        min_pivot
                                            .map(|v| format!("{v}°"))
                                            .unwrap_or_else(|| "—".into())
                                    ))
                                    .child(format!(
                                        "Max: {}",
                                        max_pivot
                                            .map(|v| format!("{v}°"))
                                            .unwrap_or_else(|| "—".into())
                                    ))
                                    .child(format!(
                                        "Offset: {}",
                                        offset
                                            .map(|v| format!("{v}°"))
                                            .unwrap_or_else(|| "—".into())
                                    )),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(Input::new(&self.min_input).disabled(disabled)),
                                    )
                                    .child(
                                        Button::new(format!("servo-apply-min-{}", self.module_id))
                                            .outline()
                                            .label("Set min")
                                            .disabled(disabled || min_draft.is_none())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(min_pivot) = parse_servo_limit(
                                                    &this.min_input.read(cx).value(),
                                                ) {
                                                    this.send_command(
                                                        ServoCommandPayload::SetMinPivot {
                                                            min_pivot,
                                                        },
                                                        cx,
                                                    );
                                                }
                                            })),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(Input::new(&self.max_input).disabled(disabled)),
                                    )
                                    .child(
                                        Button::new(format!("servo-apply-max-{}", self.module_id))
                                            .outline()
                                            .label("Set max")
                                            .disabled(disabled || max_draft.is_none())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(max_pivot) = parse_servo_limit(
                                                    &this.max_input.read(cx).value(),
                                                ) {
                                                    this.send_command(
                                                        ServoCommandPayload::SetMaxPivot {
                                                            max_pivot,
                                                        },
                                                        cx,
                                                    );
                                                }
                                            })),
                                    ),
                            )
                    })),
            )
            .child(module_footer_notices(
                connected,
                blocked_reason.as_deref(),
                self.sent,
                cmd_err.as_deref(),
                cx,
            ));

        module_card(
            IconName::MoveHorizontal,
            "Servo",
            &lookup,
            &self.module_id,
            None,
            body,
            cx,
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servo_limit_parser_accepts_inclusive_pivot_bounds() {
        assert_eq!(parse_servo_limit("-90"), Some(-90));
        assert_eq!(parse_servo_limit("0"), Some(0));
        assert_eq!(parse_servo_limit("90"), Some(90));
        assert_eq!(parse_servo_limit("-91"), None);
        assert_eq!(parse_servo_limit("91"), None);
        assert_eq!(parse_servo_limit("12.5"), None);
    }
}
