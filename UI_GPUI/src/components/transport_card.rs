//! Interactive Transport connection card supporting USB Serial, paired Bluetooth
//! Classic SPP, Wi-Fi TCP listener (port + optional bind address), and opt-in
//! Simulated ESP32 mode.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, IndexPath, StyledExt as _,
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputEvent, InputState},
        select::{SearchableVec, Select, SelectState},
        tag::Tag,
        v_flex,
    },
    div, px,
};
use pinora_protocol::bluetooth_config::{DEVICE_NAME, SERVICE_NAME};
use pinora_protocol::wifi_config::DESKTOP_PORT;

use crate::services::ConnectionRequest;
use crate::settings::{AppSettings, SUPPORTED_BAUD_RATES, TransportKind};
use crate::state::commands::AppCommand;
use crate::state::{AppState, ConnectionStatus};

/// Validates a user-entered TCP listener port string (`1..=65535`).
pub fn parse_wifi_port(raw: &str) -> Option<u16> {
    raw.trim().parse::<u16>().ok().filter(|&p| p >= 1)
}

/// Interactive GPUI view for connecting/disconnecting any supported Pinora transport.
pub struct TransportCard {
    state: Entity<AppState>,
    mode_override: Option<TransportKind>,
    serial_select: Entity<SelectState<SearchableVec<SharedString>>>,
    bt_select: Entity<SelectState<SearchableVec<SharedString>>>,
    baud_select: Entity<SelectState<SearchableVec<SharedString>>>,
    wifi_port_input: Entity<InputState>,
    wifi_bind_input: Entity<InputState>,
    last_serial_names: Vec<String>,
    last_bt_names: Vec<String>,
    _subscriptions: Vec<Subscription>,
}

impl TransportCard {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_settings = state.read(cx).settings().clone();
        let initial_baud_idx = SUPPORTED_BAUD_RATES
            .iter()
            .position(|&b| b == initial_settings.default_baud_rate)
            .unwrap_or(0);

        let serial_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(Vec::<SharedString>::new()),
                None,
                window,
                cx,
            )
        });
        let bt_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(Vec::<SharedString>::new()),
                None,
                window,
                cx,
            )
        });
        let baud_items: Vec<SharedString> = SUPPORTED_BAUD_RATES
            .iter()
            .map(|r| SharedString::from(r.to_string()))
            .collect();
        let baud_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(baud_items),
                Some(IndexPath::default().row(initial_baud_idx)),
                window,
                cx,
            )
        });

        let wifi_port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(DESKTOP_PORT.to_string())
                .default_value(initial_settings.default_wifi_port.to_string())
        });
        let wifi_bind_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("0.0.0.0 (optional bind IP)")
                .default_value(initial_settings.default_wifi_bind.clone())
        });

        let mut previous = initial_settings;
        let sub = cx.observe_in(&state, window, move |this, state, window, cx| {
            let settings = state.read(cx).settings();
            if settings != &previous {
                let settings = settings.clone();
                this.refresh_defaults(&previous, &settings, window, cx);
                previous = settings;
            }
            cx.notify();
        });
        let port_edits = cx.subscribe(&wifi_port_input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        // Kick off initial off-UI-thread serial & Bluetooth discovery once on startup.
        state.update(cx, |s, cx| s.refresh_ports(false, cx));

        Self {
            state,
            mode_override: None,
            serial_select,
            bt_select,
            baud_select,
            wifi_port_input,
            wifi_bind_input,
            last_serial_names: Vec::new(),
            last_bt_names: Vec::new(),
            _subscriptions: vec![sub, port_edits],
        }
    }

    fn selected_mode(&self, state: &AppState) -> TransportKind {
        state
            .active_transport()
            .or(self.mode_override)
            .unwrap_or_else(|| state.settings().default_transport)
    }

    fn refresh_defaults(
        &mut self,
        previous: &AppSettings,
        current: &AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !current.enable_simulation_mode && self.mode_override == Some(TransportKind::Simulated) {
            self.mode_override = None;
        }
        if previous.default_baud_rate != current.default_baud_rate {
            let old = previous.default_baud_rate.to_string();
            let new: SharedString = current.default_baud_rate.to_string().into();
            self.baud_select.update(cx, |select, cx| {
                if select
                    .selected_value()
                    .is_some_and(|value| value.as_ref() == old)
                {
                    select.set_selected_value(&new, window, cx);
                }
            });
        }
        if previous.default_wifi_port != current.default_wifi_port {
            self.wifi_port_input.update(cx, |input, cx| {
                if input.value().as_ref() == previous.default_wifi_port.to_string() {
                    input.set_value(current.default_wifi_port.to_string(), window, cx);
                }
            });
        }
        if previous.default_wifi_bind != current.default_wifi_bind {
            self.wifi_bind_input.update(cx, |input, cx| {
                if input.value().as_ref() == previous.default_wifi_bind {
                    input.set_value(current.default_wifi_bind.clone(), window, cx);
                }
            });
        }
    }

    fn sync_port_dropdowns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (serial_names, bt_names): (Vec<String>, Vec<String>) = {
            let s = self.state.read(cx);
            (
                s.serial_ports().iter().map(|p| p.name.clone()).collect(),
                s.bluetooth_ports().iter().map(|p| p.name.clone()).collect(),
            )
        };

        if serial_names != self.last_serial_names {
            let items: Vec<SharedString> = serial_names
                .iter()
                .map(|n| SharedString::from(n.clone()))
                .collect();
            self.serial_select.update(cx, |sel, cx| {
                sel.set_items(SearchableVec::new(items), window, cx);
                if sel.selected_value().is_none() && !serial_names.is_empty() {
                    sel.set_selected_index(Some(IndexPath::default().row(0)), window, cx);
                }
            });
            self.last_serial_names = serial_names;
        }

        if bt_names != self.last_bt_names {
            let items: Vec<SharedString> = bt_names
                .iter()
                .map(|n| SharedString::from(n.clone()))
                .collect();
            self.bt_select.update(cx, |sel, cx| {
                sel.set_items(SearchableVec::new(items), window, cx);
                if sel.selected_value().is_none() && !bt_names.is_empty() {
                    sel.set_selected_index(Some(IndexPath::default().row(0)), window, cx);
                }
            });
            self.last_bt_names = bt_names;
        }
    }

    fn on_toggle_connection(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let status = state.status();
        let selected_mode = self.selected_mode(state);
        let active_or_listening = matches!(
            status,
            ConnectionStatus::Connected
                | ConnectionStatus::Listening
                | ConnectionStatus::Connecting
        );
        if active_or_listening {
            self.state
                .update(cx, |s, cx| s.dispatch(AppCommand::Disconnect, cx));
            return;
        }

        let request = match selected_mode {
            TransportKind::Serial => {
                let port_name = self
                    .serial_select
                    .read(cx)
                    .selected_value()
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                let baud_rate = self
                    .baud_select
                    .read(cx)
                    .selected_value()
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(115_200);
                Some(ConnectionRequest::Serial {
                    port_name,
                    baud_rate,
                })
            }
            TransportKind::Bluetooth => {
                let port_name = self
                    .bt_select
                    .read(cx)
                    .selected_value()
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                Some(ConnectionRequest::Bluetooth { port_name })
            }
            TransportKind::Wifi => {
                let port_raw = self.wifi_port_input.read(cx).value().to_string();
                let bind_raw = self.wifi_bind_input.read(cx).value().to_string();
                parse_wifi_port(&port_raw).map(|port| ConnectionRequest::Wifi {
                    port,
                    bind: (!bind_raw.trim().is_empty()).then_some(bind_raw),
                })
            }
            TransportKind::Simulated => Some(ConnectionRequest::Simulated),
        };

        if let Some(request) = request {
            self.state
                .update(cx, |s, cx| s.dispatch(AppCommand::Connect(request), cx));
        }
    }
}

impl gpui_kit::Render for TransportCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_port_dropdowns(window, cx);

        let theme = cx.theme();
        let s = self.state.read(cx);
        let status = s.status();
        let selected_mode = self.selected_mode(s);
        let busy = status == ConnectionStatus::Connecting;
        let connected_or_listening = matches!(
            status,
            ConnectionStatus::Connected | ConnectionStatus::Listening
        );
        let sim_enabled = s.settings().enable_simulation_mode;
        let ports_loading = s.ports_loading();
        let serial_count = s.serial_ports().len();
        let bt_count = s.bluetooth_ports().len();

        let mut errors: Vec<String> = Vec::new();
        if let Some(err) = s.status_error() {
            errors.push(err.to_string());
        }
        if let Some(err) = s.ports_error()
            && !errors.iter().any(|e| e == err)
        {
            errors.push(err.to_string());
        }

        let display_status =
            if selected_mode == TransportKind::Wifi && status == ConnectionStatus::Disconnected {
                "Stopped"
            } else {
                status.label()
            };

        let status_tag = match status {
            ConnectionStatus::Connected => {
                if s.is_simulated() {
                    Tag::info().outline().child("Simulated")
                } else {
                    Tag::success().outline().child(display_status)
                }
            }
            ConnectionStatus::Listening | ConnectionStatus::Connecting => {
                Tag::warning().outline().child(display_status)
            }
            ConnectionStatus::Error => Tag::danger().outline().child(display_status),
            ConnectionStatus::Disconnected => Tag::secondary().outline().child(display_status),
        };

        let mut modes = vec![
            TransportKind::Serial,
            TransportKind::Bluetooth,
            TransportKind::Wifi,
        ];
        if sim_enabled || selected_mode == TransportKind::Simulated {
            modes.push(TransportKind::Simulated);
        }

        let wifi_port_valid = parse_wifi_port(&self.wifi_port_input.read(cx).value()).is_some();
        let serial_selected = self.serial_select.read(cx).selected_value().is_some();
        let bt_selected = self.bt_select.read(cx).selected_value().is_some();

        let action_disabled = !busy
            && !connected_or_listening
            && match selected_mode {
                TransportKind::Serial => ports_loading || !serial_selected,
                TransportKind::Bluetooth => ports_loading || !bt_selected,
                TransportKind::Wifi => !wifi_port_valid,
                TransportKind::Simulated => false,
            };

        let action_label = if busy {
            "Cancel connection"
        } else if connected_or_listening {
            if selected_mode == TransportKind::Wifi {
                "Stop listener"
            } else {
                "Disconnect"
            }
        } else {
            match selected_mode {
                TransportKind::Wifi => "Start listener",
                TransportKind::Simulated => "Connect simulated ESP32",
                TransportKind::Serial | TransportKind::Bluetooth => "Connect",
            }
        };

        let mode_controls: gpui_kit::AnyElement = match selected_mode {
            TransportKind::Serial => v_flex()
                .w_full()
                .gap_3()
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(150.0))
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Serial port"),
                                )
                                .child(
                                    Select::new(&self.serial_select)
                                        .id("transport-serial-port")
                                        .placeholder("Select a port")
                                        .disabled(connected_or_listening || busy || ports_loading),
                                ),
                        )
                        .child(
                            v_flex()
                                .w(px(140.0))
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Baud rate"),
                                )
                                .child(
                                    Select::new(&self.baud_select)
                                        .id("transport-baud-rate")
                                        .disabled(connected_or_listening || busy),
                                ),
                        ),
                )
                .children((!ports_loading && serial_count == 0 && !connected_or_listening).then(
                    || {
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("No USB serial ports found. Attach an ESP32 over USB and refresh.")
                    },
                ))
                .into_any_element(),

            TransportKind::Bluetooth => v_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Paired outgoing Bluetooth COM port"),
                )
                .child(
                    Select::new(&self.bt_select)
                        .id("transport-bluetooth-port")
                        .placeholder("Select a paired SPP port")
                        .disabled(connected_or_listening || busy || ports_loading),
                )
                .children((!ports_loading && bt_count == 0).then(|| {
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "Pair \"{DEVICE_NAME}\" ({SERVICE_NAME}) in Windows Bluetooth settings, then refresh ports. The USB CP210x port is not the Bluetooth port."
                        ))
                }))
                .into_any_element(),

            TransportKind::Wifi => h_flex()
                .w_full()
                .flex_wrap()
                .gap_3()
                .child(
                    v_flex()
                        .w(px(130.0))
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("TCP port (1–65535)"),
                        )
                        .child(
                            Input::new(&self.wifi_port_input)
                                .id("transport-wifi-port")
                                .disabled(connected_or_listening || busy),
                        ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(170.0))
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Bind address (optional)"),
                        )
                        .child(
                            Input::new(&self.wifi_bind_input)
                                .id("transport-wifi-bind")
                                .disabled(connected_or_listening || busy),
                        ),
                )
                .into_any_element(),

            TransportKind::Simulated => v_flex()
                .w_full()
                .p_3()
                .gap_1()
                .rounded_lg()
                .border_1()
                .border_color(theme.info.opacity(0.45))
                .bg(theme.info.opacity(0.08))
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(Tag::info().outline().child("Simulated"))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(theme.foreground)
                                .child("Deterministic offline ESP32 board"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Exercises real pinora-protocol framing, HMAC auth, all 9 module families, and serpentine LiDAR scans without physical hardware."),
                )
                .into_any_element(),
        };

        let show_refresh = matches!(
            selected_mode,
            TransportKind::Serial | TransportKind::Bluetooth
        );

        v_flex()
            .flex_1()
            .min_w(px(340.0))
            .p_5()
            .gap_4()
            .rounded_xl()
            .border_1()
            .border_color(theme.border)
            .bg(theme.group_box)
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(IconName::Cable)
                                            .size(px(16.0))
                                            .text_color(theme.primary),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(theme.foreground)
                                            .child("Transport"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("USB serial, paired Bluetooth SPP, or Wi-Fi TCP."),
                            ),
                    )
                    .child(status_tag),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(h_flex().flex_wrap().gap_1p5().children(modes.into_iter().map(
                        |kind| {
                            let selected = selected_mode == kind;
                            let icon = match kind {
                                TransportKind::Serial => IconName::Cable,
                                TransportKind::Bluetooth => IconName::Bluetooth,
                                TransportKind::Wifi => IconName::Wifi,
                                TransportKind::Simulated => IconName::Cpu,
                            };
                            let btn = Button::new(format!("transport-mode-{}", kind.id()))
                                .icon(icon)
                                .label(kind.label())
                                .disabled(connected_or_listening || busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let default = this.state.read(cx).settings().default_transport;
                                    this.mode_override = (kind != default).then_some(kind);
                                    cx.notify();
                                }));
                            if selected { btn.primary() } else { btn.outline() }
                        },
                    )))
                    .children(show_refresh.then(|| {
                        Button::new("transport-refresh-ports")
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .label(if ports_loading { "Scanning…" } else { "Refresh ports" })
                            .disabled(ports_loading || busy || connected_or_listening)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.update(cx, |s, cx| s.refresh_ports(true, cx));
                            }))
                    })),
            )
            .child(mode_controls)
            .children((!errors.is_empty()).then(|| {
                Alert::error("transport-errors", errors.join(" · "))
                    .title("Transport notice")
            }))
            .child({
                let btn = Button::new("transport-connect-action")
                    .w_full()
                    .label(action_label)
                    .disabled(action_disabled)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.on_toggle_connection(window, cx);
                    }));
                if connected_or_listening || busy {
                    btn.outline()
                } else {
                    btn.primary()
                }
            })
            .children((!sim_enabled && !connected_or_listening).then(|| {
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Tip: Enable Simulated ESP32 Mode in Settings to preview all hardware controls offline.")
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wifi_port_validation_enforces_valid_tcp_range() {
        assert_eq!(parse_wifi_port("7878"), Some(7878));
        assert_eq!(parse_wifi_port(" 1 "), Some(1));
        assert_eq!(parse_wifi_port("65535"), Some(65535));
        assert_eq!(parse_wifi_port("0"), None);
        assert_eq!(parse_wifi_port("65536"), None);
        assert_eq!(parse_wifi_port("-1"), None);
        assert_eq!(parse_wifi_port("abc"), None);
    }
}
