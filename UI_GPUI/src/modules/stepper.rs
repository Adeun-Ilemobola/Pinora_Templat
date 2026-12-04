//! Self-contained Stepper Motor desktop module: multi-turn state, protocol event
//! handling, interactive [`StepperDial`], `Move to 0°` + `Move to origin`, and
//! pivot/motion settings card rendering.

use std::any::Any;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputState},
        tag::Tag,
        v_flex,
    },
    div, px,
};
use pinora_protocol::{
    IncomingCommand, ModuleCommand, ModuleEvent, PivotPoint, Registration,
    StepperMotorCommandPayload, StepperMotorEvent, StepperStateType,
};

use crate::components::module_card::{
    module_card, module_command_gate, module_footer_notices, parent_controlled_banner,
};
use crate::components::stepper_dial::{StepperDial, StepperDialEvent};
use crate::modules::{Module, ModuleHandler, ModuleMeta};
use crate::state::commands::AppCommand;
use crate::state::{AppState, ConnectionStatus};

/// Parses a finite floating-point stepper angle (degrees).
pub fn parse_finite_angle(raw: &str) -> Option<f32> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
}

const STEPPER_MODES: [StepperStateType; 4] = [
    StepperStateType::Idle,
    StepperStateType::Moving,
    StepperStateType::Homing,
    StepperStateType::Pivot,
];

fn mode_label(mode: StepperStateType) -> &'static str {
    match mode {
        StepperStateType::Idle => "Idle",
        StepperStateType::Moving => "Moving",
        StepperStateType::Homing => "Homing",
        StepperStateType::Pivot => "Pivot",
    }
}

/// Stepper motor telemetry state reported by the ESP32.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StepperState {
    /// Reported `(angle_deg, step_count)`.
    pub angle: Option<(f32, f32)>,
    pub pivot_min: Option<f32>,
    pub pivot_max: Option<f32>,
    pub mode: Option<StepperStateType>,
    pub origin_reported: bool,
    pub origin: Option<f32>,
    pub pivot_point: Option<PivotPoint>,
}

/// Self-contained Stepper Motor desktop module owning its state and retained card view.
pub struct StepperModule {
    meta: ModuleMeta,
    state: StepperState,
    view: Option<Entity<StepperCard>>,
}

impl StepperModule {
    pub fn new(reg: &Registration) -> Self {
        Self {
            meta: ModuleMeta::from_registration(reg),
            state: StepperState::default(),
            view: None,
        }
    }

    pub fn state(&self) -> &StepperState {
        &self.state
    }
}

impl Module for StepperModule {
    fn meta(&self) -> &ModuleMeta {
        &self.meta
    }

    fn meta_mut(&mut self) -> &mut ModuleMeta {
        &mut self.meta
    }

    fn on_disconnect(&mut self) {
        self.view = None;
    }

    fn handle_event(&mut self, event: &ModuleEvent) -> bool {
        let ModuleEvent::StepperMotor(ev) = event else {
            return false;
        };
        match ev {
            StepperMotorEvent::GetAngle { angle, step } => {
                self.state.angle = Some((*angle, *step));
            }
            StepperMotorEvent::GetPivotMin { pivot_min } => {
                self.state.pivot_min = Some(*pivot_min);
            }
            StepperMotorEvent::GetPivotMax { pivot_max } => {
                self.state.pivot_max = Some(*pivot_max);
            }
            StepperMotorEvent::GetMode { mode } => self.state.mode = Some(*mode),
            StepperMotorEvent::GetOrigin { origin } => {
                self.state.origin_reported = true;
                self.state.origin = *origin;
            }
            StepperMotorEvent::GetPivotPoint { pivot_point } => {
                self.state.pivot_point = Some(*pivot_point);
            }
        }
        true
    }

    fn render_card(
        &mut self,
        state: &Entity<AppState>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let module_id = self.meta.id.clone();
        let view = self
            .view
            .get_or_insert_with(|| {
                let modules = state.read(cx).modules().clone();
                cx.new(|cx| StepperCard::new(state.clone(), modules, module_id, window, cx))
            })
            .clone();
        Some(view.into_any_element())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Stateful GPUI card view for a single [`StepperModule`].
pub struct StepperCard {
    state: Entity<AppState>,
    modules: Entity<ModuleHandler>,
    module_id: String,
    dial: Entity<StepperDial>,
    target_input: Entity<InputState>,
    pivot_min_input: Entity<InputState>,
    pivot_max_input: Entity<InputState>,
    draft_mode: StepperStateType,
    settings_open: bool,
    sent: bool,
    _subscriptions: Vec<Subscription>,
}

impl StepperCard {
    fn new(
        state: Entity<AppState>,
        modules: Entity<ModuleHandler>,
        module_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let dial = cx.new(|cx| StepperDial::new(format!("stepper-dial-{module_id}"), cx));
        let target_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Signed, multiple turns"));
        let pivot_min_input = cx.new(|cx| InputState::new(window, cx).placeholder("Draft minimum"));
        let pivot_max_input = cx.new(|cx| InputState::new(window, cx).placeholder("Draft maximum"));

        let sub_dial = cx.subscribe_in(
            &dial,
            window,
            |this, _, event: &StepperDialEvent, window, cx| match *event {
                StepperDialEvent::TargetChanged(angle) => {
                    let text = angle.map(|a| format!("{a:.1}")).unwrap_or_default();
                    this.target_input
                        .update(cx, |inp, cx| inp.set_value(text, window, cx));
                    cx.notify();
                }
                StepperDialEvent::Commit(angle) => {
                    this.send(StepperMotorCommandPayload::MoveToAngle { angle }, cx);
                }
            },
        );
        let sub_state = cx.observe(&state, |_, _, cx| cx.notify());
        let sub_modules = cx.observe(&modules, |_, _, cx| cx.notify());

        Self {
            state,
            modules,
            module_id,
            dial,
            target_input,
            pivot_min_input,
            pivot_max_input,
            draft_mode: StepperStateType::Idle,
            settings_open: false,
            sent: false,
            _subscriptions: vec![sub_dial, sub_state, sub_modules],
        }
    }

    fn send(&mut self, payload: StepperMotorCommandPayload, cx: &mut Context<Self>) {
        self.sent = true;
        let cmd = IncomingCommand {
            id: self.module_id.clone(),
            command: ModuleCommand::StepperMotor(payload),
        };
        self.state.update(cx, |s, cx| {
            s.dispatch(AppCommand::SendDeviceCommand(cmd), cx)
        });
        cx.notify();
    }
}

impl Render for StepperCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(module) = self
            .modules
            .read(cx)
            .get_typed::<StepperModule>(&self.module_id)
        else {
            return div().into_any_element();
        };

        let stepper = module.state();
        let lookup = module.lookup_id().as_str().to_string();
        let has_parent = module.has_parent();
        let reported_angle = stepper.angle.map(|(a, _)| a);
        let reported_steps = stepper.angle.map(|(_, st)| st);
        let reported_mode = stepper.mode;
        let pivot_min = stepper.pivot_min;
        let pivot_max = stepper.pivot_max;
        let origin_reported = stepper.origin_reported;
        let origin = stepper.origin;
        let pivot_point = stepper.pivot_point;

        let s = self.state.read(cx);
        let connected = s.status() == ConnectionStatus::Connected;
        let eligibility = s.command_eligibility();
        let (disabled, blocked_reason) = module_command_gate(has_parent, connected, &eligibility);
        let cmd_err = s.command_error().map(str::to_string);

        let target_draft = parse_finite_angle(&self.target_input.read(cx).value());
        let min_draft = parse_finite_angle(&self.pivot_min_input.read(cx).value());
        let max_draft = parse_finite_angle(&self.pivot_max_input.read(cx).value());

        self.dial.update(cx, |d, cx| {
            d.sync_state(reported_angle, reported_steps, target_draft, disabled, cx);
        });

        let theme = cx.theme();
        let badge = match reported_mode {
            Some(StepperStateType::Moving) => {
                Tag::success().outline().child("Moving").into_any_element()
            }
            Some(other) => Tag::secondary()
                .outline()
                .child(mode_label(other))
                .into_any_element(),
            None => Tag::secondary()
                .outline()
                .child("Mode unknown")
                .into_any_element(),
        };

        let origin_text = if !origin_reported {
            "Not reported".to_string()
        } else {
            origin
                .map(|o| format!("{o:.1}°"))
                .unwrap_or_else(|| "Unset".into())
        };
        let pivot_point_text = match pivot_point {
            Some(PivotPoint::Min) => "Min",
            Some(PivotPoint::Max) => "Max",
            None => "Not reported",
        };

        let body = v_flex()
            .w_full()
            .gap_4()
            .children(has_parent.then(|| parent_controlled_banner(&self.module_id, cx)))
            .child(self.dial.clone())
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .p_3()
                            .gap_1()
                            .rounded_lg()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background.opacity(0.5))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Reported total angle"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.foreground)
                                    .child(
                                        reported_angle
                                            .map(|a| format!("{a:.1}°"))
                                            .unwrap_or_else(|| "—".into()),
                                    ),
                            ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .p_3()
                            .gap_1()
                            .rounded_lg()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background.opacity(0.5))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Derived revolutions"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.foreground)
                                    .child(
                                        reported_angle
                                            .map(|a| format!("{:.3}", a / 360.0))
                                            .unwrap_or_else(|| "—".into()),
                                    ),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Target angle · total degrees"),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.target_input).disabled(disabled)),
                            )
                            .child(
                                Button::new(format!("stepper-move-{}", self.module_id))
                                    .primary()
                                    .label("Move")
                                    .disabled(disabled || target_draft.is_none())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(angle) =
                                            parse_finite_angle(&this.target_input.read(cx).value())
                                        {
                                            this.send(
                                                StepperMotorCommandPayload::MoveToAngle { angle },
                                                cx,
                                            );
                                        }
                                    })),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        Button::new(format!("stepper-zero-{}", self.module_id))
                            .outline()
                            .flex_1()
                            .label("Move to 0°")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.target_input
                                    .update(cx, |inp, cx| inp.set_value("0", window, cx));
                                this.send(
                                    StepperMotorCommandPayload::MoveToAngle { angle: 0.0 },
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new(format!("stepper-origin-{}", self.module_id))
                            .outline()
                            .flex_1()
                            .label("Move to origin")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send(StepperMotorCommandPayload::MoveToOrigin {}, cx);
                            })),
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
                                    .child("Pivot & motion settings"),
                            )
                            .child(
                                Button::new(format!("stepper-settings-toggle-{}", self.module_id))
                                    .ghost()
                                    .label(if self.settings_open { "Hide" } else { "Configure" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings_open = !this.settings_open;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .children(self.settings_open.then(|| {
                        v_flex()
                            .w_full()
                            .gap_3()
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!(
                                                "Pivot minimum (reported: {})",
                                                pivot_min
                                                    .map(|v| format!("{v:.1}°"))
                                                    .unwrap_or_else(|| "Not reported".into())
                                            )),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .child(div().flex_1().child(
                                                Input::new(&self.pivot_min_input).disabled(disabled),
                                            ))
                                            .child(
                                                Button::new(format!(
                                                    "stepper-apply-min-{}",
                                                    self.module_id
                                                ))
                                                .outline()
                                                .label("Apply")
                                                .disabled(disabled || min_draft.is_none())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if let Some(pivot_min) = parse_finite_angle(
                                                        &this.pivot_min_input.read(cx).value(),
                                                    ) {
                                                        this.send(
                                                            StepperMotorCommandPayload::SetPivotMin {
                                                                pivot_min,
                                                            },
                                                            cx,
                                                        );
                                                    }
                                                })),
                                            ),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!(
                                                "Pivot maximum (reported: {})",
                                                pivot_max
                                                    .map(|v| format!("{v:.1}°"))
                                                    .unwrap_or_else(|| "Not reported".into())
                                            )),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .child(div().flex_1().child(
                                                Input::new(&self.pivot_max_input).disabled(disabled),
                                            ))
                                            .child(
                                                Button::new(format!(
                                                    "stepper-apply-max-{}",
                                                    self.module_id
                                                ))
                                                .outline()
                                                .label("Apply")
                                                .disabled(disabled || max_draft.is_none())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if let Some(pivot_max) = parse_finite_angle(
                                                        &this.pivot_max_input.read(cx).value(),
                                                    ) {
                                                        this.send(
                                                            StepperMotorCommandPayload::SetPivotMax {
                                                                pivot_max,
                                                            },
                                                            cx,
                                                        );
                                                    }
                                                })),
                                            ),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .child(
                                        Button::new(format!("stepper-go-min-{}", self.module_id))
                                            .outline()
                                            .flex_1()
                                            .label("Move to min")
                                            .disabled(disabled)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.send(
                                                    StepperMotorCommandPayload::MoveToPivotMin {},
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new(format!("stepper-go-max-{}", self.module_id))
                                            .outline()
                                            .flex_1()
                                            .label("Move to max")
                                            .disabled(disabled)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.send(
                                                    StepperMotorCommandPayload::MoveToPivotMax {},
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                            .child(div().w_full().h(px(1.0)).bg(theme.border.opacity(0.6)))
                            .child(
                                v_flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Motion mode"),
                                    )
                                    .child(h_flex().flex_wrap().gap_1p5().children(
                                        STEPPER_MODES.into_iter().map(|mode| {
                                            let selected = self.draft_mode == mode;
                                            let btn = Button::new(format!(
                                                "stepper-mode-{}-{}",
                                                self.module_id,
                                                mode_label(mode)
                                            ))
                                            .label(mode_label(mode))
                                            .disabled(disabled)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.draft_mode = mode;
                                                cx.notify();
                                            }));
                                            if selected { btn.primary() } else { btn.outline() }
                                        }),
                                    ))
                                    .child(
                                        Button::new(format!(
                                            "stepper-apply-mode-{}",
                                            self.module_id
                                        ))
                                        .outline()
                                        .w_full()
                                        .label("Apply mode")
                                        .disabled(disabled)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let mode = this.draft_mode;
                                            this.send(
                                                StepperMotorCommandPayload::SetMode { mode },
                                                cx,
                                            );
                                        })),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Homing runs the device's pivot cycle; it does not reset the position counter."),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("Origin: {origin_text}"))
                                    .child(format!("Last pivot: {pivot_point_text}")),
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
            IconName::RotateCw,
            "Stepper",
            &lookup,
            &self.module_id,
            Some(badge),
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
    fn finite_angle_parser_accepts_signed_and_rejects_nan_or_inf() {
        assert_eq!(parse_finite_angle("90.25"), Some(90.25));
        assert_eq!(parse_finite_angle("-720"), Some(-720.0));
        assert_eq!(parse_finite_angle("NaN"), None);
        assert_eq!(parse_finite_angle("inf"), None);
        assert_eq!(parse_finite_angle(""), None);
    }
}
