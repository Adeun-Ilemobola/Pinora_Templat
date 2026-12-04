//! Native GPU-accelerated 3D LiDAR Point Map viewport (`PointMapViewport`).
//!
//! Renders reconstructed spherical-to-Cartesian measurements from the shared
//! [`RangeGrid`] via a single GPUI `canvas` using `PathBuilder::stroke` for
//! 3D reference grid, X/Y/Z axes, and spherical ROI frustum overlays, plus
//! far-to-near depth-ordered rounded quads sharing the exact 40-band
//! cyan→violet range scale of [`crate::lidar::viewport::LidarViewport`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::{
    App, BorderStyle, Bounds, Context, Corners, CursorStyle, Edges, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, Pixels, Point as GpuiPoint, Render,
    Role, ScrollDelta, ScrollEvent, Size, StatefulInteractiveElement as _, Styled,
    TestSupportExt as _, Window,
    assets::IconName,
    canvas,
    component::{
        ActiveTheme as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div, fill, hsla, px, quad, transparent_black,
};

use crate::lidar::geometry::{
    GAP_BETWEEN_COLORS_MM, MAX_RANGE_MM, RANGE_BUCKET_COUNT, RangeGrid, Roi, range_bucket_hsl,
};
use crate::lidar::point_cloud::{
    CameraBasis, OrbitCamera, PointCloud, PointSizePreset, ProjectionScratch, Vec3,
    spherical_to_cartesian,
};

const ORBIT_SENSITIVITY_RAD_PER_PX: f32 = 0.0085;
const ROI_ARC_SEGMENTS: usize = 12;
const HOVER_PICK_RADIUS_PX: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    Orbit,
    Pan,
}

fn bucket_to_hsla(bucket: usize, alpha: f32) -> Hsla {
    let (h, s, l) = range_bucket_hsl(bucket);
    hsla(h, s, l, alpha)
}

/// Clips a 2D segment `(p0, p1)` against `[min_x..=max_x, min_y..=max_y]` using
/// Liang-Barsky so extreme near-plane projections never bloat path tessellation.
fn clip_segment_2d(
    p0: (f32, f32),
    p1: (f32, f32),
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) -> Option<((f32, f32), (f32, f32))> {
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;

    let checks = [
        (-dx, p0.0 - min_x),
        (dx, max_x - p0.0),
        (-dy, p0.1 - min_y),
        (dy, max_y - p0.1),
    ];

    for (p, q) in checks {
        if p.abs() < 1e-6 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }

    Some((
        (p0.0 + dx * t0, p0.1 + dy * t0),
        (p0.0 + dx * t1, p0.1 + dy * t1),
    ))
}

#[derive(Clone, Copy)]
struct CanvasProjection<'a> {
    basis: &'a CameraBasis,
    origin: GpuiPoint<Pixels>,
    w: f32,
    h: f32,
}

fn add_world_segment(
    builder: &mut PathBuilder,
    proj: CanvasProjection<'_>,
    a: Vec3,
    b: Vec3,
) -> bool {
    let Some((pa, pb)) = proj.basis.project_segment(a, b) else {
        return false;
    };
    let Some(((x0, y0), (x1, y1))) = clip_segment_2d(
        (pa.x, pa.y),
        (pb.x, pb.y),
        -2.0,
        -2.0,
        proj.w + 2.0,
        proj.h + 2.0,
    ) else {
        return false;
    };
    builder.move_to(GpuiPoint {
        x: proj.origin.x + px(x0),
        y: proj.origin.y + px(y0),
    });
    builder.line_to(GpuiPoint {
        x: proj.origin.x + px(x1),
        y: proj.origin.y + px(y1),
    });
    true
}

fn paint_world_axis(window: &mut Window, proj: CanvasProjection<'_>, end: Vec3, color: Hsla) {
    let mut builder = PathBuilder::stroke(px(2.0));
    if add_world_segment(&mut builder, proj, Vec3::ZERO, end)
        && let Ok(path) = builder.build()
    {
        window.paint_path(path, color);
    }

    if let Some(tip) = proj.basis.project(end)
        && tip.x >= 0.0
        && tip.x <= proj.w
        && tip.y >= 0.0
        && tip.y <= proj.h
    {
        let r = 3.0_f32;
        window.paint_quad(quad(
            Bounds::new(
                GpuiPoint {
                    x: proj.origin.x + px(tip.x - r),
                    y: proj.origin.y + px(tip.y - r),
                },
                Size {
                    width: px(r * 2.0),
                    height: px(r * 2.0),
                },
            ),
            Corners::all(px(r)),
            color,
            Edges::all(px(0.0)),
            transparent_black(),
            BorderStyle::Solid,
        ));
    }
}

fn paint_roi_frustum(
    window: &mut Window,
    proj: CanvasProjection<'_>,
    roi: &Roi,
    shell_radius_mm: u16,
    ray_color: Hsla,
    arc_color: Hsla,
) {
    let corners = [
        spherical_to_cartesian(roi.min.x, roi.min.y, shell_radius_mm),
        spherical_to_cartesian(roi.max.x, roi.min.y, shell_radius_mm),
        spherical_to_cartesian(roi.max.x, roi.max.y, shell_radius_mm),
        spherical_to_cartesian(roi.min.x, roi.max.y, shell_radius_mm),
    ];

    let mut rays = PathBuilder::stroke(px(1.25));
    let mut any_ray = false;
    for corner in corners {
        if add_world_segment(&mut rays, proj, Vec3::ZERO, corner) {
            any_ray = true;
        }
    }
    if any_ray && let Ok(path) = rays.build() {
        window.paint_path(path, ray_color);
    }

    let mut arcs = PathBuilder::stroke(px(1.75));
    let mut any_arc = false;

    let min_x = roi.min.x as f32;
    let max_x = roi.max.x as f32;
    let min_y = roi.min.y as f32;
    let max_y = roi.max.y as f32;
    let r = f32::from(shell_radius_mm) / 1000.0;

    let spherical_f32 = |px_deg: f32, py_deg: f32| -> Vec3 {
        let az = (-px_deg).to_radians();
        let el = py_deg.to_radians();
        let cos_el = el.cos();
        Vec3::new(r * cos_el * az.sin(), r * el.sin(), r * cos_el * az.cos())
    };

    let mut add_arc = |start_x: f32, start_y: f32, end_x: f32, end_y: f32| {
        let mut prev = spherical_f32(start_x, start_y);
        for step in 1..=ROI_ARC_SEGMENTS {
            let t = step as f32 / ROI_ARC_SEGMENTS as f32;
            let curr = spherical_f32(
                start_x + (end_x - start_x) * t,
                start_y + (end_y - start_y) * t,
            );
            if add_world_segment(&mut arcs, proj, prev, curr) {
                any_arc = true;
            }
            prev = curr;
        }
    };

    add_arc(min_x, min_y, max_x, min_y);
    add_arc(max_x, min_y, max_x, max_y);
    add_arc(max_x, max_y, min_x, max_y);
    add_arc(min_x, max_y, min_x, min_y);

    if any_arc && let Ok(path) = arcs.build() {
        window.paint_path(path, arc_color);
    }
}

/// Interactive native GPUI `canvas` widget rendering the 3D LiDAR Point Map.
pub struct PointMapViewport {
    cloud: Rc<RefCell<PointCloud>>,
    camera: OrbitCamera,
    point_size: PointSizePreset,
    show_roi: bool,
    roi: Option<Roi>,
    scanning: bool,
    hovered_point: Option<usize>,
    drag_mode: Option<DragMode>,
    drag_last: Option<GpuiPoint<Pixels>>,
    canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    scratch: Rc<RefCell<ProjectionScratch>>,
    focus_handle: FocusHandle,
}

impl PointMapViewport {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            cloud: Rc::new(RefCell::new(PointCloud::default())),
            camera: OrbitCamera::default(),
            point_size: PointSizePreset::default(),
            show_roi: true,
            roi: None,
            scanning: false,
            hovered_point: None,
            drag_mode: None,
            drag_last: None,
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            scratch: Rc::new(RefCell::new(ProjectionScratch::default())),
            focus_handle: cx.focus_handle(),
        }
    }

    /// Synchronizes the cached 3D [`PointCloud`] strictly from the shared
    /// [`RangeGrid`] owned by [`crate::pages::lidar::LidarPage`].
    pub fn sync_grid(
        &mut self,
        grid: &RangeGrid,
        roi: Option<Roi>,
        scanning: bool,
        cx: &mut Context<Self>,
    ) {
        let mut changed = false;

        let needs_rebuild = self
            .cloud
            .try_borrow()
            .map(|c| c.revision() != grid.revision())
            .unwrap_or(false);

        if needs_rebuild && let Ok(mut cloud) = self.cloud.try_borrow_mut() {
            cloud.rebuild_from_grid(grid);
            if cloud.is_empty() || self.hovered_point.is_some_and(|idx| idx >= cloud.len()) {
                self.hovered_point = None;
            }
            if cloud.is_empty()
                && let Ok(mut scratch) = self.scratch.try_borrow_mut()
            {
                scratch.clear();
            }
            changed = true;
        }

        if self.roi != roi {
            self.roi = roi;
            changed = true;
        }
        if self.scanning != scanning {
            self.scanning = scanning;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    pub fn point_count(&self) -> usize {
        self.cloud.try_borrow().map(|c| c.len()).unwrap_or(0)
    }

    pub fn camera(&self) -> OrbitCamera {
        self.camera
    }

    pub fn point_size(&self) -> PointSizePreset {
        self.point_size
    }

    pub fn show_roi(&self) -> bool {
        self.show_roi
    }

    pub fn hovered_point(&self) -> Option<usize> {
        self.hovered_point
    }

    pub fn cloud_memory_bytes(&self) -> usize {
        self.cloud
            .try_borrow()
            .map(|c| c.memory_bytes())
            .unwrap_or(0)
    }

    pub fn reset_camera(&mut self, cx: &mut Context<Self>) {
        self.camera.reset();
        cx.notify();
    }

    pub fn fit_to_data(&mut self, cx: &mut Context<Self>) {
        let bounds = self
            .cloud
            .try_borrow()
            .ok()
            .filter(|c| !c.is_empty())
            .map(|c| (c.stats().bounds_min, c.stats().bounds_max));

        if let Some((min_b, max_b)) = bounds {
            self.camera.fit_to_bounds(min_b, max_b);
        } else {
            self.camera.reset();
        }
        cx.notify();
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        let mode = match event.button {
            MouseButton::Right | MouseButton::Middle => Some(DragMode::Pan),
            MouseButton::Left if event.modifiers.shift => Some(DragMode::Pan),
            MouseButton::Left => Some(DragMode::Orbit),
            _ => None,
        };
        if let Some(drag) = mode {
            self.drag_mode = Some(drag);
            self.drag_last = Some(event.position);
            if self.hovered_point.take().is_some() {
                cx.notify();
            }
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let (Some(mode), Some(prev)) = (self.drag_mode, self.drag_last) {
            if !event.dragging() {
                self.drag_mode = None;
                self.drag_last = None;
                return;
            }
            let dx = f32::from(event.position.x) - f32::from(prev.x);
            let dy = f32::from(event.position.y) - f32::from(prev.y);
            self.drag_last = Some(event.position);

            match mode {
                DragMode::Orbit => {
                    self.camera.orbit(
                        -dx * ORBIT_SENSITIVITY_RAD_PER_PX,
                        dy * ORBIT_SENSITIVITY_RAD_PER_PX,
                    );
                }
                DragMode::Pan => {
                    let h: f32 = self.canvas_bounds.get().size.height.into();
                    self.camera.pan(dx, dy, h.max(200.0));
                }
            }
            cx.notify();
            return;
        }

        let bounds = self.canvas_bounds.get();
        let w: f32 = bounds.size.width.into();
        let h: f32 = bounds.size.height.into();
        if w <= 2.0 || h <= 2.0 {
            return;
        }
        let rel_x = f32::from(event.position.x) - f32::from(bounds.origin.x);
        let rel_y = f32::from(event.position.y) - f32::from(bounds.origin.y);
        let picked = self
            .scratch
            .try_borrow()
            .ok()
            .and_then(|s| s.pick_point(rel_x, rel_y, HOVER_PICK_RADIUS_PX));

        if picked != self.hovered_point {
            self.hovered_point = picked;
            cx.notify();
        }
    }

    fn on_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.drag_mode = None;
        self.drag_last = None;
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let delta_y: f32 = match event.delta {
            ScrollDelta::Lines(pt) => pt.y,
            ScrollDelta::Pixels(pt) => f32::from(pt.y) / 30.0,
        };
        if delta_y.abs() < 0.01 {
            return;
        }
        let factor = if delta_y > 0.0 { 0.88 } else { 1.14 };
        self.camera.zoom_by(factor);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "left" => {
                if event.keystroke.modifiers.shift {
                    self.camera.pan(-24.0, 0.0, 500.0);
                } else {
                    self.camera.orbit(0.12, 0.0);
                }
                cx.notify();
            }
            "right" => {
                if event.keystroke.modifiers.shift {
                    self.camera.pan(24.0, 0.0, 500.0);
                } else {
                    self.camera.orbit(-0.12, 0.0);
                }
                cx.notify();
            }
            "up" => {
                if event.keystroke.modifiers.shift {
                    self.camera.pan(0.0, -24.0, 500.0);
                } else {
                    self.camera.orbit(0.0, 0.10);
                }
                cx.notify();
            }
            "down" => {
                if event.keystroke.modifiers.shift {
                    self.camera.pan(0.0, 24.0, 500.0);
                } else {
                    self.camera.orbit(0.0, -0.10);
                }
                cx.notify();
            }
            "+" | "=" => {
                self.camera.zoom_by(0.85);
                cx.notify();
            }
            "-" | "_" => {
                self.camera.zoom_by(1.18);
                cx.notify();
            }
            "r" => self.reset_camera(cx),
            "f" => self.fit_to_data(cx),
            _ => {}
        }
    }
}

impl Focusable for PointMapViewport {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PointMapViewport {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let map_width = (window.viewport_size().height * 0.54).max(px(260.0));

        let (stats, hovered_meta) = self
            .cloud
            .try_borrow()
            .map(|cloud| {
                let s = *cloud.stats();
                let hovered = self
                    .hovered_point
                    .and_then(|idx| cloud.points().get(idx).copied());
                (s, hovered)
            })
            .unwrap_or_default();

        let is_empty = stats.count == 0;
        let roi_active = self.show_roi && self.roi.is_some();

        let readout = if let Some(pt) = hovered_meta {
            let roi_tag = match &self.roi {
                Some(r) if r.contains_pivot(i32::from(pt.pivot_x), i32::from(pt.pivot_y)) => {
                    " · In ROI"
                }
                Some(_) => " · Outside ROI",
                None => "",
            };
            format!(
                "3D ({:+.2}, {:+.2}, {:+.2} m) · Pivot ({}°, {}°) · Range {} mm{roi_tag}",
                pt.pos.x, pt.pos.y, pt.pos.z, pt.pivot_x, pt.pivot_y, pt.distance_mm
            )
        } else if !is_empty {
            let min_mm = stats.min_range_mm.unwrap_or(0);
            let max_mm = stats.max_range_mm.unwrap_or(0);
            let mean_mm = stats.mean_range_mm.unwrap_or(0.0);
            format!(
                "{} pts · Min {min_mm} mm · Mean {mean_mm:.0} mm · Max {max_mm} mm · Cam {:.2} m",
                stats.count, self.camera.distance
            )
        } else if self.scanning {
            "Scanning… streaming live 3D range points as scan chunks arrive.".into()
        } else {
            "No scan points loaded. Run Start scan to reconstruct 3D LiDAR measurements.".into()
        };

        let bounds_slot = Rc::clone(&self.canvas_bounds);
        let cloud_rc = Rc::clone(&self.cloud);
        let scratch_rc = Rc::clone(&self.scratch);
        let camera = self.camera;
        let base_pt_px = self.point_size.base_px();
        let roi_clone = self.roi.clone();
        let show_roi = self.show_roi;
        let hovered_idx = self.hovered_point;
        let shell_radius_mm = stats.max_range_mm.unwrap_or(2000).clamp(500, MAX_RANGE_MM);

        let map_bg = theme.muted;
        let grid_color = theme.border.opacity(0.55);
        let axis_x_color = theme.danger;
        let axis_y_color = theme.success;
        let axis_z_color = theme.info;
        let origin_color = theme.foreground;
        let roi_ray_color = theme.primary.opacity(0.42);
        let roi_arc_color = theme.primary.opacity(0.85);
        let hover_ring_color = theme.foreground;

        let cursor_style = match self.drag_mode {
            Some(_) => CursorStyle::ClosedHand,
            None => CursorStyle::OpenHand,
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
                                    .child("3D Point Map · spherical reconstruction"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Drag to orbit · Right/Shift+drag to pan · Scroll to zoom · Arrows / R / F"),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .children(PointSizePreset::ALL.into_iter().map(|preset| {
                                let id = format!("lidar-3d-size-{}", preset.id_suffix());
                                let active = self.point_size == preset;
                                let btn = Button::new(id).label(preset.label());
                                let btn = if active { btn.primary() } else { btn.outline() };
                                btn.on_click(cx.listener(move |this, _, _, cx| {
                                    this.point_size = preset;
                                    cx.notify();
                                }))
                            }))
                            .child({
                                let btn = Button::new("lidar-3d-toggle-roi")
                                    .icon(if self.show_roi {
                                        IconName::Eye
                                    } else {
                                        IconName::EyeOff
                                    })
                                    .label("ROI");
                                let btn = if roi_active {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                };
                                btn.on_click(cx.listener(|this, _, _, cx| {
                                    this.show_roi = !this.show_roi;
                                    cx.notify();
                                }))
                            })
                            .child(
                                Button::new("lidar-3d-zoom-out")
                                    .outline()
                                    .label("−")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.camera.zoom_by(1.22);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("lidar-3d-zoom-in")
                                    .outline()
                                    .label("+")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.camera.zoom_by(0.82);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("lidar-3d-fit")
                                    .outline()
                                    .icon(IconName::Focus)
                                    .label("Fit")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.fit_to_data(cx);
                                    })),
                            )
                            .child(
                                Button::new("lidar-3d-reset-camera")
                                    .ghost()
                                    .icon(IconName::RotateCcw)
                                    .label("Reset camera")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reset_camera(cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("lidar-point-map-canvas")
                    .role(Role::Group)
                    .aria_label("LiDAR 3D point map")
                    .test_support()
                    .track_focus(&self.focus_handle)
                    .tab_stop(true)
                    .relative()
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
                    .cursor(cursor_style)
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::on_mouse_up))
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

                                // 1. Theme-matched backdrop
                                window.paint_quad(fill(bounds, map_bg));

                                let basis = camera.basis(w, h);
                                let origin = bounds.origin;
                                let proj = CanvasProjection {
                                    basis: &basis,
                                    origin,
                                    w,
                                    h,
                                };

                                // 2. Horizontal 1 m reference grid on Y = 0 (x in -4..4 m, z in 0..4 m)
                                let mut grid_builder = PathBuilder::stroke(px(1.0));
                                let mut any_grid = false;
                                for gx in -4..=4 {
                                    let xf = gx as f32;
                                    if add_world_segment(
                                        &mut grid_builder,
                                        proj,
                                        Vec3::new(xf, 0.0, 0.0),
                                        Vec3::new(xf, 0.0, 4.0),
                                    ) {
                                        any_grid = true;
                                    }
                                }
                                for gz in 0..=4 {
                                    let zf = gz as f32;
                                    if add_world_segment(
                                        &mut grid_builder,
                                        proj,
                                        Vec3::new(-4.0, 0.0, zf),
                                        Vec3::new(4.0, 0.0, zf),
                                    ) {
                                        any_grid = true;
                                    }
                                }
                                if any_grid && let Ok(path) = grid_builder.build() {
                                    window.paint_path(path, grid_color);
                                }

                                // 3. Right-handed sensor coordinate axes & origin marker
                                paint_world_axis(
                                    window,
                                    proj,
                                    Vec3::new(0.85, 0.0, 0.0),
                                    axis_x_color,
                                );
                                paint_world_axis(
                                    window,
                                    proj,
                                    Vec3::new(0.0, 0.85, 0.0),
                                    axis_y_color,
                                );
                                paint_world_axis(
                                    window,
                                    proj,
                                    Vec3::new(0.0, 0.0, 0.85),
                                    axis_z_color,
                                );

                                if let Some(orig) = basis.project(Vec3::ZERO)
                                    && orig.x >= 0.0
                                    && orig.x <= w
                                    && orig.y >= 0.0
                                    && orig.y <= h
                                {
                                    let r = 3.5_f32;
                                    window.paint_quad(quad(
                                        Bounds::new(
                                            GpuiPoint {
                                                x: origin.x + px(orig.x - r),
                                                y: origin.y + px(orig.y - r),
                                            },
                                            Size {
                                                width: px(r * 2.0),
                                                height: px(r * 2.0),
                                            },
                                        ),
                                        Corners::all(px(r)),
                                        origin_color,
                                        Edges::all(px(0.0)),
                                        transparent_black(),
                                        BorderStyle::Solid,
                                    ));
                                }

                                // 4. Optional 3D spherical ROI frustum wireframe
                                if show_roi && let Some(ref roi) = roi_clone {
                                    paint_roi_frustum(
                                        window,
                                        proj,
                                        roi,
                                        shell_radius_mm,
                                        roi_ray_color,
                                        roi_arc_color,
                                    );
                                }

                                // 5. Depth-ordered 3D points (O(N) radix pass, zero per-frame alloc)
                                let Ok(cloud) = cloud_rc.try_borrow() else {
                                    return;
                                };
                                let Ok(mut scratch) = scratch_rc.try_borrow_mut() else {
                                    return;
                                };
                                scratch.project_cloud(
                                    &cloud,
                                    roi_clone.as_ref(),
                                    &basis,
                                    w,
                                    h,
                                );

                                let emphasize_roi = show_roi && roi_clone.is_some();
                                let mut hovered_screen: Option<(f32, f32, f32)> = None;

                                for pt in scratch.ordered() {
                                    let depth_scale = (3.5 / pt.depth).clamp(0.60, 1.85);
                                    let mut size = (base_pt_px * depth_scale).clamp(2.0, 14.0);
                                    let alpha = if emphasize_roi {
                                        if pt.in_roi {
                                            size += 0.9;
                                            1.0
                                        } else {
                                            0.28
                                        }
                                    } else {
                                        0.96
                                    };

                                    let half = size * 0.5;
                                    window.paint_quad(quad(
                                        Bounds::new(
                                            GpuiPoint {
                                                x: origin.x + px(pt.screen_x - half),
                                                y: origin.y + px(pt.screen_y - half),
                                            },
                                            Size {
                                                width: px(size),
                                                height: px(size),
                                            },
                                        ),
                                        Corners::all(px(half)),
                                        bucket_to_hsla(usize::from(pt.bucket), alpha),
                                        Edges::all(px(0.0)),
                                        transparent_black(),
                                        BorderStyle::Solid,
                                    ));

                                    if hovered_idx == Some(pt.cloud_index as usize) {
                                        hovered_screen = Some((pt.screen_x, pt.screen_y, size));
                                    }
                                }

                                // 6. Hovered point inspection reticle
                                if let Some((hx, hy, size)) = hovered_screen {
                                    let ring = (size + 6.0).max(10.0);
                                    let half = ring * 0.5;
                                    window.paint_quad(quad(
                                        Bounds::new(
                                            GpuiPoint {
                                                x: origin.x + px(hx - half),
                                                y: origin.y + px(hy - half),
                                            },
                                            Size {
                                                width: px(ring),
                                                height: px(ring),
                                            },
                                        ),
                                        Corners::all(px(half)),
                                        transparent_black(),
                                        Edges::all(px(2.0)),
                                        hover_ring_color,
                                        BorderStyle::Solid,
                                    ));
                                }
                            },
                        )
                        .size_full(),
                    )
                    // Subtle coordinate frame legend badge (non-blocking)
                    .child(
                        h_flex()
                            .absolute()
                            .top_2()
                            .left_2()
                            .px_2()
                            .py_1()
                            .gap_2()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border.opacity(0.75))
                            .bg(theme.group_box.opacity(0.85))
                            .font_family(theme.mono_font_family.clone())
                            .text_xs()
                            .child(div().text_color(theme.danger).child("+X Right"))
                            .child(div().text_color(theme.success).child("+Y Up"))
                            .child(div().text_color(theme.info).child("+Z Forward"))
                            .child(div().text_color(theme.muted_foreground).child("1 m grid")),
                    )
                    // Non-blocking empty / scanning status pill
                    .children(is_empty.then(|| {
                        v_flex()
                            .id("lidar-point-map-empty")
                            .test_support()
                            .absolute()
                            .bottom_3()
                            .left_3()
                            .right_3()
                            .items_center()
                            .child(
                                v_flex()
                                    .items_center()
                                    .px_4()
                                    .py_2()
                                    .gap_0p5()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.group_box.opacity(0.92))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(theme.foreground)
                                            .child(if self.scanning {
                                                "Scanning in progress…"
                                            } else {
                                                "No 3D scan points yet"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(if self.scanning {
                                                "Live range samples will appear here automatically."
                                            } else {
                                                "Run Start scan to populate both visualizations."
                                            }),
                                    ),
                            )
                    })),
            )
            .child(
                div()
                    .id("lidar-point-map-readout")
                    .test_support()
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
                    .child(readout),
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
                                div().flex_1().h_full().bg(bucket_to_hsla(bucket, 1.0))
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
                                "{GAP_BETWEEN_COLORS_MM} mm bands · Shared RangeGrid · ROI frustum overlay"
                            ))
                            .child(format!("Far · {MAX_RANGE_MM} mm")),
                    ),
            )
    }
}
