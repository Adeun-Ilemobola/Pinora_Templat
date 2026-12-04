//! Native GPU-accelerated 181×181 LiDAR angular range heatmap viewport (`LidarViewport`).
//!
//! Renders via a single GPUI `canvas` with horizontal run compression, axis
//! crosshairs, 40-band cyan→violet range legend, hover readout, click-to-move,
//! 2-corner ROI selection (`Escape` cancel), zoom (`1×..4×`), Shift/middle-drag
//! pan, `Reset view`, and keyboard cell navigation.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, Context, Corners, Edges, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point as GpuiPoint, Render, Role,
    ScrollEvent, StatefulInteractiveElement as _, Styled, TestSupportExt as _, Window, canvas,
    component::{
        ActiveTheme as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div, fill, hsla, px, quad,
};
use pinora_protocol::Point;

use crate::lidar::geometry::{
    GAP_BETWEEN_COLORS_MM, GRID_WIDTH, GridCoord, MAX_ANGLE, MAX_RANGE_MM, MAX_ZOOM, MIN_ZOOM,
    RANGE_BUCKET_COUNT, RangeGrid, Roi, ViewportTransform, grid_to_pivot, index_to_grid,
    normalize_roi, pivot_to_grid, point_to_index, range_bucket_hsl,
};

#[derive(Debug, Clone, PartialEq)]
pub enum LidarViewportEvent {
    /// Emitted when clicking/pressing Enter outside ROI mode.
    MoveTarget(Point),
    /// Emitted when the first ROI corner is placed so the page marks its draft dirty.
    RoiSelectionStarted,
    /// Emitted when the second ROI corner completes a normalized ROI.
    RoiSelected(Roi),
}

fn bucket_to_hsla(bucket: usize) -> Hsla {
    let (h, s, l) = range_bucket_hsl(bucket);
    hsla(h, s, l, 1.0)
}

/// Interactive GPUI `canvas` widget rendering the 181×181 angular range heatmap.
pub struct LidarViewport {
    grid: Rc<RefCell<RangeGrid>>,
    last_grid_revision: u64,
    roi: Option<Roi>,
    roi_mode: bool,
    roi_anchor: Option<Point>,
    target: Option<Point>,
    disabled: bool,
    hovered_index: Option<usize>,
    keyboard_cell: GridCoord,
    transform: ViewportTransform,
    pan_drag_last: Option<GpuiPoint<Pixels>>,
    canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    focus_handle: FocusHandle,
}

impl EventEmitter<LidarViewportEvent> for LidarViewport {}

/// Snapshot synchronized from [`crate::pages::lidar::LidarPage`] into [`LidarViewport`].
pub struct LidarViewportProps {
    pub roi: Option<Roi>,
    pub roi_mode: bool,
    pub target: Option<Point>,
    pub disabled: bool,
}

impl LidarViewport {
    pub fn new(grid: Rc<RefCell<RangeGrid>>, cx: &mut Context<Self>) -> Self {
        Self {
            grid,
            last_grid_revision: u64::MAX,
            roi: None,
            roi_mode: false,
            roi_anchor: None,
            target: None,
            disabled: false,
            hovered_index: None,
            keyboard_cell: GridCoord { x: 90, y: 90 },
            transform: ViewportTransform::default(),
            pan_drag_last: None,
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn sync_data(&mut self, props: LidarViewportProps, cx: &mut Context<Self>) {
        let mut changed = false;
        let (grid_rev, is_empty) = self
            .grid
            .try_borrow()
            .map(|g| (g.revision(), g.populated_count() == 0))
            .unwrap_or((self.last_grid_revision, true));

        if self.last_grid_revision != grid_rev {
            self.last_grid_revision = grid_rev;
            if is_empty {
                self.hovered_index = None;
            }
            changed = true;
        }
        if self.roi != props.roi {
            self.roi = props.roi;
            changed = true;
        }
        if self.roi_mode != props.roi_mode {
            self.roi_mode = props.roi_mode;
            if !props.roi_mode {
                self.roi_anchor = None;
            }
            changed = true;
        }
        if self.target != props.target {
            self.target = props.target;
            changed = true;
        }
        if self.disabled != props.disabled {
            self.disabled = props.disabled;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    pub fn zoom(&self) -> f32 {
        self.transform.zoom
    }

    pub fn populated_count(&self) -> usize {
        self.grid
            .try_borrow()
            .map(|g| g.populated_count())
            .unwrap_or(0)
    }

    pub fn run_count(&self) -> usize {
        self.grid.try_borrow().map(|g| g.runs().len()).unwrap_or(0)
    }

    fn pointer_cell(&self, pos: GpuiPoint<Pixels>) -> Option<GridCoord> {
        let bounds = self.canvas_bounds.get();
        let w: f32 = bounds.size.width.into();
        let h: f32 = bounds.size.height.into();
        if w <= 2.0 || h <= 2.0 {
            return None;
        }
        let rel_x = f32::from(pos.x) - f32::from(bounds.origin.x);
        let rel_y = f32::from(pos.y) - f32::from(bounds.origin.y);
        Some(self.transform.pointer_to_grid(rel_x, rel_y, w, h))
    }

    fn select_cell(&mut self, grid: GridCoord, cx: &mut Context<Self>) {
        let pivot = grid_to_pivot(grid);
        self.keyboard_cell = grid;
        if self.roi_mode {
            if let Some(anchor) = self.roi_anchor.take() {
                let normalized = normalize_roi(&anchor, &pivot);
                cx.emit(LidarViewportEvent::RoiSelected(normalized));
            } else {
                self.roi_anchor = Some(pivot);
                cx.emit(LidarViewportEvent::RoiSelectionStarted);
            }
            cx.notify();
        } else if !self.disabled {
            cx.emit(LidarViewportEvent::MoveTarget(pivot));
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if event.button == MouseButton::Middle
            || (event.button == MouseButton::Left && event.modifiers.shift)
        {
            if self.transform.zoom > 1.0 {
                self.pan_drag_last = Some(event.position);
            }
            return;
        }
        if event.button == MouseButton::Left
            && let Some(cell) = self.pointer_cell(event.position)
        {
            self.hovered_index = point_to_index(cell);
            self.select_cell(cell, cx);
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(prev) = self.pan_drag_last {
            if !event.dragging() {
                self.pan_drag_last = None;
                return;
            }
            let bounds = self.canvas_bounds.get();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            if w > 1.0 && h > 1.0 {
                let du = (f32::from(event.position.x) - f32::from(prev.x)) / w;
                let dv = (f32::from(event.position.y) - f32::from(prev.y)) / h;
                self.transform.pan_by(du, dv);
                self.pan_drag_last = Some(event.position);
                cx.notify();
            }
            return;
        }

        let next = self.pointer_cell(event.position).and_then(point_to_index);
        if next != self.hovered_index {
            self.hovered_index = next;
            cx.notify();
        }
    }

    fn on_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.pan_drag_last = None;
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let delta_y: f32 = match event.delta {
            gpui_kit::ScrollDelta::Lines(pt) => pt.y,
            gpui_kit::ScrollDelta::Pixels(pt) => f32::from(pt.y) / 30.0,
        };
        if delta_y.abs() < 0.01 {
            return;
        }
        let bounds = self.canvas_bounds.get();
        let w: f32 = bounds.size.width.into();
        let h: f32 = bounds.size.height.into();
        let (au, av) = if w > 1.0 && h > 1.0 {
            (
                (f32::from(event.position.x) - f32::from(bounds.origin.x)) / w,
                (f32::from(event.position.y) - f32::from(bounds.origin.y)) / h,
            )
        } else {
            (0.5, 0.5)
        };
        let factor = if delta_y > 0.0 { 1.25 } else { 0.8 };
        self.transform.zoom_at(self.transform.zoom * factor, au, av);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                if self.roi_anchor.take().is_some() {
                    cx.notify();
                }
            }
            "enter" | "space" => {
                self.select_cell(self.keyboard_cell, cx);
            }
            "left" | "right" | "up" | "down" => {
                let step = if event.keystroke.modifiers.shift {
                    10
                } else {
                    1
                };
                let (dx, dy) = match event.keystroke.key.as_str() {
                    "left" => (-step, 0),
                    "right" => (step, 0),
                    "up" => (0, -step),
                    "down" => (0, step),
                    _ => (0, 0),
                };
                let next = GridCoord {
                    x: (self.keyboard_cell.x + dx).clamp(0, MAX_ANGLE),
                    y: (self.keyboard_cell.y + dy).clamp(0, MAX_ANGLE),
                };
                self.keyboard_cell = next;
                self.hovered_index = point_to_index(next);
                cx.notify();
            }
            _ => {}
        }
    }
}

impl Focusable for LidarViewport {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for LidarViewport {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let map_width = (window.viewport_size().height * 0.54).max(px(260.0));
        let bounds_slot = Rc::clone(&self.canvas_bounds);
        let transform = self.transform;
        let grid_rc = Rc::clone(&self.grid);
        let hovered_cell = self.hovered_index.map(index_to_grid);
        let hovered_range = self
            .hovered_index
            .and_then(|idx| self.grid.try_borrow().ok().and_then(|g| g.get(idx)));

        let active_roi = if self.roi_mode {
            if let Some(anchor) = &self.roi_anchor {
                let end = hovered_cell
                    .map(grid_to_pivot)
                    .unwrap_or_else(|| anchor.clone());
                Some(normalize_roi(anchor, &end))
            } else {
                self.roi.clone()
            }
        } else {
            self.roi.clone()
        };
        let target = self.target.clone();

        let map_bg = theme.muted;
        let grid_line_color = theme.border.opacity(0.65);
        let axis_color = theme.muted_foreground.opacity(0.45);
        let roi_fill = theme.primary.opacity(0.32);
        let roi_border = theme.primary;
        let hover_color = theme.foreground;
        let target_color = theme.foreground;

        let instruction = if self.roi_mode {
            if self.roi_anchor.is_some() {
                "Select the second ROI corner · Escape cancels"
            } else {
                "Select the first ROI corner on the angular map"
            }
        } else if self.disabled {
            "Hover to inspect · Movement unavailable"
        } else {
            "Click to move · Scroll to zoom · Shift+drag to pan · Arrows + Enter"
        };

        let hover_readout = if let Some(cell) = hovered_cell {
            let pivot = grid_to_pivot(cell);
            let range_str = match hovered_range {
                Some(mm) => format!("{mm} mm"),
                None => "No data".into(),
            };
            format!(
                "Grid ({}°, {}°) · Pivot ({}°, {}°) · Range {range_str}",
                cell.x, cell.y, pivot.x, pivot.y
            )
        } else {
            "Hover a cell to inspect its grid angle, pivot angle, and measured range.".into()
        };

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
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child("Scan map · 181×181 angular range"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(instruction),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("lidar-zoom-out")
                                    .outline()
                                    .label("−")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let next = (this.transform.zoom - 0.5).max(MIN_ZOOM);
                                        this.transform.zoom_at(next, 0.5, 0.5);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .text_xs()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{:.1}×", self.transform.zoom)),
                            )
                            .child(
                                Button::new("lidar-zoom-in")
                                    .outline()
                                    .label("+")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let next = (this.transform.zoom + 0.5).min(MAX_ZOOM);
                                        this.transform.zoom_at(next, 0.5, 0.5);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("lidar-zoom-reset")
                                    .ghost()
                                    .label("Reset view")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.transform.reset();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("lidar-heatmap-canvas")
                    .role(Role::Group)
                    .aria_label("LiDAR angular scan map")
                    .test_support()
                    .track_focus(&self.focus_handle)
                    .tab_stop(true)
                    .w_full()
                    .max_w(map_width)
                    .mx_auto()
                    .aspect_ratio(1.0)
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .focus_visible(|style| style.border_color(theme.ring))
                    .bg(map_bg)
                    .overflow_hidden()
                    .cursor(gpui_kit::CursorStyle::Crosshair)
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_mouse_up))
                    .on_scroll(cx.listener(Self::on_scroll))
                    .on_key_down(cx.listener(Self::on_key_down))
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                bounds_slot.set(bounds);
                                bounds
                            },
                            move |bounds, _, window, _cx| {
                                let w: f32 = bounds.size.width.into();
                                let h: f32 = bounds.size.height.into();
                                if w <= 4.0 || h <= 4.0 {
                                    return;
                                }

                                // 1. Base backdrop
                                window.paint_quad(fill(bounds, map_bg));

                                // 2. Subtle 30° angular grid lines & center (0°, 0°) crosshair
                                for step in (30..=150).step_by(30) {
                                    let is_axis = step == 90;
                                    let line_color = if is_axis { axis_color } else { grid_line_color };
                                    let thickness = if is_axis { 1.5 } else { 1.0 };

                                    let (vx, _, _, _) =
                                        transform.project_rect(step as f32, 0.0, 1.0, 1.0, w, h);
                                    if vx >= 0.0 && vx <= w {
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                GpuiPoint {
                                                    x: bounds.origin.x + px(vx),
                                                    y: bounds.origin.y,
                                                },
                                                gpui_kit::Size {
                                                    width: px(thickness),
                                                    height: bounds.size.height,
                                                },
                                            ),
                                            line_color,
                                        ));
                                    }

                                    let (_, hy, _, _) =
                                        transform.project_rect(0.0, step as f32, 1.0, 1.0, w, h);
                                    if hy >= 0.0 && hy <= h {
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                GpuiPoint {
                                                    x: bounds.origin.x,
                                                    y: bounds.origin.y + px(hy),
                                                },
                                                gpui_kit::Size {
                                                    width: bounds.size.width,
                                                    height: px(thickness),
                                                },
                                            ),
                                            line_color,
                                        ));
                                    }
                                }

                                // 3. Measured range cells (horizontal run-compressed quads)
                                if let Ok(grid) = grid_rc.try_borrow() {
                                    for run in grid.runs() {
                                        let (rx, ry, rw, rh) = transform.project_rect(
                                            run.x_start as f32,
                                            run.y as f32,
                                            run.len as f32,
                                            1.0,
                                            w,
                                            h,
                                        );
                                        if rx + rw < 0.0 || ry + rh < 0.0 || rx > w || ry > h {
                                            continue;
                                        }
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                GpuiPoint {
                                                    x: bounds.origin.x + px(rx),
                                                    y: bounds.origin.y + px(ry),
                                                },
                                                gpui_kit::Size {
                                                    width: px(rw.max(1.5)),
                                                    height: px(rh.max(1.5)),
                                                },
                                            ),
                                            bucket_to_hsla(run.bucket as usize),
                                        ));
                                    }
                                }

                                // 4. Active / preview ROI overlay (precedence over measured range)
                                if let Some(ref roi) = active_roi {
                                    let g1 = pivot_to_grid(&roi.max);
                                    let g2 = pivot_to_grid(&roi.min);
                                    let min_gx = g1.x.min(g2.x).clamp(0, MAX_ANGLE) as f32;
                                    let max_gx = g1.x.max(g2.x).clamp(0, MAX_ANGLE) as f32;
                                    let min_gy = g1.y.min(g2.y).clamp(0, MAX_ANGLE) as f32;
                                    let max_gy = g1.y.max(g2.y).clamp(0, MAX_ANGLE) as f32;
                                    let (rx, ry, rw, rh) = transform.project_rect(
                                        min_gx,
                                        min_gy,
                                        max_gx - min_gx + 1.0,
                                        max_gy - min_gy + 1.0,
                                        w,
                                        h,
                                    );
                                    window.paint_quad(quad(
                                        Bounds::new(
                                            GpuiPoint {
                                                x: bounds.origin.x + px(rx),
                                                y: bounds.origin.y + px(ry),
                                            },
                                            gpui_kit::Size {
                                                width: px(rw.max(2.0)),
                                                height: px(rh.max(2.0)),
                                            },
                                        ),
                                        Corners::all(px(2.0)),
                                        roi_fill,
                                        Edges::all(px(1.5)),
                                        roi_border,
                                        gpui_kit::BorderStyle::Solid,
                                    ));
                                }

                                // 5. Hovered cell (highest precedence: hover > ROI > range > empty)
                                if let Some(cell) = hovered_cell {
                                    let (hx, hy, hw, hh) = transform.project_rect(
                                        cell.x as f32,
                                        cell.y as f32,
                                        1.0,
                                        1.0,
                                        w,
                                        h,
                                    );
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            GpuiPoint {
                                                x: bounds.origin.x + px(hx),
                                                y: bounds.origin.y + px(hy),
                                            },
                                            gpui_kit::Size {
                                                width: px(hw.max(3.0)),
                                                height: px(hh.max(3.0)),
                                            },
                                        ),
                                        hover_color,
                                    ));
                                }

                                // 6. Reported LiDAR target reticle
                                if let Some(ref tgt) = target
                                    && (-90..=90).contains(&tgt.x)
                                    && (-90..=90).contains(&tgt.y)
                                {
                                    let tg = pivot_to_grid(tgt);
                                    let (tx, ty, tw, th) = transform.project_rect(
                                        tg.x as f32,
                                        tg.y as f32,
                                        1.0,
                                        1.0,
                                        w,
                                        h,
                                    );
                                    window.paint_quad(quad(
                                        Bounds::new(
                                            GpuiPoint {
                                                x: bounds.origin.x + px(tx - 3.0),
                                                y: bounds.origin.y + px(ty - 3.0),
                                            },
                                            gpui_kit::Size {
                                                width: px(tw.max(4.0) + 6.0),
                                                height: px(th.max(4.0) + 6.0),
                                            },
                                        ),
                                        Corners::all(px(2.0)),
                                        gpui_kit::transparent_black(),
                                        Edges::all(px(2.0)),
                                        target_color,
                                        gpui_kit::BorderStyle::Solid,
                                    ));
                                }
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background.opacity(0.6))
                    .font_family(theme.mono_font_family.clone())
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(hover_readout),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .h(px(8.0))
                            .rounded_full()
                            .overflow_hidden()
                            .children((0..RANGE_BUCKET_COUNT).map(|bucket| {
                                div().flex_1().h_full().bg(bucket_to_hsla(bucket))
                            })),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Near · 0 mm")
                            .child(format!(
                                "{GAP_BETWEEN_COLORS_MM} mm bands ({GRID_WIDTH}×{GRID_WIDTH}) · ROI overrides range"
                            ))
                            .child(format!("Far · {MAX_RANGE_MM} mm")),
                    ),
            )
    }
}
