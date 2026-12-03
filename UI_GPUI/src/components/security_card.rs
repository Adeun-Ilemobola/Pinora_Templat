//! Device authentication status, USB serial pairing / key-clearing controls, and
//! paired-device summary card (`ISS-0045` & `REQ-C010`).

use std::rc::Rc;

use gpui_kit::{
    App, IntoElement, ParentElement, Styled, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        tag::Tag,
        v_flex,
    },
    div, px,
};

use crate::settings::TransportKind;
use crate::state::auth::{AuthSummary, AuthTone};

pub type ActionCallback = Rc<dyn Fn(&mut Window, &mut App)>;
pub type DeviceIdCallback = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct SecurityCardCallbacks {
    pub on_pair: ActionCallback,
    pub on_clear_key: ActionCallback,
    pub on_forget_device: DeviceIdCallback,
}

/// Renders the Device Security card when connected (including USB pairing controls)
/// and paired-device management list.
pub fn render_device_security_card(
    summary: &AuthSummary,
    active_transport: Option<TransportKind>,
    paired_devices: &[String],
    error: Option<&str>,
    callbacks: SecurityCardCallbacks,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let over_usb = active_transport == Some(TransportKind::Serial);

    let (icon, tone_color, badge) = match summary.tone {
        AuthTone::Ok => (
            IconName::ShieldCheck,
            theme.success,
            Tag::success().outline().child(summary.title.clone()),
        ),
        AuthTone::Info => (
            IconName::Shield,
            theme.info,
            Tag::info().outline().child(summary.title.clone()),
        ),
        AuthTone::Warning => (
            IconName::ShieldAlert,
            theme.warning,
            Tag::warning().outline().child(summary.title.clone()),
        ),
        AuthTone::Error => (
            IconName::ShieldAlert,
            theme.danger,
            Tag::danger().outline().child(summary.title.clone()),
        ),
    };

    let on_pair = callbacks.on_pair;
    let on_clear = callbacks.on_clear_key;
    let on_forget = callbacks.on_forget_device;

    v_flex()
        .w_full()
        .p_5()
        .gap_4()
        .rounded_xl()
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(icon).size(px(16.0)).text_color(tone_color))
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(theme.foreground)
                                .child("Device security"),
                        ),
                )
                .child(badge),
        )
        .child(
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(summary.detail.clone()),
        )
        .children(over_usb.then(|| {
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("security-pair-device")
                        .primary()
                        .icon(IconName::Key)
                        .label("Pair this device")
                        .on_click(move |_, window, cx| on_pair(window, cx)),
                )
                .child(
                    Button::new("security-clear-key")
                        .outline()
                        .label("Clear device key")
                        .on_click(move |_, window, cx| on_clear(window, cx)),
                )
        }))
        .children(error.map(|err| {
            div()
                .text_xs()
                .text_color(theme.danger)
                .child(err.to_string())
        }))
        .children((!paired_devices.is_empty()).then(|| {
            v_flex()
                .w_full()
                .pt_3()
                .gap_2()
                .border_t_1()
                .border_color(theme.border.opacity(0.6))
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "Paired devices on this desktop ({})",
                            paired_devices.len()
                        )),
                )
                .children(paired_devices.iter().map(|device_id| {
                    let id_clone = device_id.clone();
                    let cb = Rc::clone(&on_forget);
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background.opacity(0.5))
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(IconName::Lock)
                                        .size(px(13.0))
                                        .text_color(theme.muted_foreground),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.foreground)
                                        .child(device_id.clone()),
                                ),
                        )
                        .child(
                            Button::new(format!("forget-device-{device_id}"))
                                .ghost()
                                .label("Forget")
                                .on_click(move |_, window, cx| cb(id_clone.clone(), window, cx)),
                        )
                }))
        }))
}
