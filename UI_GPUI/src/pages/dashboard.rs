//! Dashboard page: Transport connection card, ESP32 Statistics card, Device
//! Security card, and top-level hardware module cards for all 8 Dashboard families.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Window,
    assets::IconName,
    component::{ActiveTheme as _, Icon, StyledExt as _, h_flex, tag::Tag, v_flex},
    div, px,
};
use pinora_protocol::ModuleType;

use crate::components::modules::{
    button::render_button_card, imu::ImuCard, led::LedCard, rangefinder::RangefinderCard,
    remote_receiver::render_remote_receiver_card, rfid::RfidCard, servo::ServoCard,
    stepper::StepperCard,
};
use crate::components::security_card::{SecurityCardCallbacks, render_device_security_card};
use crate::components::stats_card::render_esp32_stats_card;
use crate::components::transport_card::TransportCard;
use crate::pages::page_header;
use crate::state::registry::ModuleState;
use crate::state::{AppState, ConnectionStatus};

enum StatefulModuleView {
    Led(Entity<LedCard>),
    Servo(Entity<ServoCard>),
    Imu(Entity<ImuCard>),
    Rangefinder(Entity<RangefinderCard>),
    Rfid(Entity<RfidCard>),
    Stepper(Entity<StepperCard>),
}

/// Persistent Dashboard page view holding retained transport & per-module child views.
pub struct DashboardPage {
    state: Entity<AppState>,
    transport_card: Entity<TransportCard>,
    module_views: HashMap<String, StatefulModuleView>,
    _subscriptions: Vec<Subscription>,
}

impl DashboardPage {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let transport_card = cx.new(|cx| TransportCard::new(state.clone(), window, cx));
        let sub = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            transport_card,
            module_views: HashMap::new(),
            _subscriptions: vec![sub],
        }
    }

    /// Synchronizes cached stateful module card entities with registered top-level
    /// modules so retained widgets (`SliderState`, `InputState`, `PivotSlider`,
    /// `StepperDial`) survive across renders and drop cleanly on disconnect.
    fn sync_module_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets: Vec<(String, ModuleType)> = self
            .state
            .read(cx)
            .registry()
            .entries()
            .iter()
            .filter(|e| !e.has_parent() && e.module_type != ModuleType::Lidar)
            .map(|e| (e.id.clone(), e.module_type.clone()))
            .collect();

        let live_ids: HashSet<&str> = targets.iter().map(|(id, _)| id.as_str()).collect();
        self.module_views
            .retain(|id, _| live_ids.contains(id.as_str()));

        for (id, kind) in targets {
            let needs_insert = match self.module_views.get(&id) {
                None => true,
                Some(existing) => !matches!(
                    (existing, &kind),
                    (StatefulModuleView::Led(_), ModuleType::Led)
                        | (StatefulModuleView::Servo(_), ModuleType::Servo)
                        | (StatefulModuleView::Imu(_), ModuleType::Imu)
                        | (StatefulModuleView::Rangefinder(_), ModuleType::Rangefinder)
                        | (StatefulModuleView::Rfid(_), ModuleType::Rfid)
                        | (StatefulModuleView::Stepper(_), ModuleType::StepperMotor)
                ),
            };
            if !needs_insert {
                continue;
            }
            let view = match kind {
                ModuleType::Led => {
                    Some(StatefulModuleView::Led(cx.new(|cx| {
                        LedCard::new(self.state.clone(), id.clone(), window, cx)
                    })))
                }
                ModuleType::Servo => {
                    Some(StatefulModuleView::Servo(cx.new(|cx| {
                        ServoCard::new(self.state.clone(), id.clone(), window, cx)
                    })))
                }
                ModuleType::Imu => Some(StatefulModuleView::Imu(
                    cx.new(|cx| ImuCard::new(self.state.clone(), id.clone(), cx)),
                )),
                ModuleType::Rangefinder => {
                    Some(StatefulModuleView::Rangefinder(cx.new(|cx| {
                        RangefinderCard::new(self.state.clone(), id.clone(), window, cx)
                    })))
                }
                ModuleType::Rfid => {
                    Some(StatefulModuleView::Rfid(cx.new(|cx| {
                        RfidCard::new(self.state.clone(), id.clone(), window, cx)
                    })))
                }
                ModuleType::StepperMotor => {
                    Some(StatefulModuleView::Stepper(cx.new(|cx| {
                        StepperCard::new(self.state.clone(), id.clone(), window, cx)
                    })))
                }
                _ => None,
            };
            if let Some(v) = view {
                self.module_views.insert(id, v);
            }
        }
    }
}

impl Render for DashboardPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_module_views(window, cx);

        let theme = cx.theme();
        let s = self.state.read(cx);
        let status = s.status();
        let connected = status == ConnectionStatus::Connected;
        let is_simulated = s.is_simulated();
        let active_transport = s.active_transport();
        let system_info = s.system_info().cloned();
        let duplicate_lookups = s.registry().duplicate_lookups().to_vec();
        let auth_summary = s.auth_summary();
        let paired_devices = s.paired_devices().to_vec();
        let cmd_error = s.command_error().map(str::to_string);

        let top_level_entries: Vec<_> = s
            .registry()
            .entries()
            .iter()
            .filter(|e| !e.has_parent() && e.module_type != ModuleType::Lidar)
            .cloned()
            .collect();
        let has_lidar = s.registry().first_lidar().is_some();

        let header_badge: AnyElement = match status {
            ConnectionStatus::Connected if is_simulated => Tag::info()
                .outline()
                .child("Simulated ESP32")
                .into_any_element(),
            ConnectionStatus::Connected => Tag::success()
                .outline()
                .child(format!(
                    "Connected · {}",
                    s.active_target().unwrap_or("ESP32")
                ))
                .into_any_element(),
            ConnectionStatus::Listening => Tag::warning()
                .outline()
                .child(format!(
                    "Listening · {}",
                    s.active_target().unwrap_or("Wi-Fi")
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
                        state_for_pair.update(cx, |st, cx| st.pair_device(cx));
                    }),
                    on_clear_key: Rc::new(move |_, cx| {
                        state_for_clear.update(cx, |st, cx| st.clear_device_key(cx));
                    }),
                    on_forget_device: Rc::new(move |id, _, cx| {
                        state_for_forget.update(cx, |st, cx| st.forget_device_key(id, cx));
                    }),
                },
                cx,
            )
        });

        let modules_body: AnyElement = if top_level_entries.is_empty() {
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
                .children(top_level_entries.iter().filter_map(|entry| {
                    let element: Option<AnyElement> = match &entry.state {
                        ModuleState::Button(btn) => {
                            Some(render_button_card(entry, btn, cx).into_any_element())
                        }
                        ModuleState::RemoteReceiver(rem) => {
                            Some(render_remote_receiver_card(entry, rem, cx).into_any_element())
                        }
                        _ => self.module_views.get(&entry.id).map(|view| match view {
                            StatefulModuleView::Led(e) => e.clone().into_any_element(),
                            StatefulModuleView::Servo(e) => e.clone().into_any_element(),
                            StatefulModuleView::Imu(e) => e.clone().into_any_element(),
                            StatefulModuleView::Rangefinder(e) => e.clone().into_any_element(),
                            StatefulModuleView::Rfid(e) => e.clone().into_any_element(),
                            StatefulModuleView::Stepper(e) => e.clone().into_any_element(),
                        }),
                    };
                    element.map(|el| div().flex_1().min_w(px(330.0)).max_w(px(520.0)).child(el))
                }))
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
                                            .child(format!("{}", top_level_entries.len())),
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
