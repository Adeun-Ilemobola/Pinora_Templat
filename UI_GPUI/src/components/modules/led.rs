//! LED module card: reported brightness `%`, On/Off/Unknown badge, commit-on-release
//! 0–100 slider (`SliderEvent::Release`), and Toggle command button.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription,
    Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, StyledExt as _,
        button::Button,
        h_flex,
        slider::{Slider, SliderEvent, SliderState},
        tag::Tag,
        v_flex,
    },
    div,
};
use pinora_protocol::{IncomingCommand, LedCommandPayload, ModuleCommand};

use crate::components::module_card::{
    module_card, module_command_gate, module_footer_notices, parent_controlled_banner,
    telemetry_panel,
};
use crate::state::registry::ModuleState;
use crate::state::{AppState, ConnectionStatus};

pub struct LedCard {
    state: Entity<AppState>,
    module_id: String,
    slider: Entity<SliderState>,
    draft: u32,
    dragging: bool,
    sent: bool,
    _subscriptions: Vec<Subscription>,
}

impl LedCard {
    pub fn new(
        state: Entity<AppState>,
        module_id: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial = match state.read(cx).registry().get(&module_id).map(|e| &e.state) {
            Some(ModuleState::Led(led)) => led.brightness.unwrap_or(0),
            _ => 0,
        };
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(initial as f32)
        });

        let sub_slider = cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| match event {
            SliderEvent::Change(val) => {
                this.dragging = true;
                this.draft = val.end().round().clamp(0.0, 100.0) as u32;
                cx.notify();
            }
            SliderEvent::Release(val) => {
                this.dragging = false;
                let level = val.end().round().clamp(0.0, 100.0) as u32;
                this.draft = level;
                this.send_brightness(level, cx);
            }
        });
        let sub_state = cx.observe(&state, |_, _, cx| cx.notify());

        Self {
            state,
            module_id,
            slider,
            draft: initial,
            dragging: false,
            sent: false,
            _subscriptions: vec![sub_slider, sub_state],
        }
    }

    fn send_brightness(&mut self, level: u32, cx: &mut Context<Self>) {
        self.sent = true;
        let id = self.module_id.clone();
        self.state.update(cx, |s, cx| {
            s.send_command(
                IncomingCommand {
                    id,
                    command: ModuleCommand::Led(LedCommandPayload::SetState { state: level }),
                },
                cx,
            );
        });
        cx.notify();
    }

    fn send_toggle(&mut self, cx: &mut Context<Self>) {
        self.sent = true;
        let id = self.module_id.clone();
        self.state.update(cx, |s, cx| {
            s.send_command(
                IncomingCommand {
                    id,
                    command: ModuleCommand::Led(LedCommandPayload::Toggle {}),
                },
                cx,
            );
        });
        cx.notify();
    }
}

impl Render for LedCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let Some(entry) = s.registry().get(&self.module_id) else {
            return div().into_any_element();
        };
        let ModuleState::Led(led) = &entry.state else {
            return div().into_any_element();
        };

        let reported = led.brightness;
        let lookup = entry.lookup_id.clone();
        let has_parent = entry.has_parent();
        let connected = s.status() == ConnectionStatus::Connected;
        let eligibility = s.command_eligibility();
        let (disabled, blocked_reason) = module_command_gate(has_parent, connected, &eligibility);
        let cmd_err = s.command_error().map(str::to_string);

        if !self.dragging {
            let synced = reported.unwrap_or(0);
            if self.draft != synced {
                self.draft = synced;
                self.slider
                    .update(cx, |sl, cx| sl.set_value(synced as f32, window, cx));
            }
        }

        let theme = cx.theme();
        let badge = match reported {
            None => Tag::secondary()
                .outline()
                .child("Unknown")
                .into_any_element(),
            Some(v) if v > 0 => Tag::success().outline().child("On").into_any_element(),
            Some(_) => Tag::secondary().outline().child("Off").into_any_element(),
        };
        let readout = reported
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "—".into());

        let body = v_flex()
            .w_full()
            .gap_4()
            .children(has_parent.then(|| parent_controlled_banner(&self.module_id, cx)))
            .child(
                telemetry_panel(cx).child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Reported brightness"),
                                )
                                .child(
                                    div()
                                        .text_3xl()
                                        .font_semibold()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.foreground)
                                        .child(readout),
                                ),
                        )
                        .child(badge),
                ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Set brightness")
                            .child(format!("{}%", self.draft)),
                    )
                    .child(
                        Slider::new(&self.slider)
                            .horizontal()
                            .disabled(disabled)
                            .accessibility_label(format!(
                                "Brightness for LED {}",
                                if lookup.is_empty() {
                                    &self.module_id
                                } else {
                                    &lookup
                                }
                            )),
                    ),
            )
            .child(
                Button::new(format!("led-toggle-{}", self.module_id))
                    .outline()
                    .w_full()
                    .label("Toggle LED")
                    .disabled(disabled)
                    .on_click(cx.listener(|this, _, _, cx| this.send_toggle(cx))),
            )
            .child(module_footer_notices(
                connected,
                blocked_reason.as_deref(),
                self.sent,
                cmd_err.as_deref(),
                cx,
            ));

        module_card(
            IconName::Lightbulb,
            "LED",
            &lookup,
            &self.module_id,
            None,
            body,
            cx,
        )
        .into_any_element()
    }
}
