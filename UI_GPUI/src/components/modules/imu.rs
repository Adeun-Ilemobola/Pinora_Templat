//! IMU module card: mode badge, device-scaled 3-axis Acceleration & Gyroscope
//! tiles, and collapsible raw integer sensor counts.

use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        tag::Tag,
        v_flex,
    },
    div, px,
};
use pinora_protocol::{Axes, MpuDeviceMode, RawAxes};

use crate::components::module_card::{module_card, parent_controlled_banner};
use crate::state::AppState;
use crate::state::registry::ModuleState;

pub struct ImuCard {
    state: Entity<AppState>,
    module_id: String,
    raw_open: bool,
    _subscriptions: Vec<Subscription>,
}

impl ImuCard {
    pub fn new(state: Entity<AppState>, module_id: String, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            module_id,
            raw_open: false,
            _subscriptions: vec![sub],
        }
    }
}

fn render_axis_row(
    title: &'static str,
    axes: Option<Axes>,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    let theme = cx.theme();
    let values = [
        ("X", axes.map(|a| format!("{:.3}", a.x))),
        ("Y", axes.map(|a| format!("{:.3}", a.y))),
        ("Z", axes.map(|a| format!("{:.3}", a.z))),
    ];
    v_flex()
        .w_full()
        .gap_2()
        .child(
            h_flex()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Device-scaled"),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .children(values.into_iter().map(|(axis, val)| {
                    v_flex()
                        .flex_1()
                        .min_w(px(76.0))
                        .p_2p5()
                        .gap_1()
                        .rounded_lg()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background.opacity(0.55))
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme.primary)
                                .child(axis),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.foreground)
                                .child(val.unwrap_or_else(|| "—".into())),
                        )
                })),
        )
}

fn render_raw_line(
    title: &'static str,
    raw: Option<RawAxes>,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    let theme = cx.theme();
    let text = match raw {
        Some(r) => format!("X {}  ·  Y {}  ·  Z {}", r.x, r.y, r.z),
        None => "X —  ·  Y —  ·  Z —".into(),
    };
    v_flex()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(text),
        )
}

impl Render for ImuCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx);
        let Some(entry) = s.registry().get(&self.module_id) else {
            return div().into_any_element();
        };
        let ModuleState::Imu(imu) = &entry.state else {
            return div().into_any_element();
        };

        let lookup = entry.lookup_id.clone();
        let has_parent = entry.has_parent();
        let mode = imu.mode;
        let accel = imu.accel;
        let gyro = imu.gyro;
        let theme = cx.theme();

        let badge = match mode {
            Some(MpuDeviceMode::Collecting) => Tag::success()
                .outline()
                .child("Collecting")
                .into_any_element(),
            Some(MpuDeviceMode::Idle) => {
                Tag::secondary().outline().child("Idle").into_any_element()
            }
            Some(MpuDeviceMode::Off) => Tag::secondary().outline().child("Off").into_any_element(),
            None => Tag::secondary()
                .outline()
                .child("Not reported")
                .into_any_element(),
        };

        let body = v_flex()
            .w_full()
            .gap_4()
            .children(has_parent.then(|| parent_controlled_banner(&self.module_id, cx)))
            .child(render_axis_row("Acceleration", accel.map(|(_, a)| a), cx))
            .child(render_axis_row("Gyroscope", gyro.map(|(_, a)| a), cx))
            .child(
                v_flex()
                    .w_full()
                    .p_3()
                    .gap_2()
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
                                    .child("Raw sensor counts"),
                            )
                            .child(
                                Button::new(format!("imu-raw-toggle-{}", self.module_id))
                                    .ghost()
                                    .label(if self.raw_open { "Hide" } else { "Show" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.raw_open = !this.raw_open;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .children(self.raw_open.then(|| {
                        v_flex()
                            .gap_2()
                            .child(render_raw_line("Acceleration", accel.map(|(r, _)| r), cx))
                            .child(render_raw_line("Gyroscope", gyro.map(|(r, _)| r), cx))
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Reported vectors only. Orientation is not supplied by this device."),
            );

        module_card(
            IconName::Activity,
            "IMU",
            &lookup,
            &self.module_id,
            Some(badge),
            body,
            cx,
        )
        .into_any_element()
    }
}
