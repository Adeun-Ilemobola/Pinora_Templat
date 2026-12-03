//! Settings & Appearance page: live multi-theme controls, color palette picker,
//! sidebar preference, and default transport configuration.

use gpui_kit::{
    App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement, Role,
    StatefulInteractiveElement as _, Styled, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        switch::Switch,
        tag::Tag,
        v_flex,
    },
    div, px,
};

use crate::{
    pages::page_header,
    settings::{AppSettings, SUPPORTED_BAUD_RATES, TransportKind},
    theme::{AppearanceMode, ColorPalette, PinoraThemeState},
};

/// Callback invoked when a Settings control mutates a preference.
pub type SettingCallback<T> = std::rc::Rc<dyn Fn(T, &mut Window, &mut App)>;

/// Callbacks supplied by [`crate::app::AppShell`] so Settings stays stateless and
/// delegates mutations to the authoritative settings owner.
pub struct SettingsCallbacks {
    pub on_appearance: SettingCallback<AppearanceMode>,
    pub on_palette: SettingCallback<ColorPalette>,
    pub on_sidebar_collapsed: SettingCallback<bool>,
    pub on_default_transport: SettingCallback<TransportKind>,
    pub on_default_baud: SettingCallback<u32>,
    pub on_simulation_toggle: SettingCallback<bool>,
    pub on_forget_device: SettingCallback<String>,
}

pub fn render_settings_page(
    settings: &AppSettings,
    settings_path: Option<&std::path::Path>,
    save_error: Option<&str>,
    paired_devices: &[String],
    callbacks: SettingsCallbacks,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let theme_state = PinoraThemeState::global(cx);
    let resolved_mode = theme_state.resolved_mode;

    let on_appearance = callbacks.on_appearance;
    let on_palette = callbacks.on_palette;
    let on_sidebar = callbacks.on_sidebar_collapsed;
    let on_transport = callbacks.on_default_transport;
    let on_baud = callbacks.on_default_baud;
    let on_sim = callbacks.on_simulation_toggle;
    let on_forget = callbacks.on_forget_device;

    v_flex()
        .w_full()
        .gap_6()
        .child(page_header(
            "Preferences",
            "Settings",
            "Configure visual appearance, color palettes, workspace chrome, and default device connection preferences.",
            Some(
                Tag::secondary()
                    .child(format!(
                        "{} · {}",
                        settings.palette.label(),
                        if resolved_mode.is_dark() {
                            "Dark"
                        } else {
                            "Light"
                        }
                    ))
                    .into_any_element(),
            ),
            cx,
        ))
        .children(save_error.map(|err| {
            div()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(theme.danger)
                .bg(theme.danger.opacity(0.12))
                .text_sm()
                .text_color(theme.danger)
                .child(format!("Could not save settings: {err}"))
        }))
        // Appearance Mode section
        .child(
            v_flex()
                .w_full()
                .p_5()
                .gap_4()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Sun).size(px(16.0)).text_color(theme.primary))
                                .child(div().text_base().font_semibold().child("Appearance Mode")),
                        )
                        .child(
                            div()
                                .id("settings-active-mode")
                                .role(Role::Status)
                                .test_support()
                                .aria_label(format!(
                                    "{}:{}",
                                    settings.appearance.id(),
                                    settings.palette.id()
                                ))
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "Effective mode: {}",
                                    if resolved_mode.is_dark() {
                                        "Dark"
                                    } else {
                                        "Light"
                                    }
                                )),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Choose Light, Dark, or System to track your Windows desktop theme automatically without restarting."),
                )
                .child(
                    h_flex().gap_2().flex_wrap().children(
                        AppearanceMode::ALL.into_iter().map(|mode| {
                            let selected = settings.appearance == mode;
                            let cb = on_appearance.clone();
                            let icon = match mode {
                                AppearanceMode::System => IconName::Monitor,
                                AppearanceMode::Light => IconName::Sun,
                                AppearanceMode::Dark => IconName::Moon,
                            };
                            let button = Button::new(format!("appearance-{}", mode.id()))
                                .icon(icon)
                                .label(mode.label())
                                .on_click(move |_: &ClickEvent, window, cx| {
                                    cb(mode, window, cx);
                                });
                            if selected {
                                button.primary()
                            } else {
                                button.outline()
                            }
                        }),
                    ),
                ),
        )
        // Color Palettes section
        .child(
            v_flex()
                .w_full()
                .p_5()
                .gap_4()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(IconName::Palette).size(px(16.0)).text_color(theme.primary))
                        .child(div().text_base().font_semibold().child("Color Palette")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Pinora Sage preserves the original studio palette. Status colors (success, warning, danger) stay calibrated independently across all palettes."),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .children(ColorPalette::ALL.into_iter().map(|palette| {
                            let selected = settings.palette == palette;
                            let preview = palette.tokens(resolved_mode);
                            let cb = on_palette.clone();

                            v_flex()
                                .id(format!("palette-{}", palette.id()))
                                .role(Role::Button)
                                .test_support()
                                .aria_label(palette.label())
                                .w(px(260.0))
                                .p_4()
                                .gap_3()
                                .rounded_lg()
                                .border_1()
                                .border_color(if selected {
                                    theme.primary
                                } else {
                                    theme.border
                                })
                                .bg(if selected {
                                    theme.primary.opacity(0.08)
                                } else {
                                    theme.background
                                })
                                .cursor_pointer()
                                .on_click(move |_: &ClickEvent, window, cx| {
                                    cb(palette, window, cx);
                                })
                                .child(
                                    h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(theme.foreground)
                                                .child(palette.label()),
                                        )
                                        .children(selected.then(|| {
                                            Tag::primary().child("Active")
                                        })),
                                )
                                // Palette color swatch strip
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .child(swatch_dot(preview.background, theme.border))
                                        .child(swatch_dot(preview.surface, theme.border))
                                        .child(swatch_dot(preview.primary, theme.border))
                                        .child(swatch_dot(preview.secondary, theme.border))
                                        .child(swatch_dot(preview.charts[0], theme.border))
                                        .child(swatch_dot(preview.charts[1], theme.border)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(palette.description()),
                                )
                        })),
                ),
        )
        // Workspace & Transport Defaults section
        .child(
            v_flex()
                .w_full()
                .p_5()
                .gap_4()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(IconName::SlidersHorizontal)
                                .size(px(16.0))
                                .text_color(theme.primary),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .child("Workspace & Transport Defaults"),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(div().text_sm().font_medium().child("Compact Icon Sidebar"))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Collapse the navigation rail to icons (shortcut: Ctrl+B)."),
                                ),
                        )
                        .child(
                            Switch::new("setting-sidebar-collapsed")
                                .checked(settings.sidebar_collapsed)
                                .accessibility_label("Compact Icon Sidebar")
                                .on_change(move |checked, window, cx| {
                                    on_sidebar(*checked, window, cx);
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(div().text_sm().font_medium().child("Enable Simulated Device Option"))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Expose the clearly badged offline ESP32 simulator in the Transport card for hardware-free testing."),
                                ),
                        )
                        .child(
                            Switch::new("setting-simulation-mode")
                                .checked(settings.enable_simulation_mode)
                                .accessibility_label("Enable Simulated Device Option")
                                .on_change(move |checked, window, cx| {
                                    on_sim(*checked, window, cx);
                                }),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .child("Preferred Default Transport"),
                        )
                        .child(h_flex().gap_2().flex_wrap().children(
                            [
                                TransportKind::Bluetooth,
                                TransportKind::Serial,
                                TransportKind::Wifi,
                            ]
                            .into_iter()
                            .map(|kind| {
                                let selected = settings.default_transport == kind;
                                let cb = on_transport.clone();
                                let btn = Button::new(format!("default-transport-{kind:?}"))
                                    .label(kind.label())
                                    .on_click(move |_: &ClickEvent, window, cx| {
                                        cb(kind, window, cx);
                                    });
                                if selected {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                }
                            }),
                        )),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(div().text_sm().font_medium().child("Default USB Serial Baud Rate"))
                        .child(h_flex().gap_2().flex_wrap().children(
                            SUPPORTED_BAUD_RATES.into_iter().map(|rate| {
                                let selected = settings.default_baud_rate == rate;
                                let cb = on_baud.clone();
                                let btn = Button::new(format!("default-baud-{rate}"))
                                    .label(format!("{rate}"))
                                    .on_click(move |_: &ClickEvent, window, cx| {
                                        cb(rate, window, cx);
                                    });
                                if selected {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                }
                            }),
                        )),
                )
                .child(
                    div()
                        .pt_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(match settings_path {
                            Some(path) => format!("Persisted locally at {}", path.display()),
                            None => "Running in memory-only settings mode.".to_string(),
                        }),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .p_5()
                .gap_4()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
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
                                    Icon::new(IconName::Shield)
                                        .size(px(16.0))
                                        .text_color(theme.primary),
                                )
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .child("Paired Devices & Local Keys"),
                                ),
                        )
                        .child(
                            Tag::secondary()
                                .outline()
                                .child(format!("{} paired", paired_devices.len())),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Paired HMAC keys are kept locally on disk and never displayed. Connect an ESP32 over USB Serial on the Dashboard to pair or clear its key."),
                )
                .child(if paired_devices.is_empty() {
                    div()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background.opacity(0.5))
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("No paired ESP32 devices stored on this desktop.")
                        .into_any_element()
                } else {
                    v_flex()
                        .w_full()
                        .gap_2()
                        .children(paired_devices.iter().map(|device_id| {
                            let id_clone = device_id.clone();
                            let cb = on_forget.clone();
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
                                            Icon::new(IconName::Key)
                                                .size(px(14.0))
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
                                    Button::new(format!("settings-forget-{device_id}"))
                                        .outline()
                                        .label("Forget key")
                                        .on_click(move |_: &ClickEvent, window, cx| {
                                            cb(id_clone.clone(), window, cx);
                                        }),
                                )
                        }))
                        .into_any_element()
                }),
        )
}

fn swatch_dot(fill: gpui_kit::Hsla, border: gpui_kit::Hsla) -> impl IntoElement {
    div()
        .size(px(18.0))
        .rounded_full()
        .border_1()
        .border_color(border)
        .bg(fill)
}
