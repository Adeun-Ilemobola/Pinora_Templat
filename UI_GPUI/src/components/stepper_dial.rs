//! Native GPUI multi-turn circular rotary dial (`StepperDial`).
//!
//! Preserves exact legacy `StepperDial.tsx` mathematics (`normalize_angle`,
//! `angular_delta`, multi-turn winding across 0°/360°), pointer drag + release
//! commit, and keyboard Arrow (±1°, Shift ±10°), Home (0°), Enter (commit),
//! and Escape (cancel) interactions.

use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PathBuilder, Pixels, Point, Render, SharedString, Styled, Window, canvas,
    component::{ActiveTheme as _, StyledExt as _, v_flex},
    div, px,
};

/// Normalizes any multi-turn angle in degrees into `[0.0, 360.0)`.
pub fn normalize_angle(angle: f32) -> f32 {
    ((angle % 360.0) + 360.0) % 360.0
}

/// Shortest signed angular delta in `[-180.0, 180.0)` from `from` to `to` (degrees).
pub fn angular_delta(from: f32, to: f32) -> f32 {
    (((to - from + 540.0) % 360.0) + 360.0) % 360.0 - 180.0
}

/// Computes clock-wise bearing (`0°` at 12 o'clock) from dial center, returning `None`
/// inside the inner hub dead-zone (`< 22%` of dial diameter).
pub fn bearing_from_offset(dx: f32, dy: f32, diameter: f32) -> Option<f32> {
    if dx.hypot(dy) < diameter * 0.22 {
        return None;
    }
    Some(normalize_angle(dx.atan2(-dy).to_degrees()))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StepperDialEvent {
    TargetChanged(Option<f32>),
    Commit(f32),
}

struct DragState {
    bearing: f32,
    total: f32,
    previous_target: Option<f32>,
}

/// Interactive multi-turn rotary gauge for `StepperCard`.
pub struct StepperDial {
    id: SharedString,
    reported_angle: Option<f32>,
    steps: Option<f32>,
    target: Option<f32>,
    disabled: bool,
    drag: Option<DragState>,
    dial_bounds: Rc<Cell<Bounds<Pixels>>>,
    focus_handle: FocusHandle,
}

impl EventEmitter<StepperDialEvent> for StepperDial {}

impl StepperDial {
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            id: id.into(),
            reported_angle: None,
            steps: None,
            target: None,
            disabled: false,
            drag: None,
            dial_bounds: Rc::new(Cell::new(Bounds::default())),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn sync_state(
        &mut self,
        reported_angle: Option<f32>,
        steps: Option<f32>,
        target: Option<f32>,
        disabled: bool,
        cx: &mut Context<Self>,
    ) {
        let mut changed = false;
        if self.reported_angle != reported_angle {
            self.reported_angle = reported_angle;
            changed = true;
        }
        if self.steps != steps {
            self.steps = steps;
            changed = true;
        }
        if self.drag.is_none() && self.target != target {
            self.target = target;
            changed = true;
        }
        if self.disabled != disabled {
            self.disabled = disabled;
            if disabled {
                self.drag = None;
            }
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    fn pointer_bearing(&self, pos: Point<Pixels>) -> Option<f32> {
        let bounds = self.dial_bounds.get();
        let w: f32 = bounds.size.width.into();
        let h: f32 = bounds.size.height.into();
        let diameter = w.min(h);
        if diameter <= 8.0 {
            return None;
        }
        let cx = f32::from(bounds.origin.x) + w * 0.5;
        let cy = f32::from(bounds.origin.y) + h * 0.5;
        let dx = f32::from(pos.x) - cx;
        let dy = f32::from(pos.y) - cy;
        bearing_from_offset(dx, dy, diameter)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || self.drag.is_some() {
            return;
        }
        let Some(next) = self.pointer_bearing(event.position) else {
            return;
        };
        window.focus(&self.focus_handle, cx);
        let base = self.target.or(self.reported_angle).unwrap_or(0.0);
        let total = base + angular_delta(normalize_angle(base), next);
        let rounded = (total * 10.0).round() / 10.0;
        self.drag = Some(DragState {
            bearing: next,
            total,
            previous_target: self.target,
        });
        self.target = Some(rounded);
        cx.emit(StepperDialEvent::TargetChanged(Some(rounded)));
        cx.notify();
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        if !event.dragging() {
            if let Some(active) = self.drag.take() {
                self.target = active.previous_target;
                cx.emit(StepperDialEvent::TargetChanged(self.target));
                cx.notify();
            }
            return;
        }
        let Some(next) = self.pointer_bearing(event.position) else {
            return;
        };
        if let Some(active) = self.drag.as_mut() {
            active.total += angular_delta(active.bearing, next);
            active.bearing = next;
            let rounded = (active.total * 10.0).round() / 10.0;
            self.target = Some(rounded);
            cx.emit(StepperDialEvent::TargetChanged(Some(rounded)));
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut active) = self.drag.take() else {
            return;
        };
        if let Some(next) = self.pointer_bearing(event.position) {
            active.total += angular_delta(active.bearing, next);
        }
        let committed = (active.total * 10.0).round() / 10.0;
        self.target = Some(committed);
        if !self.disabled {
            cx.emit(StepperDialEvent::TargetChanged(Some(committed)));
            cx.emit(StepperDialEvent::Commit(committed));
        }
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => {
                self.drag = None;
                self.target = None;
                cx.emit(StepperDialEvent::TargetChanged(None));
                cx.notify();
            }
            "enter" => {
                if let Some(target) = self.target {
                    cx.emit(StepperDialEvent::Commit(target));
                }
            }
            "home" => {
                self.target = Some(0.0);
                cx.emit(StepperDialEvent::TargetChanged(Some(0.0)));
                cx.notify();
            }
            "up" | "right" => {
                let step = if event.keystroke.modifiers.shift {
                    10.0
                } else {
                    1.0
                };
                let next = self.target.or(self.reported_angle).unwrap_or(0.0) + step;
                self.target = Some(next);
                cx.emit(StepperDialEvent::TargetChanged(Some(next)));
                cx.notify();
            }
            "down" | "left" => {
                let step = if event.keystroke.modifiers.shift {
                    10.0
                } else {
                    1.0
                };
                let next = self.target.or(self.reported_angle).unwrap_or(0.0) - step;
                self.target = Some(next);
                cx.emit(StepperDialEvent::TargetChanged(Some(next)));
                cx.notify();
            }
            _ => {}
        }
    }
}

impl Focusable for StepperDial {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn dial_point(center: Point<Pixels>, angle_deg: f32, radius: f32) -> Point<Pixels> {
    let rad = angle_deg * (PI / 180.0);
    Point {
        x: center.x + px(rad.sin() * radius),
        y: center.y - px(rad.cos() * radius),
    }
}

fn circle_points(center: Point<Pixels>, radius: f32, segments: usize) -> Vec<Point<Pixels>> {
    (0..segments)
        .map(|i| dial_point(center, (i as f32 / segments as f32) * 360.0, radius))
        .collect()
}

impl Render for StepperDial {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let reported = self.reported_angle;
        let steps = self.steps;
        let target = self.target;
        let disabled = self.disabled;
        let bounds_slot = Rc::clone(&self.dial_bounds);

        let ring_color = theme.secondary;
        let major_tick = theme.foreground;
        let minor_tick = theme.border;
        let primary_color = theme.primary;
        let target_color = theme.foreground;

        let reported_text = reported
            .map(|a| format!("{:.1}°", normalize_angle(a)))
            .unwrap_or_else(|| "—".into());
        let steps_text = steps
            .map(|s| format!("{s:.2}"))
            .unwrap_or_else(|| "—".into());

        v_flex()
            .w_full()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id(self.id.clone())
                    .track_focus(&self.focus_handle)
                    .relative()
                    .size(px(212.0))
                    .rounded_full()
                    .bg(theme.background.opacity(0.45))
                    .opacity(if disabled { 0.6 } else { 1.0 })
                    .cursor(if disabled {
                        gpui_kit::CursorStyle::Arrow
                    } else {
                        gpui_kit::CursorStyle::PointingHand
                    })
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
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
                                let diameter = w.min(h);
                                if diameter <= 16.0 {
                                    return;
                                }
                                let center = Point {
                                    x: bounds.origin.x + px(w * 0.5),
                                    y: bounds.origin.y + px(h * 0.5),
                                };
                                let scale = diameter / 240.0;

                                // Base track circle (radius 88)
                                let mut ring = PathBuilder::stroke(px(12.0 * scale));
                                ring.add_polygon(&circle_points(center, 88.0 * scale, 64), true);
                                if let Ok(path) = ring.build() {
                                    window.paint_path(path, ring_color);
                                }

                                // 36 outer ticks (every 10°, major every 90°)
                                for idx in 0..36 {
                                    let angle = (idx as f32) * 10.0;
                                    let major = idx % 9 == 0;
                                    let a = dial_point(center, angle, 101.0 * scale);
                                    let b = dial_point(
                                        center,
                                        angle,
                                        if major { 112.0 * scale } else { 106.0 * scale },
                                    );
                                    let mut tick =
                                        PathBuilder::stroke(px(if major { 2.0 } else { 1.0 }));
                                    tick.move_to(a);
                                    tick.line_to(b);
                                    if let Ok(path) = tick.build() {
                                        window.paint_path(
                                            path,
                                            if major { major_tick } else { minor_tick },
                                        );
                                    }
                                }

                                // Reported angle solid needle & dot
                                if let Some(angle) = reported {
                                    let norm = normalize_angle(angle);
                                    let inner = dial_point(center, norm, 73.0 * scale);
                                    let outer = dial_point(center, norm, 97.0 * scale);
                                    let mut needle = PathBuilder::stroke(px(3.0 * scale));
                                    needle.move_to(inner);
                                    needle.line_to(outer);
                                    if let Ok(path) = needle.build() {
                                        window.paint_path(path, primary_color);
                                    }

                                    let dot_center = dial_point(center, norm, 88.0 * scale);
                                    let mut dot = PathBuilder::fill();
                                    dot.add_polygon(
                                        &circle_points(dot_center, 6.0 * scale, 18),
                                        true,
                                    );
                                    if let Ok(path) = dot.build() {
                                        window.paint_path(path, primary_color);
                                    }
                                }

                                // Target angle dashed ring marker
                                if let Some(target_angle) = target {
                                    let norm = normalize_angle(target_angle);
                                    let marker_center = dial_point(center, norm, 88.0 * scale);
                                    let mut marker = PathBuilder::stroke(px(2.0 * scale))
                                        .dash_array(&[px(3.0), px(2.0)]);
                                    marker.add_polygon(
                                        &circle_points(marker_center, 8.0 * scale, 20),
                                        true,
                                    );
                                    if let Ok(path) = marker.build() {
                                        window.paint_path(path, target_color);
                                    }
                                }
                            },
                        )
                        .size_full(),
                    )
                    .child(
                        v_flex()
                            .absolute()
                            .inset_0()
                            .items_center()
                            .justify_center()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Reported"),
                            )
                            .child(
                                div()
                                    .text_2xl()
                                    .font_semibold()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.foreground)
                                    .child(reported_text),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{steps_text} steps")),
                            ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Drag ring to move · Arrows ±1° (Shift ±10°) · Home 0° · Enter/Esc"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Solid marker: reported · Dashed ring: target"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_and_angular_delta_handle_multi_turn_wrapping() {
        assert!((normalize_angle(-90.0) - 270.0).abs() < 1e-4);
        assert!((normalize_angle(725.5) - 5.5).abs() < 1e-4);
        assert!((angular_delta(350.0, 10.0) - 20.0).abs() < 1e-4);
        assert!((angular_delta(10.0, 350.0) - (-20.0)).abs() < 1e-4);
    }

    #[test]
    fn bearing_respects_hub_dead_zone_and_cardinal_directions() {
        assert!(bearing_from_offset(1.0, 1.0, 200.0).is_none());
        let north = bearing_from_offset(0.0, -80.0, 200.0).unwrap();
        let east = bearing_from_offset(80.0, 0.0, 200.0).unwrap();
        let south = bearing_from_offset(0.0, 80.0, 200.0).unwrap();
        let west = bearing_from_offset(-80.0, 0.0, 200.0).unwrap();
        assert!((north - 0.0).abs() < 1e-3);
        assert!((east - 90.0).abs() < 1e-3);
        assert!((south - 180.0).abs() < 1e-3);
        assert!((west - 270.0).abs() < 1e-3);
    }
}
