//! VL53L1X Rangefinder module card: distance readout (`mm`), ranging badge,
//! reported budget & mode, Start/Stop ranging, timing budget (`u16`) input,
//! Short/Long distance mode controls, and last invalid measurement notice.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription,
    Window,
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
    IncomingCommand, ModuleCommand, RangefinderCommandPayload, RangefinderDistanceMode,
};

use crate::components::module_card::{
    module_card, module_command_gate, module_footer_notices, parent_controlled_banner,
    telemetry_panel,
};
use crate::state::registry::ModuleState;
use crate::state::{AppState, ConnectionStatus};

/// Parses a valid VL53L1X timing budget (`0..=65535` whole milliseconds).
pub fn parse_timing_budget(raw: &str) -> Option<u16> {
    raw.trim().parse::<u16>().ok()
}

pub struct RangefinderCard {
    state: Entity<AppState>,
    module_id: String,
    budget_input: Entity<InputState>,
    draft_mode: RangefinderDistanceMode,
    sent: bool,
    _subscriptions: Vec<Subscription>,
}

impl RangefinderCard {
    pub fn new(
        state: Entity<AppState>,
        module_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_mode = match state.read(cx).registry().get(&module_id).map(|e| &e.state) {
            Some(ModuleState::Rangefinder(rf)) => rf
                .distance_mode
                .clone()
                .unwrap_or(RangefinderDistanceMode::Long),
            _ => RangefinderDistanceMode::Long,
        };
        let budget_input = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. 50"));
        let sub = cx.observe(&state, |_, _, cx| cx.notify());

        Self {
            state,
            module_id,
            budget_input,
            draft_mode: initial_mode,
            sent: false,
            _subscriptions: vec![sub],
        }
    }

    fn send(&mut self, payload: RangefinderCommandPayload, cx: &mut Context<Self>) {
        self.sent = true;
        let id = self.module_id.clone();
        self.state.update(cx, |s, cx| {
            s.send_command(
                IncomingCommand {
                    id,
                    command: ModuleCommand::Rangefinder(payload),
                },
                cx,
            );
        });
        cx.notify();
    }
}

impl Render for RangefinderCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let Some(entry) = s.registry().get(&self.module_id) else {
            return div().into_any_element();
        };
        let ModuleState::Rangefinder(rf) = &entry.state else {
            return div().into_any_element();
        };

        let lookup = entry.lookup_id.clone();
        let has_parent = entry.has_parent();
        let connected = s.status() == ConnectionStatus::Connected;
        let eligibility = s.command_eligibility();
        let (disabled, blocked_reason) = module_command_gate(has_parent, connected, &eligibility);
        let cmd_err = s.command_error().map(str::to_string);

        let range_mm = rf.range_mm;
        let is_ranging = rf.is_ranging;
        let budget_ms = rf.timing_budget_ms;
        let dist_mode = rf.distance_mode.clone();
        let invalid = rf.invalid_status.clone();

        let budget_draft = parse_timing_budget(&self.budget_input.read(cx).value());
        let theme = cx.theme();

        let badge = match is_ranging {
            Some(true) => Tag::success().outline().child("Ranging").into_any_element(),
            Some(false) => Tag::secondary()
                .outline()
                .child("Stopped")
                .into_any_element(),
            None => Tag::secondary()
                .outline()
                .child("Not reported")
                .into_any_element(),
        };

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
                                .child("Last valid distance"),
                        )
                        .child(
                            h_flex()
                                .items_baseline()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_size(px(36.0))
                                        .font_semibold()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.foreground)
                                        .child(
                                            range_mm
                                                .map(|m| m.to_string())
                                                .unwrap_or_else(|| "—".into()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(theme.muted_foreground)
                                        .child("mm"),
                                ),
                        ),
                ),
            )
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
                                    .child("Reported budget"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.foreground)
                                    .child(
                                        budget_ms
                                            .map(|b| format!("{b} ms"))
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
                                    .child("Reported mode"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .child(match dist_mode {
                                        Some(RangefinderDistanceMode::Short) => "Short",
                                        Some(RangefinderDistanceMode::Long) => "Long",
                                        None => "—",
                                    }),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        Button::new(format!("rf-start-{}", self.module_id))
                            .primary()
                            .flex_1()
                            .label("Start ranging")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send(RangefinderCommandPayload::StartRanging, cx);
                            })),
                    )
                    .child(
                        Button::new(format!("rf-stop-{}", self.module_id))
                            .outline()
                            .flex_1()
                            .label("Stop")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send(RangefinderCommandPayload::StopRanging, cx);
                            })),
                    ),
            )
            .child(div().w_full().h(px(1.0)).bg(theme.border.opacity(0.6)))
            .child(
                v_flex()
                    .w_full()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Timing budget · ms"),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.budget_input).disabled(disabled)),
                            )
                            .child(
                                Button::new(format!("rf-apply-budget-{}", self.module_id))
                                    .outline()
                                    .label("Apply")
                                    .disabled(disabled || budget_draft.is_none())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(ms) =
                                            parse_timing_budget(&this.budget_input.read(cx).value())
                                        {
                                            this.send(
                                                RangefinderCommandPayload::SetTimingBudget {
                                                    milliseconds: ms,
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
                    .w_full()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Distance mode"),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .child({
                                let active = self.draft_mode == RangefinderDistanceMode::Short;
                                let btn = Button::new(format!("rf-mode-short-{}", self.module_id))
                                    .flex_1()
                                    .label("Short")
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.draft_mode = RangefinderDistanceMode::Short;
                                        cx.notify();
                                    }));
                                if active { btn.primary() } else { btn.outline() }
                            })
                            .child({
                                let active = self.draft_mode == RangefinderDistanceMode::Long;
                                let btn = Button::new(format!("rf-mode-long-{}", self.module_id))
                                    .flex_1()
                                    .label("Long")
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.draft_mode = RangefinderDistanceMode::Long;
                                        cx.notify();
                                    }));
                                if active { btn.primary() } else { btn.outline() }
                            })
                            .child(
                                Button::new(format!("rf-apply-mode-{}", self.module_id))
                                    .outline()
                                    .label("Apply")
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mode = this.draft_mode.clone();
                                        this.send(
                                            RangefinderCommandPayload::SetDistanceMode { mode },
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            .children(invalid.map(|status| {
                v_flex()
                    .w_full()
                    .p_2p5()
                    .gap_1()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.warning.opacity(0.6))
                    .bg(theme.warning.opacity(0.08))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Last invalid measurement"),
                    )
                    .child(div().text_xs().text_color(theme.foreground).child(status))
            }))
            .child(module_footer_notices(
                connected,
                blocked_reason.as_deref(),
                self.sent,
                cmd_err.as_deref(),
                cx,
            ));

        module_card(
            IconName::Crosshair,
            "Rangefinder",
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
    fn timing_budget_parser_validates_u16() {
        assert_eq!(parse_timing_budget("50"), Some(50));
        assert_eq!(parse_timing_budget("65535"), Some(65535));
        assert_eq!(parse_timing_budget("-1"), None);
        assert_eq!(parse_timing_budget("70000"), None);
        assert_eq!(parse_timing_budget("abc"), None);
    }
}
