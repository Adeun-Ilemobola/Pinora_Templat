//! Self-contained LED desktop module: state, protocol event handling, command
//! dispatch, and GPUI card rendering.

use std::any::Any;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Window,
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
use pinora_protocol::{
    IncomingCommand, LedCommandPayload, LedEvent, ModuleCommand, ModuleEvent, Registration,
};

use crate::components::module_card::{
    module_card, module_command_gate, module_footer_notices, parent_controlled_banner,
    telemetry_panel,
};
use crate::modules::{Module, ModuleHandler, ModuleMeta};
use crate::state::commands::AppCommand;
use crate::state::{AppState, ConnectionStatus};

/// LED hardware telemetry state reported by the ESP32.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedState {
    /// Reported brightness (`0..=100`); `None` until the device reports it.
    pub brightness: Option<u32>,
}

/// Self-contained LED desktop module owning its state and lazily retained card view.
pub struct LedModule {
    meta: ModuleMeta,
    state: LedState,
    view: Option<Entity<LedCard>>,
}

impl LedModule {
    pub fn new(reg: &Registration) -> Self {
        Self {
            meta: ModuleMeta::from_registration(reg),
            state: LedState::default(),
            view: None,
        }
    }

    pub fn state(&self) -> &LedState {
        &self.state
    }
}

impl Module for LedModule {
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
        let ModuleEvent::Led(ev) = event else {
            return false;
        };
        match ev {
            LedEvent::Brightness { level } => self.state.brightness = Some(*level),
        }
        true
    }

    fn render_card(
        &mut self,
        state: &Entity<AppState>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let initial_brightness = self.state.brightness.unwrap_or(0);
        let module_id = self.meta.id.clone();
        let view = self
            .view
            .get_or_insert_with(|| {
                let modules = state.read(cx).modules().clone();
                cx.new(|cx| {
                    LedCard::new(
                        state.clone(),
                        modules,
                        module_id,
                        initial_brightness,
                        window,
                        cx,
                    )
                })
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

/// Stateful GPUI card view for a single [`LedModule`].
pub struct LedCard {
    state: Entity<AppState>,
    modules: Entity<ModuleHandler>,
    module_id: String,
    slider: Entity<SliderState>,
    draft: u32,
    dragging: bool,
    sent: bool,
    _subscriptions: Vec<Subscription>,
}

impl LedCard {
    fn new(
        state: Entity<AppState>,
        modules: Entity<ModuleHandler>,
        module_id: String,
        initial_brightness: u32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(initial_brightness as f32)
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
                this.send_command(LedCommandPayload::SetState { state: level }, cx);
            }
        });
        let sub_state = cx.observe(&state, |_, _, cx| cx.notify());
        let sub_modules = cx.observe(&modules, |_, _, cx| cx.notify());

        Self {
            state,
            modules,
            module_id,
            slider,
            draft: initial_brightness,
            dragging: false,
            sent: false,
            _subscriptions: vec![sub_slider, sub_state, sub_modules],
        }
    }

    fn send_command(&mut self, payload: LedCommandPayload, cx: &mut Context<Self>) {
        self.sent = true;
        let cmd = IncomingCommand {
            id: self.module_id.clone(),
            command: ModuleCommand::Led(payload),
        };
        self.state.update(cx, |s, cx| {
            s.dispatch(AppCommand::SendDeviceCommand(cmd), cx)
        });
        cx.notify();
    }
}

impl Render for LedCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(module) = self
            .modules
            .read(cx)
            .get_typed::<LedModule>(&self.module_id)
        else {
            return div().into_any_element();
        };

        let reported = module.state().brightness;
        let lookup = module.lookup_id().as_str().to_string();
        let has_parent = module.has_parent();

        let s = self.state.read(cx);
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
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.send_command(LedCommandPayload::Toggle {}, cx);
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
