//! Native GPUI bidirectional neutral-center slider (`PivotSlider`).
//!
//! Used by both `ServoCard` (−90°..+90° with 0° center) and Phase 5 `LiDAR`
//! child pan/tilt servos. Renders a track, a pivot marker at the neutral point,
//! a colored range bar spanning `[pivot, value]`, and an interactive thumb with
//! pointer drag + keyboard Arrow/Shift/Home support.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, Context, Corners, Edges, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, SharedString, Styled, Window,
    canvas,
    component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex},
    div, fill, px, quad,
};

/// Pure geometry math for [`PivotSlider`] (unit-tested independently of GPU rendering).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PivotGeometry {
    pub min: i32,
    pub max: i32,
    pub pivot: i32,
    pub step: i32,
}

impl PivotGeometry {
    pub fn new(min: i32, max: i32, pivot: i32, step: i32) -> Self {
        let safe_max = if max > min { max } else { min + 1 };
        let safe_step = step.max(1);
        let safe_pivot = pivot.clamp(min, safe_max);
        Self {
            min,
            max: safe_max,
            pivot: safe_pivot,
            step: safe_step,
        }
    }

    pub fn clamp(&self, value: i32) -> i32 {
        value.clamp(self.min, self.max)
    }

    pub fn fraction(&self, value: i32) -> f32 {
        let span = (self.max - self.min) as f32;
        ((self.clamp(value) - self.min) as f32 / span).clamp(0.0, 1.0)
    }

    /// Returns `(start_fraction, width_fraction)` spanning from `pivot` to `value`.
    pub fn range_segment(&self, value: i32) -> (f32, f32) {
        let p = self.fraction(self.pivot);
        let v = self.fraction(value);
        (p.min(v), (v - p).abs())
    }

    /// Maps a normalized `[0.0, 1.0]` pointer position onto the nearest discrete step.
    pub fn value_from_fraction(&self, frac: f32) -> i32 {
        let f = frac.clamp(0.0, 1.0);
        let raw = self.min as f32 + f * (self.max - self.min) as f32;
        let offset = ((raw - self.min as f32) / self.step as f32).round() as i32;
        self.clamp(self.min + offset * self.step)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PivotSliderEvent {
    /// Emitted during drag or keyboard adjustment.
    Change(i32),
    /// Emitted on pointer release or keyboard step commit.
    Commit(i32),
}

/// Interactive GPUI neutral-center slider entity.
pub struct PivotSlider {
    id: SharedString,
    label: SharedString,
    geometry: PivotGeometry,
    value: i32,
    disabled: bool,
    dragging: bool,
    track_bounds: Rc<Cell<Bounds<Pixels>>>,
    focus_handle: FocusHandle,
}

impl EventEmitter<PivotSliderEvent> for PivotSlider {}

impl PivotSlider {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        geometry: PivotGeometry,
        initial_value: i32,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            geometry,
            value: geometry.clamp(initial_value),
            disabled: false,
            dragging: false,
            track_bounds: Rc::new(Cell::new(Bounds::default())),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn value(&self) -> i32 {
        self.value
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            if disabled {
                self.dragging = false;
            }
            cx.notify();
        }
    }

    /// Syncs external device-reported value unless the user is actively dragging.
    pub fn sync_reported(&mut self, value: i32, cx: &mut Context<Self>) {
        if self.dragging {
            return;
        }
        let clamped = self.geometry.clamp(value);
        if self.value != clamped {
            self.value = clamped;
            cx.notify();
        }
    }

    fn value_at_x(&self, x: Pixels) -> i32 {
        let bounds = self.track_bounds.get();
        let width: f32 = bounds.size.width.into();
        if width <= 1.0 {
            return self.value;
        }
        let pad = 10.0;
        let usable = (width - 2.0 * pad).max(1.0);
        let rel_x: f32 = (x - bounds.origin.x).into();
        let frac = ((rel_x - pad) / usable).clamp(0.0, 1.0);
        self.geometry.value_from_fraction(frac)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        window.focus(&self.focus_handle, cx);
        self.dragging = true;
        let next = self.value_at_x(event.position.x);
        if next != self.value {
            self.value = next;
            cx.emit(PivotSliderEvent::Change(next));
            cx.notify();
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || !self.dragging {
            return;
        }
        if !event.dragging() {
            self.dragging = false;
            return;
        }
        let next = self.value_at_x(event.position.x);
        if next != self.value {
            self.value = next;
            cx.emit(PivotSliderEvent::Change(next));
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        if !self.disabled {
            let next = self.value_at_x(event.position.x);
            self.value = next;
            cx.emit(PivotSliderEvent::Commit(next));
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let step = if event.keystroke.modifiers.shift {
            self.geometry.step * 10
        } else {
            self.geometry.step
        };
        let next = match event.keystroke.key.as_str() {
            "left" | "down" => Some(self.geometry.clamp(self.value - step)),
            "right" | "up" => Some(self.geometry.clamp(self.value + step)),
            "home" => Some(self.geometry.pivot),
            _ => None,
        };
        if let Some(val) = next {
            self.value = val;
            cx.emit(PivotSliderEvent::Change(val));
            cx.emit(PivotSliderEvent::Commit(val));
            cx.notify();
        }
    }
}

impl Focusable for PivotSlider {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PivotSlider {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let geometry = self.geometry;
        let value = self.value;
        let disabled = self.disabled;
        let bounds_slot = Rc::clone(&self.track_bounds);

        let track_bg = theme.secondary;
        let fill_color = if disabled {
            theme.muted_foreground.opacity(0.4)
        } else {
            theme.primary
        };
        let pivot_color = theme.muted_foreground.opacity(0.8);
        let thumb_bg = theme.background;
        let thumb_border = if disabled {
            theme.border
        } else {
            theme.primary
        };

        v_flex()
            .w_full()
            .gap_1p5()
            .opacity(if disabled { 0.55 } else { 1.0 })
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
                            .child(self.label.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme.mono_font_family.clone())
                            .text_color(theme.muted_foreground)
                            .child(format!("{value}°")),
                    ),
            )
            .child(
                div()
                    .id(self.id.clone())
                    .track_focus(&self.focus_handle)
                    .w_full()
                    .h(px(28.0))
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
                                if w <= 4.0 || h <= 4.0 {
                                    return;
                                }
                                let pad = 10.0;
                                let usable = (w - 2.0 * pad).max(1.0);
                                let track_h = 8.0;
                                let track_y = bounds.origin.y + px((h - track_h) * 0.5);
                                let track_x = bounds.origin.x + px(pad);

                                // Track background
                                window.paint_quad(fill(
                                    Bounds::new(
                                        gpui_kit::Point {
                                            x: track_x,
                                            y: track_y,
                                        },
                                        gpui_kit::Size {
                                            width: px(usable),
                                            height: px(track_h),
                                        },
                                    ),
                                    track_bg,
                                ));

                                // Active segment between pivot and current value
                                let (seg_start, seg_width) = geometry.range_segment(value);
                                if seg_width > 0.0 {
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            gpui_kit::Point {
                                                x: track_x + px(seg_start * usable),
                                                y: track_y,
                                            },
                                            gpui_kit::Size {
                                                width: px((seg_width * usable).max(2.0)),
                                                height: px(track_h),
                                            },
                                        ),
                                        fill_color,
                                    ));
                                }

                                // Neutral pivot tick mark
                                let pivot_x =
                                    track_x + px(geometry.fraction(geometry.pivot) * usable - 1.0);
                                window.paint_quad(fill(
                                    Bounds::new(
                                        gpui_kit::Point {
                                            x: pivot_x,
                                            y: bounds.origin.y + px(3.0),
                                        },
                                        gpui_kit::Size {
                                            width: px(2.0),
                                            height: px(h - 6.0),
                                        },
                                    ),
                                    pivot_color,
                                ));

                                // Thumb pill centered at value position
                                let thumb_w = 20.0;
                                let thumb_h = 16.0;
                                let thumb_cx = track_x + px(geometry.fraction(value) * usable);
                                window.paint_quad(quad(
                                    Bounds::new(
                                        gpui_kit::Point {
                                            x: thumb_cx - px(thumb_w * 0.5),
                                            y: bounds.origin.y + px((h - thumb_h) * 0.5),
                                        },
                                        gpui_kit::Size {
                                            width: px(thumb_w),
                                            height: px(thumb_h),
                                        },
                                    ),
                                    Corners::all(px(8.0)),
                                    thumb_bg,
                                    Edges::all(px(2.0)),
                                    thumb_border,
                                    gpui_kit::BorderStyle::Solid,
                                ));
                            },
                        )
                        .size_full(),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pivot_geometry_maps_negative_center_and_positive_ranges() {
        let g = PivotGeometry::new(-90, 90, 0, 1);
        assert_eq!(g.fraction(0), 0.5);
        assert_eq!(g.range_segment(0), (0.5, 0.0));
        let (start, width) = g.range_segment(-45);
        assert!((start - 0.25).abs() < 1e-4);
        assert!((width - 0.25).abs() < 1e-4);

        let (start_pos, width_pos) = g.range_segment(90);
        assert!((start_pos - 0.5).abs() < 1e-4);
        assert!((width_pos - 0.5).abs() < 1e-4);

        assert_eq!(g.value_from_fraction(0.0), -90);
        assert_eq!(g.value_from_fraction(0.5), 0);
        assert_eq!(g.value_from_fraction(1.0), 90);
    }

    #[test]
    fn pivot_geometry_handles_off_center_pivot_and_step() {
        let g = PivotGeometry::new(-60, 120, 0, 5);
        assert!((g.fraction(0) - (60.0 / 180.0)).abs() < 1e-4);
        assert_eq!(g.value_from_fraction(0.5), 30);
    }
}
