//! Root desktop shell composing GPUI Kit's collapsible [`Sidebar`], header bar,
//! scrollable route content area, and [`StatusBar`].

use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, TestSupportExt as _, Window,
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
    div,
    prelude::FluentBuilder as _,
    px,
};

use std::sync::Arc;

use crate::{
    APP_VERSION,
    app::{CycleAppearance, GoDashboard, GoLidar, GoLogs, GoSettings, Route, ToggleSidebar},
    modules::ModuleHandler,
    pages::{
        dashboard::DashboardPage,
        lidar::LidarPage,
        logs::LogsPage,
        settings::{SettingsCallbacks, render_settings_page},
    },
    services::Service,
    services::device_keys::DeviceKeys,
    settings::{AppSettings, SettingsStore, TransportKind},
    state::{AppState, ConnectionStatus, auth::AuthTone},
    theme::{AppearanceMode, ColorPalette, PinoraThemeState, apply_theme},
};

/// Persistent desktop shell composing navigation, themes, shared [`AppState`],
/// the central communication [`Service`], and the [`ModuleHandler`].
pub struct AppShell {
    active_route: Route,
    state: Entity<AppState>,
    service: Arc<Service>,
    modules: Entity<ModuleHandler>,
    dashboard: Entity<DashboardPage>,
    lidar: Entity<LidarPage>,
    logs: Entity<LogsPage>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl AppShell {
    /// Convenience constructor used by headless tests with an isolated settings
    /// store and empty in-memory key store.
    pub fn new(settings: SettingsStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| AppState::new(settings, DeviceKeys::default(), cx));
        Self::with_state(state, window, cx)
    }

    pub fn with_state(
        state: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (appearance, palette, service, modules) = {
            let s = state.read(cx);
            (
                s.settings().appearance,
                s.settings().palette,
                Arc::clone(s.service()),
                s.modules().clone(),
            )
        };
        apply_theme(appearance, palette, Some(window), cx);

        let dashboard = cx.new(|cx| DashboardPage::new(state.clone(), window, cx));
        let lidar = cx.new(|cx| LidarPage::new(state.clone(), window, cx));
        let logs = cx.new(|cx| LogsPage::new(state.clone(), window, cx));
        let focus_handle = cx.focus_handle();
        let appearance_sub = window.observe_window_appearance(|window, cx| {
            let current = PinoraThemeState::global(cx);
            if current.appearance == AppearanceMode::System {
                apply_theme(current.appearance, current.palette, Some(window), cx);
            }
        });
        let state_sub = cx.observe(&state, |_, _, cx| cx.notify());
        let modules_sub = cx.observe(&modules, |_, _, cx| cx.notify());

        Self {
            active_route: Route::Dashboard,
            state,
            service,
            modules,
            dashboard,
            lidar,
            logs,
            focus_handle,
            _subscriptions: vec![appearance_sub, state_sub, modules_sub],
        }
    }

    pub fn state(&self) -> &Entity<AppState> {
        &self.state
    }

    /// Central communication [`Service`] managing desktop ↔ ESP32 transports.
    pub fn service(&self) -> &Arc<Service> {
        &self.service
    }

    /// Dedicated [`ModuleHandler`] owning all registered desktop hardware modules.
    pub fn modules(&self) -> &Entity<ModuleHandler> {
        &self.modules
    }

    /// Persistent LiDAR spatial workspace page entity.
    pub fn lidar_page(&self) -> &Entity<LidarPage> {
        &self.lidar
    }

    pub fn active_route(&self) -> Route {
        self.active_route
    }

    pub fn settings<'a>(&self, cx: &'a App) -> &'a AppSettings {
        self.state.read(cx).settings()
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
        let palette = self.state.read(cx).settings().palette;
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
        let appearance = self.state.read(cx).settings().appearance;
        apply_theme(appearance, palette, Some(window), cx);
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let next = !self.state.read(cx).settings().sidebar_collapsed;
        self.set_sidebar_collapsed(next, cx);
    }

    pub fn set_sidebar_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.mutate_settings(cx, |s| s.sidebar_collapsed = collapsed);
        cx.notify();
    }

    pub fn cycle_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = match self.state.read(cx).settings().appearance {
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

    fn mutate_settings(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut AppSettings)) {
        self.state.update(cx, |state, cx| {
            state.update_settings(edit, cx);
        });
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let state = self.state.read(cx);
        let collapsed = state.settings().sidebar_collapsed;
        let active = self.active_route;
        let conn_status = state.status();
        let active_transport = state.active_transport();
        let is_simulated = state.is_simulated();
        let auth_summary = state.auth_summary();
        let module_count = self.modules.read(cx).len();

        let status_dot_color = match conn_status {
            ConnectionStatus::Connected => {
                if is_simulated {
                    theme.info
                } else {
                    theme.success
                }
            }
            ConnectionStatus::Listening | ConnectionStatus::Connecting => theme.warning,
            ConnectionStatus::Error => theme.danger,
            ConnectionStatus::Disconnected => theme.muted_foreground,
        };
        let status_heading = match (conn_status, active_transport) {
            (ConnectionStatus::Connected, Some(TransportKind::Simulated)) => "Connected".into(),
            (ConnectionStatus::Connected, Some(kind)) => format!("Connected · {}", kind.label()),
            (ConnectionStatus::Listening, Some(kind)) => format!("Listening · {}", kind.label()),
            (ConnectionStatus::Connecting, Some(kind)) => {
                format!("Connecting · {}", kind.label())
            }
            _ => conn_status.label().to_string(),
        };
        let status_subtitle = if conn_status == ConnectionStatus::Connected {
            format!("{} · {module_count} module(s)", auth_summary.title)
        } else if let Some(err) = state.status_error() {
            err.to_string()
        } else {
            "Your hardware. One workspace.".to_string()
        };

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
                .id("sidebar-connection-status")
                .test_support()
                .w_full()
                .p_3()
                .gap_1()
                .rounded_lg()
                .border_1()
                .border_color(theme.sidebar_border)
                .bg(theme.group_box)
                .child(
                    h_flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(div().size(px(7.0)).rounded_full().bg(status_dot_color))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(theme.foreground)
                                        .child(status_heading),
                                ),
                        )
                        .children(is_simulated.then(|| Tag::info().outline().child("Simulated"))),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(status_subtitle),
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
            .when(!collapsed, |sidebar| sidebar.footer(footer))
            .child(SidebarGroup::new("Workspace").child(workspace_menu))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let theme_state = PinoraThemeState::global(cx);
        let collapsed = self.state.read(cx).settings().sidebar_collapsed;
        let appearance_icon = match theme_state.appearance {
            AppearanceMode::System => IconName::Monitor,
            AppearanceMode::Light => IconName::Sun,
            AppearanceMode::Dark => IconName::Moon,
        };
        let appearance_label = match theme_state.appearance {
            AppearanceMode::System if theme_state.resolved_mode.is_dark() => "System · Dark",
            AppearanceMode::System => "System · Light",
            mode => mode.label(),
        };

        h_flex()
            .w_full()
            .min_h(px(56.0))
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .py_2()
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
            Route::Dashboard => self.dashboard.clone().into_any_element(),
            Route::Lidar => self.lidar.clone().into_any_element(),
            Route::Logs => self.logs.clone().into_any_element(),
            Route::Settings => {
                let entity = cx.entity().downgrade();
                let e1 = entity.clone();
                let e2 = entity.clone();
                let e3 = entity.clone();
                let e4 = entity.clone();
                let e5 = entity.clone();
                let e6 = entity.clone();
                let state_for_forget = self.state.clone();

                let state = self.state.read(cx);
                let settings_snapshot = state.settings().clone();
                let settings_path = state.settings_path().map(std::path::Path::to_path_buf);
                let settings_error = state.settings_error().map(str::to_string);
                let paired_devices = state.paired_devices().to_vec();

                render_settings_page(
                    &settings_snapshot,
                    settings_path.as_deref(),
                    settings_error.as_deref(),
                    &paired_devices,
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
                        on_simulation_toggle: std::rc::Rc::new(
                            move |enabled: bool, _window, cx| {
                                let _ = e6.update(cx, |this, cx| {
                                    this.mutate_settings(cx, |s| {
                                        s.enable_simulation_mode = enabled
                                    });
                                    cx.notify();
                                });
                            },
                        ),
                        on_forget_device: std::rc::Rc::new(
                            move |device_id: String, _window, cx| {
                                state_for_forget.update(cx, |st, cx| {
                                    st.forget_device_key(device_id, cx);
                                });
                            },
                        ),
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
        let state = self.state.read(cx);
        let sidebar_state = if state.settings().sidebar_collapsed {
            "collapsed"
        } else {
            "expanded"
        };
        let conn_status = state.status();
        let auth_summary = state.auth_summary();
        let is_simulated = state.is_simulated();
        let status_summary: SharedString = format!(
            "route:{}|sidebar:{}|appearance:{}|palette:{}",
            self.active_route.id(),
            sidebar_state,
            theme_state.appearance.id(),
            theme_state.palette.id(),
        )
        .into();

        let dot_color = match conn_status {
            ConnectionStatus::Connected => match auth_summary.tone {
                AuthTone::Ok => theme.success,
                AuthTone::Info => {
                    if is_simulated {
                        theme.info
                    } else {
                        theme.success
                    }
                }
                AuthTone::Warning => theme.warning,
                AuthTone::Error => theme.danger,
            },
            ConnectionStatus::Listening | ConnectionStatus::Connecting => theme.warning,
            ConnectionStatus::Error => theme.danger,
            ConnectionStatus::Disconnected => theme.muted_foreground,
        };

        let left_text = match conn_status {
            ConnectionStatus::Connected => {
                let target = state.active_target().unwrap_or("Device");
                format!("Connected ({target}) · {}", auth_summary.title)
            }
            ConnectionStatus::Listening => {
                let bind = state.active_target().unwrap_or("0.0.0.0");
                format!("Listening on {bind}")
            }
            ConnectionStatus::Connecting => {
                let target = state.active_target().unwrap_or("device");
                format!("Connecting to {target}…")
            }
            ConnectionStatus::Error => state
                .status_error()
                .map(str::to_string)
                .unwrap_or_else(|| "Connection error".into()),
            ConnectionStatus::Disconnected => format!(
                "Disconnected · Default: {}",
                state.settings().default_transport.label()
            ),
        };

        StatusBar::new()
            .left(
                h_flex()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(7.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(dot_color),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(left_text),
                    )
                    .children(is_simulated.then(|| Tag::info().outline().child("Simulated"))),
            )
            .child(
                div()
                    .id("shell-status-summary")
                    .role(Role::Status)
                    .test_support()
                    .aria_label(status_summary)
                    .min_w_0()
                    .truncate()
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
                        "v{APP_VERSION} · Protocol v{}",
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
                            .id(format!("route-content-{}", self.active_route.id()))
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
