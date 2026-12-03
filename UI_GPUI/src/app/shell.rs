//! Root desktop shell composing GPUI Kit's collapsible [`Sidebar`], header bar,
//! scrollable route content area, and [`StatusBar`].

use gpui_kit::{
    App, ClickEvent, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement, Render, Role, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Collapsible as _, Icon, Side, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        sidebar::{
            Sidebar, SidebarCollapsible, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu,
            SidebarMenuItem, SidebarToggleButton,
        },
        status_bar::StatusBar,
        tag::Tag,
        v_flex,
    },
    div, px,
};

use crate::{
    APP_VERSION,
    app::{CycleAppearance, GoDashboard, GoLidar, GoLogs, GoSettings, Route, ToggleSidebar},
    pages::{
        page_header,
        settings::{SettingsCallbacks, render_settings_page},
        workspace_placeholder_card,
    },
    settings::{AppSettings, SettingsStore, TransportKind},
    theme::{AppearanceMode, ColorPalette, PinoraThemeState, apply_theme},
};

/// Persistent desktop shell owning active navigation route, persisted settings,
/// OS appearance synchronization, and top-level keyboard shortcuts.
pub struct AppShell {
    active_route: Route,
    settings: SettingsStore,
    settings_error: Option<String>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl AppShell {
    pub fn new(settings: SettingsStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let appearance = settings.data().appearance;
        let palette = settings.data().palette;
        apply_theme(appearance, palette, Some(window), cx);

        let focus_handle = cx.focus_handle();
        let appearance_sub = window.observe_window_appearance(|window, cx| {
            let current = PinoraThemeState::global(cx);
            if current.appearance == AppearanceMode::System {
                apply_theme(current.appearance, current.palette, Some(window), cx);
            }
        });

        Self {
            active_route: Route::Dashboard,
            settings,
            settings_error: None,
            focus_handle,
            _subscriptions: vec![appearance_sub],
        }
    }

    pub fn active_route(&self) -> Route {
        self.active_route
    }

    pub fn settings(&self) -> &AppSettings {
        self.settings.data()
    }

    pub fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        if self.active_route != route {
            self.active_route = route;
            cx.notify();
        }
    }

    pub fn set_appearance(
        &mut self,
        appearance: AppearanceMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mutate_settings(cx, |s| s.appearance = appearance);
        let palette = self.settings.data().palette;
        apply_theme(appearance, palette, Some(window), cx);
        cx.notify();
    }

    pub fn set_palette(
        &mut self,
        palette: ColorPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mutate_settings(cx, |s| s.palette = palette);
        let appearance = self.settings.data().appearance;
        apply_theme(appearance, palette, Some(window), cx);
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let next = !self.settings.data().sidebar_collapsed;
        self.set_sidebar_collapsed(next, cx);
    }

    pub fn set_sidebar_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.mutate_settings(cx, |s| s.sidebar_collapsed = collapsed);
        cx.notify();
    }

    pub fn cycle_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = match self.settings.data().appearance {
            AppearanceMode::System => {
                if cx.theme().is_dark() {
                    AppearanceMode::Light
                } else {
                    AppearanceMode::Dark
                }
            }
            AppearanceMode::Light => AppearanceMode::Dark,
            AppearanceMode::Dark => AppearanceMode::System,
        };
        self.set_appearance(next, window, cx);
    }

    fn mutate_settings(&mut self, _cx: &mut Context<Self>, edit: impl FnOnce(&mut AppSettings)) {
        match self.settings.update(edit) {
            Ok(()) => self.settings_error = None,
            Err(error) => self.settings_error = Some(error),
        }
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let collapsed = self.settings.data().sidebar_collapsed;
        let active = self.active_route;

        let nav_click = |route: Route, cx: &Context<Self>| {
            let entity = cx.entity().downgrade();
            move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                let _ = entity.update(cx, |this, cx| {
                    this.navigate(route, cx);
                });
            }
        };

        let header = SidebarHeader::new().collapsed(collapsed).p_3().child(
            h_flex()
                .w_full()
                .items_center()
                .gap_2p5()
                .cursor_pointer()
                .on_mouse_down(
                    gpui_kit::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.navigate(Route::Dashboard, cx);
                    }),
                )
                .child(
                    Icon::new(IconName::CircuitBoard)
                        .size(px(22.0))
                        .text_color(theme.foreground),
                )
                .children((!collapsed).then(|| {
                    v_flex()
                        .gap_0()
                        .child(
                            h_flex()
                                .items_baseline()
                                .child(
                                    div()
                                        .text_lg()
                                        .font_semibold()
                                        .text_color(theme.foreground)
                                        .child("Pinora"),
                                )
                                .child(
                                    div()
                                        .text_lg()
                                        .font_semibold()
                                        .text_color(theme.primary)
                                        .child("."),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Device workspace"),
                        )
                })),
        );

        let footer = SidebarFooter::new().collapsed(collapsed).p_3().child(
            v_flex()
                .w_full()
                .p_3()
                .gap_1()
                .rounded_lg()
                .border_1()
                .border_color(theme.sidebar_border)
                .bg(theme.group_box)
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(7.0))
                                .rounded_full()
                                .bg(theme.muted_foreground),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(theme.foreground)
                                .child("Disconnected"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Your hardware. One workspace."),
                ),
        );

        let workspace_menu = SidebarMenu::new().children([
            SidebarMenuItem::new("Dashboard")
                .icon(IconName::LayoutDashboard)
                .active(active == Route::Dashboard)
                .accessibility_label("Navigate to Dashboard")
                .on_click(nav_click(Route::Dashboard, cx)),
            SidebarMenuItem::new("Logs")
                .icon(IconName::Terminal)
                .active(active == Route::Logs)
                .accessibility_label("Navigate to Logs")
                .on_click(nav_click(Route::Logs, cx)),
            SidebarMenuItem::new("LiDAR")
                .icon(IconName::Radar)
                .active(active == Route::Lidar)
                .accessibility_label("Navigate to LiDAR")
                .on_click(nav_click(Route::Lidar, cx)),
            SidebarMenuItem::new("Settings")
                .icon(IconName::Settings)
                .active(active == Route::Settings)
                .accessibility_label("Navigate to Settings")
                .on_click(nav_click(Route::Settings, cx)),
        ]);

        Sidebar::new("pinora-sidebar")
            .side(Side::Left)
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(collapsed)
            .header(header)
            .footer(footer)
            .child(SidebarGroup::new("Workspace").child(workspace_menu))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let theme_state = PinoraThemeState::global(cx);
        let collapsed = self.settings.data().sidebar_collapsed;
        let appearance_icon = match theme_state.appearance {
            AppearanceMode::System => IconName::Monitor,
            AppearanceMode::Light => IconName::Sun,
            AppearanceMode::Dark => IconName::Moon,
        };
        let appearance_label = format!(
            "{} ({})",
            theme_state.appearance.label(),
            if theme_state.resolved_mode.is_dark() {
                "Dark"
            } else {
                "Light"
            }
        );

        h_flex()
            .w_full()
            .h(px(56.0))
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .px_5()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.title_bar)
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        SidebarToggleButton::new()
                            .side(Side::Left)
                            .collapsed(collapsed)
                            .accessibility_label("Toggle navigation sidebar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sidebar(cx);
                            })),
                    )
                    .child(div().w(px(1.0)).h(px(16.0)).bg(theme.border))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Workspace"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground.opacity(0.6))
                            .child("/"),
                    )
                    .child(
                        div()
                            .id("active-route-breadcrumb")
                            .role(Role::Status)
                            .test_support()
                            .aria_label(self.active_route.breadcrumb())
                            .text_sm()
                            .font_medium()
                            .text_color(theme.foreground)
                            .child(self.active_route.breadcrumb()),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("header-palette-shortcut")
                            .ghost()
                            .icon(IconName::Palette)
                            .label(theme_state.palette.label())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(Route::Settings, cx);
                            })),
                    )
                    .child(
                        Button::new("header-theme-cycle")
                            .outline()
                            .icon(appearance_icon)
                            .label(appearance_label)
                            .accessibility_label("Cycle appearance mode")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.cycle_appearance(window, cx);
                            })),
                    ),
            )
    }

    fn render_active_page(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        match self.active_route {
            Route::Dashboard => v_flex()
                .w_full()
                .gap_6()
                .child(page_header(
                    "Control center",
                    "Dashboard",
                    "A clear view of your hardware. Connect, monitor, and control.",
                    Some(
                        Tag::secondary()
                            .outline()
                            .child("No device connected")
                            .into_any_element(),
                    ),
                    cx,
                ))
                .child(workspace_placeholder_card(
                    IconName::Cable,
                    "Your workspace starts here",
                    "Transport controls (Bluetooth SPP, Wi-Fi TCP, USB Serial), ESP32 statistics, Device security, and all 8 module cards connect in Phases 3–4.",
                    "CANOPY Phase 2 Shell Preview · Live transports land in Phase 3–4",
                    cx,
                ))
                .into_any_element(),
            Route::Lidar => v_flex()
                .w_full()
                .gap_6()
                .child(page_header(
                    "Spatial workspace",
                    "LiDAR",
                    "Scan coverage, inspect range samples, and configure the region of interest.",
                    None,
                    cx,
                ))
                .child(workspace_placeholder_card(
                    IconName::Radar,
                    "Ready for a new perspective",
                    "No LiDAR has registered. Native 181×181 angular range heatmap, ROI selection, and pan/tilt controls connect in Phase 5.",
                    "CANOPY Phase 2 Shell Preview · LiDAR viewport lands in Phase 5",
                    cx,
                ))
                .into_any_element(),
            Route::Logs => v_flex()
                .w_full()
                .gap_6()
                .child(page_header(
                    "Diagnostics",
                    "Logs",
                    "Registration, system messages, module activity, and raw device console output.",
                    None,
                    cx,
                ))
                .child(workspace_placeholder_card(
                    IconName::Terminal,
                    "No messages yet",
                    "Virtualized 5,000-entry protocol history, filters, JSON export, and Device Console tab connect in Phase 4.",
                    "CANOPY Phase 2 Shell Preview · Virtualized log engine lands in Phase 4",
                    cx,
                ))
                .into_any_element(),
            Route::Settings => {
                let entity = cx.entity().downgrade();
                let e1 = entity.clone();
                let e2 = entity.clone();
                let e3 = entity.clone();
                let e4 = entity.clone();
                let e5 = entity.clone();
                let e6 = entity;

                render_settings_page(
                    self.settings.data(),
                    self.settings.path(),
                    self.settings_error.as_deref(),
                    SettingsCallbacks {
                        on_appearance: std::rc::Rc::new(move |mode, window, cx| {
                            let _ = e1.update(cx, |this, cx| {
                                this.set_appearance(mode, window, cx);
                            });
                        }),
                        on_palette: std::rc::Rc::new(move |palette, window, cx| {
                            let _ = e2.update(cx, |this, cx| {
                                this.set_palette(palette, window, cx);
                            });
                        }),
                        on_sidebar_collapsed: std::rc::Rc::new(move |collapsed, _window, cx| {
                            let _ = e3.update(cx, |this, cx| {
                                this.set_sidebar_collapsed(collapsed, cx);
                            });
                        }),
                        on_default_transport: std::rc::Rc::new(
                            move |kind: TransportKind, _window, cx| {
                                let _ = e4.update(cx, |this, cx| {
                                    this.mutate_settings(cx, |s| s.default_transport = kind);
                                    cx.notify();
                                });
                            },
                        ),
                        on_default_baud: std::rc::Rc::new(move |rate: u32, _window, cx| {
                            let _ = e5.update(cx, |this, cx| {
                                this.mutate_settings(cx, |s| s.default_baud_rate = rate);
                                cx.notify();
                            });
                        }),
                        on_simulation_toggle: std::rc::Rc::new(move |enabled: bool, _window, cx| {
                            let _ = e6.update(cx, |this, cx| {
                                this.mutate_settings(cx, |s| s.enable_simulation_mode = enabled);
                                cx.notify();
                            });
                        }),
                    },
                    cx,
                )
                .into_any_element()
            }
        }
    }

    fn render_status_bar(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let theme_state = PinoraThemeState::global(cx);
        let sidebar_state = if self.settings.data().sidebar_collapsed {
            "collapsed"
        } else {
            "expanded"
        };
        let status_summary: SharedString = format!(
            "route:{}|sidebar:{}|appearance:{}|palette:{}",
            self.active_route.id(),
            sidebar_state,
            theme_state.appearance.id(),
            theme_state.palette.id(),
        )
        .into();

        StatusBar::new()
            .left(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(7.0))
                            .rounded_full()
                            .bg(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format!(
                                "Disconnected · Default: {}",
                                self.settings.data().default_transport.label()
                            )),
                    ),
            )
            .child(
                div()
                    .id("shell-status-summary")
                    .role(Role::Status)
                    .test_support()
                    .aria_label(status_summary)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} · {}",
                        theme_state.palette.label(),
                        theme_state.appearance.label()
                    )),
            )
            .right(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "Pinora Studio v{APP_VERSION} · Protocol v{}",
                        pinora_protocol::PROTOCOL_VERSION
                    )),
            )
    }
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();

        h_flex()
            .id("pinora-app-shell")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &GoDashboard, _, cx| {
                this.navigate(Route::Dashboard, cx);
            }))
            .on_action(cx.listener(|this, _: &GoLidar, _, cx| {
                this.navigate(Route::Lidar, cx);
            }))
            .on_action(cx.listener(|this, _: &GoLogs, _, cx| {
                this.navigate(Route::Logs, cx);
            }))
            .on_action(cx.listener(|this, _: &GoSettings, _, cx| {
                this.navigate(Route::Settings, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|this, _: &CycleAppearance, window, cx| {
                this.cycle_appearance(window, cx);
            }))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.render_sidebar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.render_header(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_y_scrollbar()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(1600.0))
                                    .mx_auto()
                                    .p_6()
                                    .child(self.render_active_page(cx)),
                            ),
                    )
                    .child(self.render_status_bar(cx)),
            )
    }
}
