//! Dedicated LiDAR Spatial Workspace page (`LidarPage`).
//!
//! Resolves child modules by `parent_id == lidar.id` first (falling back to
//! `servo_x` / `servo_y` / `rangefinder` lookup names, completing `ISS-0045`),
//! renders `PartialLidarNotice` when children are incomplete, hosts both the
//! native 2D GPU [`LidarViewport`] (Heatmap + 2D ROI selection) and native 3D
//! GPU [`PointMapViewport`] backed by one shared [`RangeGrid`], provides the
//! dedicated **Clear Scan** control, ROI & scan-step controls, coalesced X/Y
//! child servo [`PivotSlider`]s, and child rangefinder telemetry.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Render,
    Role, StatefulInteractiveElement as _, Styled, Subscription, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputEvent, InputState},
        switch::Switch,
        tag::Tag,
        v_flex,
    },
    div, px,
};
use pinora_protocol::{IncomingCommand, LidarCommandPayload, ModuleCommand, Point, ScanState};

use crate::components::pivot_slider::{PivotGeometry, PivotSlider, PivotSliderEvent};
use crate::lidar::LidarVisualizationMode;
use crate::lidar::geometry::{RangeGrid, Roi, normalize_roi, valid_roi, valid_scan_step};
use crate::lidar::point_map_viewport::PointMapViewport;
use crate::lidar::viewport::{LidarViewport, LidarViewportEvent, LidarViewportProps};
use crate::modules::{Module, ModuleHandler};
use crate::pages::page_header;
use crate::state::commands::AppCommand;
use crate::state::{AppState, ConnectionStatus};

fn parse_i32_strict(raw: &str) -> Option<i32> {
    raw.trim().parse::<i32>().ok()
}

fn scan_state_label(state: ScanState) -> &'static str {
    match state {
        ScanState::Idol => "Idle",
        ScanState::Scanning => "Scanning",
        ScanState::StopScan => "Stopped",
    }
}

pub struct LidarPage {
    state: Entity<AppState>,
    modules: Entity<ModuleHandler>,
    shared_grid: Rc<RefCell<RangeGrid>>,
    viz_mode: LidarVisualizationMode,
    viewport: Entity<LidarViewport>,
    point_map: Entity<PointMapViewport>,
    servo_x_slider: Entity<PivotSlider>,
    servo_y_slider: Entity<PivotSlider>,
    min_x_input: Entity<InputState>,
    min_y_input: Entity<InputState>,
    max_x_input: Entity<InputState>,
    max_y_input: Entity<InputState>,
    step_input: Entity<InputState>,
    roi_mode: bool,
    roi_dirty: bool,
    last_reported_roi: Option<Roi>,
    active_lidar_id: Option<String>,
    servo_x_id: Option<String>,
    servo_y_id: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl LidarPage {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shared_grid = Rc::new(RefCell::new(RangeGrid::default()));
        let viewport_grid = Rc::clone(&shared_grid);
        let viewport = cx.new(|cx| LidarViewport::new(viewport_grid, cx));
        let point_map = cx.new(PointMapViewport::new);
        let servo_x_slider = cx.new(|cx| {
            PivotSlider::new(
                "lidar-servo-x-slider",
                "X pivot",
                PivotGeometry::new(-90, 90, 0, 1),
                0,
                cx,
            )
        });
        let servo_y_slider = cx.new(|cx| {
            PivotSlider::new(
                "lidar-servo-y-slider",
                "Y pivot",
                PivotGeometry::new(-90, 90, 0, 1),
                0,
                cx,
            )
        });

        let min_x_input = cx.new(|cx| InputState::new(window, cx).default_value("-45"));
        let min_y_input = cx.new(|cx| InputState::new(window, cx).default_value("-30"));
        let max_x_input = cx.new(|cx| InputState::new(window, cx).default_value("45"));
        let max_y_input = cx.new(|cx| InputState::new(window, cx).default_value("30"));
        let step_input = cx.new(|cx| InputState::new(window, cx).default_value("5"));

        let modules = state.read(cx).modules().clone();
        let mut subs = Vec::new();
        subs.push(cx.observe(&state, |_, _, cx| cx.notify()));
        subs.push(cx.observe(&modules, |_, _, cx| cx.notify()));

        for input in [&min_x_input, &min_y_input, &max_x_input, &max_y_input] {
            subs.push(cx.subscribe(input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.roi_dirty = true;
                    cx.notify();
                }
            }));
        }
        subs.push(cx.subscribe(&step_input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        }));

        subs.push(cx.subscribe_in(
            &viewport,
            window,
            |this, _, event: &LidarViewportEvent, window, cx| match event {
                LidarViewportEvent::MoveTarget(p) => {
                    this.send_lidar(LidarCommandPayload::MovePos { p: p.clone() }, cx);
                }
                LidarViewportEvent::RoiSelectionStarted => {
                    this.roi_dirty = true;
                }
                LidarViewportEvent::RoiSelected(roi) => {
                    this.roi_dirty = true;
                    this.write_roi_inputs(roi, window, cx);
                    cx.notify();
                }
            },
        ));

        subs.push(
            cx.subscribe(&servo_x_slider, |this, _, event: &PivotSliderEvent, cx| {
                if let PivotSliderEvent::Commit(angle) = *event
                    && let Some(child_id) = this.servo_x_id.clone()
                {
                    this.send_lidar(
                        LidarCommandPayload::ChangeMotorAngle {
                            id: child_id,
                            step: angle,
                        },
                        cx,
                    );
                }
            }),
        );

        subs.push(
            cx.subscribe(&servo_y_slider, |this, _, event: &PivotSliderEvent, cx| {
                if let PivotSliderEvent::Commit(angle) = *event
                    && let Some(child_id) = this.servo_y_id.clone()
                {
                    this.send_lidar(
                        LidarCommandPayload::ChangeMotorAngle {
                            id: child_id,
                            step: angle,
                        },
                        cx,
                    );
                }
            }),
        );

        Self {
            state,
            modules,
            shared_grid,
            viz_mode: LidarVisualizationMode::Heatmap,
            viewport,
            point_map,
            servo_x_slider,
            servo_y_slider,
            min_x_input,
            min_y_input,
            max_x_input,
            max_y_input,
            step_input,
            roi_mode: false,
            roi_dirty: false,
            last_reported_roi: None,
            active_lidar_id: None,
            servo_x_id: None,
            servo_y_id: None,
            _subscriptions: subs,
        }
    }

    pub fn viz_mode(&self) -> LidarVisualizationMode {
        self.viz_mode
    }

    pub fn roi_mode(&self) -> bool {
        self.roi_mode
    }

    pub fn viewport(&self) -> &Entity<LidarViewport> {
        &self.viewport
    }

    pub fn point_map(&self) -> &Entity<PointMapViewport> {
        &self.point_map
    }

    /// Switches between 2D Heatmap and 3D Point Map while preserving scan data,
    /// ROI configuration, connection state, and 3D camera state.
    ///
    /// Entering `PointMap` automatically exits active 2D ROI editing without
    /// deleting the selected ROI.
    pub fn set_viz_mode(&mut self, mode: LidarVisualizationMode, cx: &mut Context<Self>) {
        let mut changed = false;
        if self.viz_mode != mode {
            self.viz_mode = mode;
            changed = true;
        }
        if mode == LidarVisualizationMode::PointMap && self.roi_mode {
            self.roi_mode = false;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// Enables or disables 2D ROI selection mode. Activating ROI selection from
    /// `PointMap` automatically transitions to `Heatmap` with ROI mode active,
    /// preserving scan measurements and 3D camera framing.
    pub fn set_roi_mode(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let mut changed = false;
        if self.roi_mode != enabled {
            self.roi_mode = enabled;
            changed = true;
        }
        if enabled && self.viz_mode != LidarVisualizationMode::Heatmap {
            self.viz_mode = LidarVisualizationMode::Heatmap;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    fn write_roi_inputs(&mut self, roi: &Roi, window: &mut Window, cx: &mut Context<Self>) {
        self.min_x_input
            .update(cx, |i, cx| i.set_value(roi.min.x.to_string(), window, cx));
        self.min_y_input
            .update(cx, |i, cx| i.set_value(roi.min.y.to_string(), window, cx));
        self.max_x_input
            .update(cx, |i, cx| i.set_value(roi.max.x.to_string(), window, cx));
        self.max_y_input
            .update(cx, |i, cx| i.set_value(roi.max.y.to_string(), window, cx));
    }

    fn current_draft_roi(&self, cx: &gpui_kit::App) -> Option<Roi> {
        let min_x = parse_i32_strict(&self.min_x_input.read(cx).value())?;
        let min_y = parse_i32_strict(&self.min_y_input.read(cx).value())?;
        let max_x = parse_i32_strict(&self.max_x_input.read(cx).value())?;
        let max_y = parse_i32_strict(&self.max_y_input.read(cx).value())?;
        let roi = Roi {
            min: Point { x: min_x, y: min_y },
            max: Point { x: max_x, y: max_y },
        };
        valid_roi(&roi).then_some(roi)
    }

    fn send_lidar(&self, payload: LidarCommandPayload, cx: &mut Context<Self>) {
        let Some(lidar_id) = self.active_lidar_id.clone() else {
            return;
        };
        self.state.update(cx, |s, cx| {
            s.dispatch(
                AppCommand::SendDeviceCommand(IncomingCommand {
                    id: lidar_id,
                    command: ModuleCommand::Lidar(payload),
                }),
                cx,
            );
        });
    }

    fn clear_scan(&self, cx: &mut Context<Self>) {
        let Some(module_id) = self.active_lidar_id.clone() else {
            return;
        };
        self.state.update(cx, |s, cx| {
            s.dispatch(AppCommand::ClearLidarScan { module_id }, cx);
        });
    }

    fn home_sensors(&self, cx: &mut Context<Self>) {
        self.send_lidar(
            LidarCommandPayload::MovePos {
                p: Point { x: 0, y: 0 },
            },
            cx,
        );
    }
}

impl Render for LidarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let s = self.state.read(cx);
        let status = s.status();
        let connected = status == ConnectionStatus::Connected;
        let is_simulated = s.is_simulated();
        let transport_label = s
            .active_transport()
            .map(|t| t.label())
            .unwrap_or("Disconnected");
        let eligibility = s.command_eligibility();
        let cmd_error = s.command_error().map(str::to_string);

        // 1. Locate LiDAR and resolve its child modules via parent_id first (with lookup fallback).
        let (lidar_id, lidar_name, lidar_state, sx_info, sy_info, rf_info) = {
            let modules = self.modules.read(cx);
            let Some(lidar) = modules.first_lidar() else {
                self.active_lidar_id = None;
                self.servo_x_id = None;
                self.servo_y_id = None;
                return v_flex()
                    .w_full()
                    .gap_6()
                    .child(page_header(
                        "Spatial workspace",
                        "LiDAR",
                        "Scan coverage, inspect range samples, and configure the region of interest.",
                        None,
                        cx,
                    ))
                    .child(
                        v_flex()
                            .w_full()
                            .items_center()
                            .justify_center()
                            .p_10()
                            .gap_3()
                            .rounded_xl()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.group_box)
                            .child(
                                div()
                                    .p_3()
                                    .rounded_full()
                                    .bg(theme.secondary)
                                    .child(
                                        Icon::new(IconName::Radar)
                                            .size(px(22.0))
                                            .text_color(theme.muted_foreground),
                                    ),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child("Ready for a new perspective"),
                            )
                            .child(
                                div()
                                    .max_w(px(500.0))
                                    .text_center()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child("No LiDAR has registered. Connect to a device with LiDAR enabled (or Simulated ESP32 Mode) to open the 181×181 scan workspace."),
                            ),
                    )
                    .into_any_element();
            };

            let children = modules.resolve_lidar_children(lidar.id());
            (
                lidar.id().to_string(),
                lidar.display_name().to_string(),
                lidar.state().clone(),
                children.servo_x.map(|m| {
                    (
                        m.id().to_string(),
                        m.display_name().to_string(),
                        m.state().angle,
                    )
                }),
                children.servo_y.map(|m| {
                    (
                        m.id().to_string(),
                        m.display_name().to_string(),
                        m.state().angle,
                    )
                }),
                children
                    .rangefinder
                    .map(|m| (m.state().is_ranging, m.state().range_mm)),
            )
        };

        // 2. PartialLidarNotice if any expected child is missing (`ISS-0007` & `ISS-0045`).
        let mut missing = Vec::new();
        if sx_info.is_none() {
            missing.push("servo_x (Servo)");
        }
        if sy_info.is_none() {
            missing.push("servo_y (Servo)");
        }
        if rf_info.is_none() {
            missing.push("rangefinder (Rangefinder)");
        }
        let (
            Some((servo_x_id, servo_x_name, sx_angle)),
            Some((servo_y_id, servo_y_name, sy_angle)),
            Some((rf_ranging, rf_mm)),
        ) = (sx_info, sy_info, rf_info)
        else {
            return v_flex()
                .w_full()
                .gap_6()
                .child(page_header(
                    "Spatial workspace",
                    "LiDAR",
                    "Scan coverage, inspect range samples, and configure the region of interest.",
                    None,
                    cx,
                ))
                .child(
                    v_flex()
                        .id("lidar-partial-notice")
                        .role(Role::Alert)
                        .test_support()
                        .aria_label("LiDAR registration incomplete")
                        .w_full()
                        .items_center()
                        .justify_center()
                        .p_10()
                        .gap_3()
                        .rounded_xl()
                        .border_1()
                        .border_color(theme.warning.opacity(0.6))
                        .bg(theme.group_box)
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .size(px(24.0))
                                .text_color(theme.warning),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(theme.foreground)
                                .child("LiDAR registration incomplete"),
                        )
                        .child(
                            div()
                                .max_w(px(560.0))
                                .text_center()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "LiDAR ({lidar_name}) is registered, but expected child modules are missing: {}. Reconnect or trigger rediscovery so all children register.",
                                    missing.join(", ")
                                )),
                        ),
                )
                .into_any_element();
        };

        self.active_lidar_id = Some(lidar_id);
        self.servo_x_id = Some(servo_x_id);
        self.servo_y_id = Some(servo_y_id);

        let reported_roi = normalize_roi(&lidar_state.roi_min, &lidar_state.roi_max);
        if !self.roi_dirty && self.last_reported_roi.as_ref() != Some(&reported_roi) {
            self.write_roi_inputs(&reported_roi, window, cx);
            self.last_reported_roi = Some(reported_roi.clone());
        }

        let scanning = lidar_state.scan_state == ScanState::Scanning;
        let disabled = !connected || !eligibility.allowed;
        let local_roi = self.current_draft_roi(cx);
        let step_val = parse_i32_strict(&self.step_input.read(cx).value());
        let can_start_scan = !disabled
            && !scanning
            && local_roi
                .as_ref()
                .zip(step_val)
                .is_some_and(|(r, st)| valid_scan_step(st, r));

        // Rebuild the single shared RangeGrid once per revision and synchronize BOTH
        // 2D Heatmap and 3D Point Map viewports unconditionally so mode switches and
        // Clear Scan never expose stale measurements in either mode.
        let needs_grid_rebuild = self
            .shared_grid
            .try_borrow()
            .map(|g| g.revision() != lidar_state.points_revision)
            .unwrap_or(false);
        if needs_grid_rebuild && let Ok(mut grid) = self.shared_grid.try_borrow_mut() {
            grid.rebuild(&lidar_state.points, lidar_state.points_revision);
        }

        let target_opt = lidar_state
            .target_reported
            .then(|| lidar_state.target.clone());
        self.viewport.update(cx, |vp, cx| {
            vp.sync_data(
                LidarViewportProps {
                    roi: local_roi.clone(),
                    roi_mode: self.roi_mode,
                    target: target_opt,
                    disabled: disabled || scanning,
                },
                cx,
            );
        });
        if let Ok(grid) = self.shared_grid.try_borrow() {
            self.point_map.update(cx, |pm, cx| {
                pm.sync_grid(&grid, local_roi.clone(), scanning, cx);
            });
        }

        self.servo_x_slider.update(cx, |sl, cx| {
            sl.set_disabled(disabled || scanning, cx);
            if let Some(a) = sx_angle {
                sl.sync_reported(a, cx);
            }
        });
        self.servo_y_slider.update(cx, |sl, cx| {
            sl.set_disabled(disabled || scanning, cx);
            if let Some(a) = sy_angle {
                sl.sync_reported(a, cx);
            }
        });

        let rf_summary = format!(
            "Sensor: {} · Last reading: {}",
            match rf_ranging {
                Some(true) => "Ranging",
                Some(false) => "Stopped",
                None => "Not reported",
            },
            rf_mm
                .map(|m| format!("{m} mm"))
                .unwrap_or_else(|| "Not reported".into())
        );

        let status_badge = if !connected {
            Tag::secondary()
                .outline()
                .child("Disconnected · Last reported readings")
                .into_any_element()
        } else if is_simulated {
            Tag::info()
                .outline()
                .child(format!("Simulated · {lidar_name}"))
                .into_any_element()
        } else {
            Tag::success()
                .outline()
                .child(format!("Live ({transport_label}) · {lidar_name}"))
                .into_any_element()
        };

        let reported_roi_for_reset = reported_roi.clone();
        let local_roi_for_send = local_roi.clone();
        let local_roi_for_scan = local_roi.clone();

        let is_heatmap = self.viz_mode == LidarVisualizationMode::Heatmap;
        let is_point_map = self.viz_mode == LidarVisualizationMode::PointMap;
        let active_viewport = if is_point_map {
            self.point_map.clone().into_any_element()
        } else {
            self.viewport.clone().into_any_element()
        };

        let theme = cx.theme();
        v_flex()
            .w_full()
            .gap_5()
            .child(page_header(
                "Spatial workspace",
                "LiDAR",
                "Inspect 2D angular range heatmaps and interactive 3D point maps from shared LiDAR scan data.",
                Some(status_badge),
                cx,
            ))
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_start()
                    .gap_4()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(460.0))
                            .gap_3()
                            // Visualization mode selector, ROI handoff, and dedicated Clear Scan toolbar
                            .child(
                                h_flex()
                                    .w_full()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_4()
                                    .py_2p5()
                                    .rounded_xl()
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.group_box)
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child({
                                                let btn = Button::new("lidar-mode-heatmap")
                                                    .icon(IconName::Grid3x3)
                                                    .label(LidarVisualizationMode::Heatmap.label());
                                                let btn = if is_heatmap {
                                                    btn.primary()
                                                } else {
                                                    btn.outline()
                                                };
                                                btn.on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_viz_mode(
                                                        LidarVisualizationMode::Heatmap,
                                                        cx,
                                                    );
                                                }))
                                            })
                                            .child({
                                                let btn = Button::new("lidar-mode-point-map")
                                                    .icon(IconName::Orbit)
                                                    .label(LidarVisualizationMode::PointMap.label());
                                                let btn = if is_point_map {
                                                    btn.primary()
                                                } else {
                                                    btn.outline()
                                                };
                                                btn.on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_viz_mode(
                                                        LidarVisualizationMode::PointMap,
                                                        cx,
                                                    );
                                                }))
                                            }),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child({
                                                let btn = Button::new("lidar-toolbar-roi")
                                                    .icon(IconName::Scan)
                                                    .label(if self.roi_mode {
                                                        "Editing ROI"
                                                    } else {
                                                        "Select ROI"
                                                    });
                                                let btn = if self.roi_mode {
                                                    btn.primary()
                                                } else {
                                                    btn.outline()
                                                };
                                                btn.on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_roi_mode(!this.roi_mode, cx);
                                                }))
                                            })
                                            .child(
                                                Button::new("lidar-clear-scan")
                                                    .outline()
                                                    .icon(IconName::Trash)
                                                    .label("Clear scan")
                                                    .disabled(scanning)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.clear_scan(cx);
                                                    })),
                                            ),
                                    ),
                            )
                            .child(active_viewport),
                    )
                    .child(
                        v_flex()
                            .w(px(360.0))
                            .min_w(px(320.0))
                            .gap_4()
                            // ROI configuration card
                            .child(
                                v_flex()
                                    .w_full()
                                    .p_5()
                                    .gap_3()
                                    .rounded_xl()
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.group_box)
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(theme.foreground)
                                            .child("ROI · pivot degrees"),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .gap_2()
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child("Min X"),
                                                    )
                                                    .child(Input::new(&self.min_x_input)),
                                            )
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child("Min Y"),
                                                    )
                                                    .child(Input::new(&self.min_y_input)),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .gap_2()
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child("Max X"),
                                                    )
                                                    .child(Input::new(&self.max_x_input)),
                                            )
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child("Max Y"),
                                                    )
                                                    .child(Input::new(&self.max_y_input)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if local_roi.is_some() {
                                                theme.muted_foreground
                                            } else {
                                                theme.danger
                                            })
                                            .child(if local_roi.is_some() {
                                                "−90° to +90° on both axes. Canvas selection and fields share one draft."
                                            } else {
                                                "Enter whole pivot angles (−90..90) with minimum ≤ maximum on each axis."
                                            }),
                                    ),
                            )
                            // Scan controls card
                            .child(
                                v_flex()
                                    .w_full()
                                    .p_5()
                                    .gap_3()
                                    .rounded_xl()
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.group_box)
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_semibold()
                                                    .text_color(theme.foreground)
                                                    .child("Scan controls"),
                                            )
                                            .child(
                                                Tag::secondary()
                                                    .outline()
                                                    .child(scan_state_label(lidar_state.scan_state)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(theme.mono_font_family.clone())
                                            .text_color(theme.muted_foreground)
                                            .child(format!(
                                                "{:.1} s · {} samples",
                                                lidar_state.scan_time,
                                                lidar_state.points.len()
                                            )),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                v_flex()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(theme.foreground)
                                                            .child("ROI selection mode"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child(if self.roi_mode {
                                                                "Click two corners on map"
                                                            } else {
                                                                "Click map to move target"
                                                            }),
                                                    ),
                                            )
                                            .child(
                                                Switch::new("lidar-roi-mode-switch")
                                                    .checked(self.roi_mode)
                                                    .on_change(cx.listener(|this, checked, _, cx| {
                                                        this.set_roi_mode(*checked, cx);
                                                    })),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .gap_2()
                                            .child(
                                                Button::new("lidar-send-roi")
                                                    .primary()
                                                    .flex_1()
                                                    .label("Send ROI")
                                                    .disabled(
                                                        disabled || scanning || local_roi.is_none(),
                                                    )
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(ref roi) = local_roi_for_send {
                                                            this.send_lidar(
                                                                LidarCommandPayload::Roi {
                                                                    min: roi.min.clone(),
                                                                    max: roi.max.clone(),
                                                                },
                                                                cx,
                                                            );
                                                        }
                                                    })),
                                            )
                                            .child(
                                                Button::new("lidar-use-reported-roi")
                                                    .outline()
                                                    .flex_1()
                                                    .label("Use reported")
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.roi_dirty = false;
                                                            this.write_roi_inputs(
                                                                &reported_roi_for_reset,
                                                                window,
                                                                cx,
                                                            );
                                                            this.last_reported_roi = Some(
                                                                reported_roi_for_reset.clone(),
                                                            );
                                                            cx.notify();
                                                        },
                                                    )),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .child("Scan step · degrees (must divide ROI spans)"),
                                            )
                                            .child(Input::new(&self.step_input)),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .gap_2()
                                            .child(
                                                Button::new("lidar-start-scan")
                                                    .primary()
                                                    .flex_1()
                                                    .icon(IconName::Play)
                                                    .label("Start scan")
                                                    .disabled(!can_start_scan)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let (Some(roi), Some(step)) = (
                                                            local_roi_for_scan.as_ref(),
                                                            parse_i32_strict(
                                                                &this.step_input.read(cx).value(),
                                                            ),
                                                        ) && valid_scan_step(step, roi)
                                                        {
                                                            // FIFO queue guarantees strict Roi -> SetStep -> StartScan order
                                                            this.send_lidar(
                                                                LidarCommandPayload::Roi {
                                                                    min: roi.min.clone(),
                                                                    max: roi.max.clone(),
                                                                },
                                                                cx,
                                                            );
                                                            this.send_lidar(
                                                                LidarCommandPayload::SetStep {
                                                                    step: step as u32,
                                                                },
                                                                cx,
                                                            );
                                                            this.send_lidar(
                                                                LidarCommandPayload::StartScan {},
                                                                cx,
                                                            );
                                                        }
                                                    })),
                                            )
                                            .child(
                                                Button::new("lidar-stop-scan")
                                                    .outline()
                                                    .flex_1()
                                                    .icon(IconName::Square)
                                                    .label("Stop scan")
                                                    .disabled(disabled)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.send_lidar(
                                                            LidarCommandPayload::StopScan {},
                                                            cx,
                                                        );
                                                    })),
                                            ),
                                    )
                                    .child(
                                        Button::new("lidar-home-sensors")
                                            .outline()
                                            .w_full()
                                            .icon(IconName::House)
                                            .label("Home sensors (0°, 0°)")
                                            .disabled(disabled || scanning)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.home_sensors(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(rf_summary),
                                    )
                                    .children(eligibility.reason.map(|reason| {
                                        div().text_xs().text_color(theme.warning).child(reason)
                                    }))
                                    .children(cmd_error.map(|err| {
                                        div().text_xs().text_color(theme.danger).child(err)
                                    })),
                            ),
                    ),
            )
            // Child motor pivot controls card
            .child(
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
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child("Motor angles · child servos"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{servo_x_name} / {servo_y_name}")),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .gap_6()
                            .child(div().flex_1().min_w(px(260.0)).child(self.servo_x_slider.clone()))
                            .child(div().flex_1().min_w(px(260.0)).child(self.servo_y_slider.clone())),
                    ),
            )
            .into_any_element()
    }
}
