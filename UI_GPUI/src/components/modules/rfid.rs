//! RFID module card: Read/Write mode badge & buttons, last scanned tag UID +
//! read payload, last write result (`Good`/`Bad` + info), and validated decimal
//! byte payload (`0..=255`) writer.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription,
    Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputState},
        tag::Tag,
        v_flex,
    },
    div, px,
};
use pinora_protocol::{IncomingCommand, MddeRfid, ModuleCommand, RfidCommand, WriteState};

use crate::components::module_card::{
    module_card, module_command_gate, module_footer_notices, parent_controlled_banner,
    telemetry_panel,
};
use crate::state::registry::ModuleState;
use crate::state::{AppState, ConnectionStatus};

/// Parses space- or comma-separated decimal bytes (`0..=255`).
pub fn parse_rfid_bytes(raw: &str) -> Result<Vec<u8>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter one or more decimal bytes (0–255).".into());
    }
    let mut bytes = Vec::new();
    for token in trimmed.split(|c: char| c.is_whitespace() || c == ',') {
        if token.is_empty() {
            continue;
        }
        let byte = token
            .parse::<u8>()
            .map_err(|_| format!("'{token}' is not a valid byte (0–255)."))?;
        bytes.push(byte);
    }
    if bytes.is_empty() {
        return Err("Enter one or more decimal bytes (0–255).".into());
    }
    Ok(bytes)
}

pub struct RfidCard {
    state: Entity<AppState>,
    module_id: String,
    payload_input: Entity<InputState>,
    sent: bool,
    _subscriptions: Vec<Subscription>,
}

impl RfidCard {
    pub fn new(
        state: Entity<AppState>,
        module_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let payload_input = cx.new(|cx| InputState::new(window, cx).placeholder("04 162 60 145"));
        let sub = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            module_id,
            payload_input,
            sent: false,
            _subscriptions: vec![sub],
        }
    }

    fn send(&mut self, payload: RfidCommand, cx: &mut Context<Self>) {
        self.sent = true;
        let id = self.module_id.clone();
        self.state.update(cx, |s, cx| {
            s.send_command(
                IncomingCommand {
                    id,
                    command: ModuleCommand::Rfid(payload),
                },
                cx,
            );
        });
        cx.notify();
    }
}

impl Render for RfidCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let Some(entry) = s.registry().get(&self.module_id) else {
            return div().into_any_element();
        };
        let ModuleState::Rfid(rfid) = &entry.state else {
            return div().into_any_element();
        };

        let lookup = entry.lookup_id.clone();
        let has_parent = entry.has_parent();
        let connected = s.status() == ConnectionStatus::Connected;
        let eligibility = s.command_eligibility();
        let (disabled, blocked_reason) = module_command_gate(has_parent, connected, &eligibility);
        let cmd_err = s.command_error().map(str::to_string);

        let card_uid = rfid.card_uid.clone();
        let card_data = rfid.card_data.clone();
        let mode = rfid.mode;
        let write_state = rfid.write_state.clone();

        let raw_payload = self.payload_input.read(cx).value().to_string();
        let parsed_payload = parse_rfid_bytes(&raw_payload);
        let show_parse_err = !raw_payload.trim().is_empty() && parsed_payload.is_err();
        let theme = cx.theme();

        let mode_badge = match mode {
            Some(MddeRfid::Read) => Tag::info().outline().child("Read mode").into_any_element(),
            Some(MddeRfid::Write) => Tag::warning()
                .outline()
                .child("Write mode")
                .into_any_element(),
            None => Tag::secondary()
                .outline()
                .child("Mode unknown")
                .into_any_element(),
        };

        let write_badge = match write_state.as_ref().map(|(st, _)| st) {
            Some(WriteState::Good) => Tag::success().outline().child("Succeeded"),
            Some(WriteState::Bad) => Tag::danger().outline().child("Failed"),
            None => Tag::secondary().outline().child("Not reported"),
        };

        let body = v_flex()
            .w_full()
            .gap_4()
            .children(has_parent.then(|| parent_controlled_banner(&self.module_id, cx)))
            .child(
                telemetry_panel(cx).child(
                    v_flex()
                        .gap_2()
                        .child(
                            Icon::new(IconName::ScanLine)
                                .size(px(18.0))
                                .text_color(theme.primary),
                        )
                        .child(
                            div()
                                .text_lg()
                                .font_semibold()
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.foreground)
                                .child(
                                    card_uid.clone().unwrap_or_else(|| "No tag received".into()),
                                ),
                        )
                        .child(div().text_xs().text_color(theme.muted_foreground).child(
                            if card_uid.is_some() {
                                "Last received UID · Presence is not reported"
                            } else {
                                "Present an RFID tag to the reader"
                            },
                        )),
                ),
            )
            .children(card_data.map(|data| {
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Read payload"),
                    )
                    .child(
                        div()
                            .w_full()
                            .p_2p5()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background.opacity(0.5))
                            .font_family(theme.mono_font_family.clone())
                            .text_xs()
                            .text_color(theme.foreground)
                            .child(if data.is_empty() {
                                "Empty payload".into()
                            } else {
                                data
                            }),
                    )
            }))
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Last write result"),
                            )
                            .child(write_badge),
                    )
                    .children(
                        write_state
                            .as_ref()
                            .filter(|(_, info)| !info.is_empty())
                            .map(|(_, info)| {
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(info.clone())
                            }),
                    ),
            )
            .child(div().w_full().h(px(1.0)).bg(theme.border.opacity(0.6)))
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        Button::new(format!("rfid-read-mode-{}", self.module_id))
                            .outline()
                            .flex_1()
                            .label("Read mode")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send(RfidCommand::ReadMode {}, cx);
                            })),
                    )
                    .child(
                        Button::new(format!("rfid-write-mode-{}", self.module_id))
                            .outline()
                            .flex_1()
                            .label("Write mode")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send(RfidCommand::WriteMode {}, cx);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Write payload (decimal bytes 0–255, space or comma separated)"),
                    )
                    .child(Input::new(&self.payload_input).disabled(disabled))
                    .children(show_parse_err.then(|| {
                        let msg = parsed_payload.as_ref().err().cloned().unwrap_or_default();
                        div().text_xs().text_color(theme.danger).child(msg)
                    }))
                    .child(
                        Button::new(format!("rfid-queue-write-{}", self.module_id))
                            .primary()
                            .w_full()
                            .label("Queue write payload")
                            .disabled(disabled || parsed_payload.is_err())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let raw = this.payload_input.read(cx).value().to_string();
                                if let Ok(data) = parse_rfid_bytes(&raw) {
                                    this.send(RfidCommand::WritePayload { data }, cx);
                                }
                            })),
                    ),
            )
            .child(module_footer_notices(
                connected,
                blocked_reason.as_deref(),
                self.sent,
                cmd_err.as_deref(),
                cx,
            ));

        module_card(
            IconName::ScanLine,
            "RFID",
            &lookup,
            &self.module_id,
            Some(mode_badge),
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
    fn rfid_byte_parser_handles_spaces_commas_and_rejects_out_of_range() {
        assert_eq!(
            parse_rfid_bytes("04 162, 60,145").unwrap(),
            vec![4, 162, 60, 145]
        );
        assert_eq!(parse_rfid_bytes("0 255").unwrap(), vec![0, 255]);
        assert!(parse_rfid_bytes("").is_err());
        assert!(parse_rfid_bytes("256").is_err());
        assert!(parse_rfid_bytes("-1").is_err());
        assert!(parse_rfid_bytes("0xFF").is_err());
    }
}
