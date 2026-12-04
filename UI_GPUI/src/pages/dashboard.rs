//! Dashboard page: Transport connection card, ESP32 Statistics card, Device
//! Security card, and modular hardware module grid rendered through [`ModuleHandler`].
//!
//! Notice that `DashboardPage` has zero knowledge of concrete hardware module types
//! (LED, Servo, Stepper, etc.): every module owns its own state, event handling, and
//! card rendering via [`crate::modules::Module`].

use std::rc::Rc;

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Window,
    assets::IconName,
    component::{ActiveTheme as _, Icon, StyledExt as _, h_flex, tag::Tag, v_flex},
    div, px,
};

use crate::components::security_card::{SecurityCardCallbacks, render_device_security_card};
use crate::components::stats_card::render_esp32_stats_card;
use crate::components::transport_card::TransportCard;
use crate::modules::ModuleHandler;
use crate::pages::page_header;
use crate::services::SecurityCommand;
use crate::state::commands::AppCommand;
use crate::state::{AppState, ConnectionStatus};

/// Persistent Dashboard page view coordinating Transport, Telemetry, Security,
/// and the modular hardware module grid.
pub struct DashboardPage {
    state: Entity<AppState>,
    modules: Entity<ModuleHandler>,
    transport_card: Entity<TransportCard>,
    _subscriptions: Vec<Subscription>,
}

impl DashboardPage {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let modules = state.read(cx).modules().clone();
        let transport_card = cx.new(|cx| TransportCard::new(state.clone(), window, cx));
        let sub_state = cx.observe(&state, |_, _, cx| cx.notify());
        let sub_modules = cx.observe(&modules, |_, _, cx| cx.notify());
        Self {
            state,
            modules,
            transport_card,
            _subscriptions: vec![sub_state, sub_modules],
        }
    }
}

impl Render for DashboardPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (
            status,
            connected,
            is_simulated,
            active_transport,
            active_target,
            system_info,
            auth_summary,
            paired_devices,
            cmd_error,
        ) = {
            let s = self.state.read(cx);
            (
                s.status(),
                s.status() == ConnectionStatus::Connected,
                s.is_simulated(),
                s.active_transport(),
                s.active_target().map(str::to_string),
                s.system_info().cloned(),
                s.auth_summary(),
                s.paired_devices().to_vec(),
                s.command_error().map(str::to_string),
            )
        };

        let (duplicate_lookups, has_lidar) = {
            let m = self.modules.read(cx);
            (m.duplicate_lookups().to_vec(), m.first_lidar().is_some())
        };

        // Render every visible top-level module via the shared Module trait.
        let module_cards = self.modules.update(cx, |handler, cx| {
            handler.render_dashboard_modules(&self.state, window, cx)
        });
        let module_card_count = module_cards.len();

        let theme = cx.theme();
        let header_badge: AnyElement = match status {
            ConnectionStatus::Connected if is_simulated => Tag::info()
                .outline()
                .child("Simulated ESP32")
                .into_any_element(),
            ConnectionStatus::Connected => Tag::success()
                .outline()
                .child(format!(
                    "Connected · {}",
                    active_target.as_deref().unwrap_or("ESP32")
                ))
                .into_any_element(),
            ConnectionStatus::Listening => Tag::warning()
                .outline()
                .child(format!(
                    "Listening · {}",
                    active_target.as_deref().unwrap_or("Wi-Fi")
                ))
                .into_any_element(),
            ConnectionStatus::Connecting => Tag::warning()
                .outline()
                .child("Connecting…")
                .into_any_element(),
            ConnectionStatus::Error => Tag::danger()
                .outline()
                .child("Connection error")
                .into_any_element(),
            ConnectionStatus::Disconnected => Tag::secondary()
                .outline()
                .child("No device connected")
                .into_any_element(),
        };

        let show_security = connected || !paired_devices.is_empty();
        let state_for_pair = self.state.clone();
        let state_for_clear = self.state.clone();
        let state_for_forget = self.state.clone();

        let security_section = show_security.then(|| {
            render_device_security_card(
                &auth_summary,
                active_transport,
                &paired_devices,
                cmd_error.as_deref(),
                SecurityCardCallbacks {
                    on_pair: Rc::new(move |_, cx| {
                        state_for_pair.update(cx, |st, cx| {
                            st.dispatch(AppCommand::Security(SecurityCommand::ProvisionKey), cx);
                        });
                    }),
                    on_clear_key: Rc::new(move |_, cx| {
                        state_for_clear.update(cx, |st, cx| {
                            st.dispatch(AppCommand::Security(SecurityCommand::ClearKey), cx);
                        });
                    }),
                    on_forget_device: Rc::new(move |device_id, _, cx| {
                        state_for_forget.update(cx, |st, cx| {
                            st.dispatch(
                                AppCommand::Security(SecurityCommand::ForgetDevice { device_id }),
                                cx,
                            );
                        });
                    }),
                },
                cx,
            )
        });

        let modules_body: AnyElement = if module_cards.is_empty() {
            let (title, description) = if !connected {
                (
                    "Your workspace starts here",
                    "Connect to an ESP32 via Bluetooth SPP, Wi-Fi TCP, or USB Serial above — or enable Simulated ESP32 Mode in Settings to explore every control offline.",
                )
            } else if has_lidar {
                (
                    "LiDAR registered",
                    "This device only exposes a composite LiDAR assembly. Open the LiDAR workspace in the sidebar to view scans and range controls.",
                )
            } else {
                (
                    "Waiting for hardware modules",
                    "Connected to the device. Registered LED, Servo, Stepper, IMU, Rangefinder, RFID, Button, and IR Remote modules will appear here automatically.",
                )
            };

            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .p_8()
                .gap_2()
                .rounded_xl()
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
                .child(
                    div().p_3().rounded_full().bg(theme.secondary).child(
                        Icon::new(IconName::CircuitBoard)
                            .size(px(20.0))
                            .text_color(theme.muted_foreground),
                    ),
                )
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .max_w(px(540.0))
                        .text_center()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(description),
                )
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .flex_wrap()
                .items_start()
                .gap_4()
                .children(
                    module_cards
                        .into_iter()
                        .map(|el| div().flex_1().min_w(px(330.0)).max_w(px(520.0)).child(el)),
                )
                .into_any_element()
        };

        v_flex()
            .w_full()
            .gap_6()
            .child(page_header(
                "Control center",
                "Dashboard",
                "A clear view of your hardware. Connect, monitor, and control.",
                Some(header_badge),
                cx,
            ))
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_stretch()
                    .gap_4()
                    .child(self.transport_card.clone())
                    .child(render_esp32_stats_card(
                        status,
                        system_info.as_ref(),
                        &duplicate_lookups,
                        is_simulated,
                        cx,
                    )),
            )
            .children(security_section)
            .child(
                v_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_semibold()
                                            .text_color(theme.foreground)
                                            .child("Hardware modules"),
                                    )
                                    .child(
                                        Tag::secondary()
                                            .outline()
                                            .child(format!("{module_card_count}")),
                                    ),
                            )
                            .children(has_lidar.then(|| {
                                Tag::info().outline().child("LiDAR active on LiDAR route")
                            })),
                    )
                    .child(modules_body),
            )
    }
}
