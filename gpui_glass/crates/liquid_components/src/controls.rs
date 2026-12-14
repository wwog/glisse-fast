//! The smaller controls: checkbox, radio, stepper, chip, progress, spinner,
//! page indicator, badge, range slider, knob, rating and colour swatches.
//!
//! They share the same glass recipes and spring vocabulary as the first-tier
//! controls; none of them paints its own material.

use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_render::GlassPaint;
use glass_theme::{Color, Theme};
use gpui::{
    App, Bounds, Context, ElementId, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Styled, TouchDragEvent,
    TouchPhase, Window, canvas, div, prelude::*, px,
};
use liquid_interaction::DragGesture;
use rubber_physics::{PressModel, Spring, SpringConfig, Vec2};

use crate::{BoolAction, Clock, GlassThemeGlobal, IndexAction, ValueAction, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn id(prefix: &str) -> SharedString {
    SharedString::from(format!(
        "{prefix}-{}",
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ))
}

fn subscribe<T: 'static>(cx: &mut Context<T>) {
    let _ = cx.observe_global::<GlassThemeGlobal>(|_, cx| cx.notify());
}

pub type RangeAction = Rc<dyn Fn(f32, f32, &mut Window, &mut App)>;

// ---------------------------------------------------------------------------
// Checkbox
// ---------------------------------------------------------------------------

pub struct GlassCheckbox {
    id: SharedString,
    checked: bool,
    label: SharedString,
    label_size: f32,
    label_color: Option<Color>,
    label_color_checked: Option<Color>,
    label_gap: f32,
    strike: bool,
    disabled: bool,
    on_change: Option<BoolAction>,
    press: PressModel,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassCheckbox {
    pub fn new(label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id("glass-checkbox"),
            checked,
            label: label.into(),
            label_size: 14.0,
            label_color: None,
            label_color_checked: None,
            label_gap: 8.0,
            strike: false,
            disabled: false,
            on_change: None,
            press: PressModel::default(),
            bounds: Rc::new(Cell::new(None)),
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn on_change(mut self, action: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    /// A larger or smaller label, for settings rows that do not use the
    /// default inline form.
    pub fn label_size(mut self, size: f32) -> Self {
        self.label_size = size;
        self
    }

    pub fn label_color(mut self, color: Color) -> Self {
        self.label_color = Some(color);
        self
    }

    /// The label colour once the item is checked. This lets a checklist dim
    /// and strike a completed row without rebuilding the component.
    pub fn label_color_checked(mut self, color: Color) -> Self {
        self.label_color_checked = Some(color);
        self
    }

    pub fn label_gap(mut self, gap: f32) -> Self {
        self.label_gap = gap;
        self
    }

    /// Strike completed checklist items through.
    pub fn strike(mut self, strike: bool) -> Self {
        self.strike = strike;
        self
    }

    fn touch(&mut self, event: &TouchDragEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        match event.phase {
            TouchPhase::Started => {
                let Some(bounds) = self.bounds.get() else {
                    return;
                };
                if !bounds.contains(&event.start_position) {
                    return;
                }
                window.prevent_default();
                self.press.press(Vec2::new(0.5, 0.5));
                self.ensure_ticker(window, cx);
                cx.notify();
            }
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let inside = self
                    .bounds
                    .get()
                    .map(|b| b.contains(&event.position))
                    .unwrap_or(false);
                self.press.release();
                self.ensure_ticker(window, cx);
                if event.phase == TouchPhase::Ended && inside {
                    self.toggle(window, cx);
                }
                cx.notify();
            }
        }
    }

    pub fn checked(&self) -> bool {
        self.checked
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.checked = !self.checked;
        if let Some(action) = self.on_change.clone() {
            action(self.checked, window, &mut *cx);
        }
        cx.notify();
    }

    fn ensure_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        crate::start_ticker(window, cx, |this, cx| {
            let dt = this.clock.dt();
            this.press.step(dt);
            cx.notify();
            let keep = this.press.is_animating();
            if !keep {
                this.ticking = false;
            }
            keep
        });
    }
}

impl Render for GlassCheckbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let scale = self.press.scale.value;
        let box_fill = if self.checked {
            theme.fill
        } else {
            // iOS's unchecked well is a flat translucent grey, not a frosted
            // pane; a glass rim here made the box read as a second button.
            Color::WHITE.with_alpha(0.12)
        };

        let label_color = if self.checked {
            self.label_color_checked
                .or(self.label_color)
                .unwrap_or(theme.foreground)
        } else {
            self.label_color.unwrap_or(theme.foreground)
        };
        let mut row = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .gap(px(self.label_gap))
            .cursor_pointer()
            .opacity(if self.disabled { 0.4 } else { 1.0 })
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(20.0 * scale))
                    .h(px(20.0 * scale))
                    .rounded(px(6.0))
                    .bg(crate::surface::hsla_from(box_fill))
                    .when(self.checked, |this| {
                        this.child(
                            div()
                                .text_size(px(12.0 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .relative()
                                .left(px(1.0 * scale))
                                .top(px(1.5 * scale))
                                .text_color(crate::surface::hsla_from(Color::WHITE))
                                .child("✓"),
                        )
                    }),
            )
            .child({
                let mut label = div()
                    .text_size(px(self.label_size))
                    .text_color(crate::surface::hsla_from(label_color))
                    .child(self.label.clone());
                if self.strike && self.checked {
                    label = label.line_through();
                }
                label
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    if this.disabled {
                        return;
                    }
                    this.press.press(Vec2::new(0.5, 0.5));
                    this.ensure_ticker(window, cx);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, cx| {
                    if this.disabled {
                        return;
                    }
                    this.press.release();
                    this.ensure_ticker(window, cx);
                    this.toggle(window, cx);
                }),
            );
        let bounds = self.bounds.clone();
        let touch_entity = cx.entity();
        row = row.child(
            canvas(
                move |b, _, _| bounds.set(Some(b)),
                move |_, _, window, _cx| {
                    crate::install_touch_listener(window, touch_entity.clone(), Self::touch);
                },
            )
            .absolute()
            .inset_0(),
        );
        let _ = window;
        row
    }
}

// ---------------------------------------------------------------------------
// Radio group
// ---------------------------------------------------------------------------

pub struct GlassRadio {
    id: SharedString,
    options: Vec<SharedString>,
    selected: usize,
    on_change: Option<IndexAction>,
    subscribing: bool,
}

impl GlassRadio {
    pub fn new(
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
    ) -> Self {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        let selected = selected.min(options.len().saturating_sub(1));
        Self {
            id: id("glass-radio"),
            options,
            selected,
            on_change: None,
            subscribing: false,
        }
    }

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl Render for GlassRadio {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let entity = cx.entity();
        let mut list = div()
            .id(ElementId::Name(self.id.clone()))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .children(self.options.iter().enumerate().map(|(index, option)| {
                let selected = index == self.selected;
                let input = GlassPaint::new(theme.field_recipe(), theme.mode).capsule();
                let entity = entity.clone();
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .cursor_pointer()
                    .child(
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded_full()
                            .border_1()
                            .border_color(crate::surface::hsla_from(if selected {
                                theme.fill
                            } else {
                                theme.muted.with_alpha(0.65)
                            }))
                            .child(crate::surface::GlassSurface { paint: input }.background())
                            .when(selected, |this| {
                                this.child(
                                    div()
                                        .size(px(8.0))
                                        .rounded_full()
                                        .bg(crate::surface::hsla_from(theme.fill)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(crate::surface::hsla_from(if selected {
                                theme.foreground
                            } else {
                                theme.muted
                            }))
                            .child(option.clone()),
                    )
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        entity.update(cx, |this, cx| {
                            this.selected = index;
                            if let Some(action) = this.on_change.clone() {
                                action(index, window, &mut *cx);
                            }
                            cx.notify();
                        });
                    })
            }));
        list = list.text_color(crate::surface::hsla_from(theme.foreground));
        list
    }
}

// ---------------------------------------------------------------------------
// Stepper
// ---------------------------------------------------------------------------

pub struct GlassStepper {
    id: SharedString,
    value: i32,
    min: i32,
    max: i32,
    step: i32,
    show_value: bool,
    on_change: Option<Rc<dyn Fn(i32, &mut Window, &mut App)>>,
    subscribing: bool,
}

impl GlassStepper {
    pub fn new(value: i32) -> Self {
        Self {
            id: id("glass-stepper"),
            value,
            min: i32::MIN,
            max: i32::MAX,
            step: 1,
            show_value: true,
            on_change: None,
            subscribing: false,
        }
    }

    /// Hide the middle value. The readout can then live outside the capsule,
    /// as settings rows often do.
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    pub fn range(mut self, min: i32, max: i32) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    pub fn step(mut self, step: i32) -> Self {
        self.step = step.max(1);
        self
    }

    pub fn on_change(mut self, action: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    fn change(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let next = (self.value + delta * self.step).clamp(self.min, self.max);
        if next == self.value {
            return;
        }
        self.value = next;
        if let Some(action) = self.on_change.clone() {
            action(next, window, &mut *cx);
        }
        cx.notify();
    }
}

impl Render for GlassStepper {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let paint = GlassPaint::new(theme.field_recipe(), theme.mode).capsule();
        let entity = cx.entity();
        let minus = entity.clone();
        let plus = entity.clone();
        div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .h(px(32.0))
            .child(crate::surface::GlassSurface { paint }.background())
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .px(px(3.0))
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(13.0))
                            .text_size(px(15.0))
                            .relative()
                            .top(px(-1.0))
                            .text_color(crate::surface::hsla_from(theme.foreground))
                            .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                minus.update(cx, |this, cx| this.change(-1, window, cx));
                            })
                            .child("−"),
                    )
                    .when(self.show_value, |this| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .min_w(px(34.0))
                                .h_full()
                                .text_size(px(14.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(crate::surface::hsla_from(theme.foreground))
                                .child(format!("{}", self.value)),
                        )
                    })
                    .when(!self.show_value, |this| {
                        this.child(
                            div()
                                .w(px(1.0))
                                .h(px(16.0))
                                .bg(crate::surface::hsla_from(theme.muted.with_alpha(0.35))),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(13.0))
                            .text_size(px(15.0))
                            .relative()
                            .top(px(-1.0))
                            .text_color(crate::surface::hsla_from(theme.foreground))
                            .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                plus.update(cx, |this, cx| this.change(1, window, cx));
                            })
                            .child("+"),
                    ),
            )
    }
}

// ---------------------------------------------------------------------------
// Chip
// ---------------------------------------------------------------------------

pub struct GlassChip {
    id: SharedString,
    label: SharedString,
    selected: bool,
    on_toggle: Option<BoolAction>,
    subscribing: bool,
}

impl GlassChip {
    pub fn new(label: impl Into<SharedString>, selected: bool) -> Self {
        Self {
            id: id("glass-chip"),
            label: label.into(),
            selected,
            on_toggle: None,
            subscribing: false,
        }
    }

    pub fn on_toggle(mut self, action: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(action));
        self
    }
}

impl Render for GlassChip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let mut recipe = theme.field_recipe();
        if self.selected {
            recipe.face = theme.fill.with_alpha(0.85);
            recipe.face_active = theme.fill;
            recipe.label = Color::WHITE;
            recipe.rim = Color::WHITE.with_alpha(0.4);
        }
        let paint = GlassPaint::new(recipe, theme.mode).capsule();
        let entity = cx.entity();
        let selected = self.selected;
        div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .h(px(30.0))
            .px(px(13.0))
            .cursor_pointer()
            .child(crate::surface::GlassSurface { paint }.background())
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(crate::surface::hsla_from(if selected {
                        Color::WHITE
                    } else {
                        theme.foreground
                    }))
                    .child(self.label.clone()),
            )
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                entity.update(cx, |this, cx| {
                    this.selected = !this.selected;
                    if let Some(action) = this.on_toggle.clone() {
                        action(this.selected, window, &mut *cx);
                    }
                    cx.notify();
                });
            })
    }
}

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

pub struct GlassProgressBar {
    value: f32,
    width: f32,
    height: f32,
    label: Option<SharedString>,
}

impl GlassProgressBar {
    pub fn new(value: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            width: 240.0,
            height: 8.0,
            label: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let value = self.value;
        let width = self.width;
        let height = self.height;
        let fill = theme.fill;
        let rail = theme.rail;
        let glow = theme.edge;
        let label = self.label.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div().w(px(width)).h(px(height)).child(
                    canvas(
                        move |_, _, _| (),
                        move |bounds, _, window, _| {
                            let radius = height * 0.5;
                            glass_render::fill_rounded(
                                window,
                                bounds,
                                radius,
                                rail,
                                rubber_physics::StretchGeometry::default(),
                            );
                            if value > 0.0 {
                                let filled = Bounds {
                                    origin: bounds.origin,
                                    size: gpui::size(
                                        px(f32::from(bounds.size.width) * value),
                                        bounds.size.height,
                                    ),
                                };
                                glass_render::fill_rounded(
                                    window,
                                    filled,
                                    radius,
                                    fill,
                                    rubber_physics::StretchGeometry::default(),
                                );
                                glass_render::stroke_rounded(
                                    window,
                                    filled.inset(px(0.7)),
                                    radius,
                                    0.8,
                                    Color::WHITE.with_alpha(0.22),
                                    rubber_physics::StretchGeometry::default(),
                                );
                            }
                            glass_render::stroke_rounded(
                                window,
                                bounds.inset(px(0.7)),
                                radius,
                                0.8,
                                glow.with_alpha(0.4),
                                rubber_physics::StretchGeometry::default(),
                            );
                        },
                    )
                    .size_full(),
                ),
            )
            .when_some(label, |this, label| {
                this.child(
                    div()
                        .text_size(px(11.0))
                        .text_color(crate::surface::hsla_from(theme.muted))
                        .child(label),
                )
            })
    }
}

pub struct GlassProgressRing {
    value: f32,
    size: f32,
    stroke: f32,
    label: bool,
}

impl GlassProgressRing {
    pub fn new(value: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            size: 64.0,
            stroke: 6.0,
            label: true,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn stroke(mut self, stroke: f32) -> Self {
        self.stroke = stroke;
        self
    }

    pub fn label(mut self, label: bool) -> Self {
        self.label = label;
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let value = self.value;
        let size = self.size;
        let stroke = self.stroke;
        let rail = theme.rail;
        let fill = theme.fill;
        let text = theme.foreground;
        let label = self.label;
        let percent = format!("{}%", (value * 100.0).round() as i32);
        div()
            .relative()
            .w(px(size))
            .h(px(size))
            .child(
                canvas(
                    move |_, _, _| (),
                    move |bounds, _, window, _| {
                        let radius = f32::from(bounds.size.width) * 0.5 - stroke * 0.5;
                        let center = bounds.center();
                        let circle = Bounds {
                            origin: gpui::point(center.x - px(radius), center.y - px(radius)),
                            size: gpui::size(px(radius * 2.0), px(radius * 2.0)),
                        };
                        glass_render::stroke_rounded(
                            window,
                            circle,
                            radius,
                            stroke,
                            rail,
                            rubber_physics::StretchGeometry::default(),
                        );
                        let arc_points = (value * 64.0).round() as usize;
                        if arc_points > 0 {
                            let mut builder = gpui::PathBuilder::stroke(px(stroke));
                            for index in 0..=arc_points {
                                let t = (index as f32 / 64.0) * std::f32::consts::TAU
                                    - std::f32::consts::FRAC_PI_2;
                                let point = gpui::point(
                                    center.x + px(radius * t.cos()),
                                    center.y + px(radius * t.sin()),
                                );
                                if index == 0 {
                                    builder.move_to(point);
                                } else {
                                    builder.line_to(point);
                                }
                            }
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, crate::surface::hsla_from(fill));
                            }
                        }
                    },
                )
                .size_full(),
            )
            .when(label, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(crate::surface::hsla_from(text))
                        .child(percent),
                )
            })
    }
}

// ---------------------------------------------------------------------------
// Spinner
// ---------------------------------------------------------------------------

pub struct GlassSpinner {
    size: f32,
    angle: f32,
    ticking: bool,
    clock: Clock,
    subscribing: bool,
}

impl GlassSpinner {
    pub fn new() -> Self {
        Self {
            size: 18.0,
            angle: 0.0,
            ticking: false,
            clock: Clock::new(),
            subscribing: false,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Default for GlassSpinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for GlassSpinner {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        if !self.ticking {
            self.ticking = true;
            crate::start_ticker(window, cx, |this, cx| {
                let dt = this.clock.dt();
                this.angle =
                    (this.angle + dt * std::f32::consts::TAU * 0.8) % std::f32::consts::TAU;
                cx.notify();
                true
            });
        }
        let theme = theme(cx);
        let size = self.size;
        let angle = self.angle;
        let color = theme.muted;
        div().w(px(size)).h(px(size)).child(
            canvas(
                move |_, _, _| (),
                move |bounds, _, window, _| {
                    let center = bounds.center();
                    let radius = f32::from(bounds.size.width) * 0.5 - 2.0;
                    for index in 0..8 {
                        let t = angle + index as f32 / 8.0 * std::f32::consts::TAU;
                        let alpha = 0.18 + 0.82 * (index as f32 / 7.0);
                        let dot = Bounds {
                            origin: gpui::point(
                                center.x + px(radius * t.cos()) - px(1.4),
                                center.y + px(radius * t.sin()) - px(1.4),
                            ),
                            size: gpui::size(px(2.8), px(2.8)),
                        };
                        glass_render::fill_rounded(
                            window,
                            dot,
                            1.4,
                            color.with_alpha(alpha),
                            rubber_physics::StretchGeometry::default(),
                        );
                    }
                },
            )
            .size_full(),
        )
    }
}

// ---------------------------------------------------------------------------
// Page indicator, badge
// ---------------------------------------------------------------------------

pub struct GlassPageIndicator {
    count: usize,
    selected: usize,
}

impl GlassPageIndicator {
    pub fn new(count: usize, selected: usize) -> Self {
        Self {
            count,
            selected: selected.min(count.saturating_sub(1)),
        }
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .children((0..self.count).map(|index| {
                let active = index == self.selected;
                div()
                    .w(px(if active { 18.0 } else { 6.0 }))
                    .h(px(6.0))
                    .rounded(px(3.0))
                    .bg(crate::surface::hsla_from(if active {
                        theme.foreground
                    } else {
                        theme.muted.with_alpha(0.35)
                    }))
            }))
    }
}

pub struct GlassBadge {
    label: SharedString,
    color: Option<Color>,
}

impl GlassBadge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let background = self.color.unwrap_or(theme.fill);
        div()
            .flex()
            .items_center()
            .h(px(20.0))
            .px(px(8.0))
            .rounded(px(10.0))
            .bg(crate::surface::hsla_from(background.with_alpha(0.2)))
            .text_size(px(11.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(crate::surface::hsla_from(background))
            .child(self.label)
    }
}

// ---------------------------------------------------------------------------
// Range slider
// ---------------------------------------------------------------------------

pub struct GlassRangeSlider {
    id: SharedString,
    width: f32,
    low: f32,
    high: f32,
    lift: Spring,
    drag: DragGesture,
    active_thumb: usize,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_change: Option<RangeAction>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassRangeSlider {
    pub fn new(low: f32, high: f32) -> Self {
        Self {
            id: id("glass-range"),
            width: 280.0,
            low: low.min(high),
            high: high.max(low),
            lift: Spring::new(0.0, SpringConfig::new(2000.0, 80.0)),
            drag: DragGesture::new(3.0),
            active_thumb: 0,
            bounds: Rc::new(Cell::new(None)),
            on_change: None,
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn on_change(mut self, action: impl Fn(f32, f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    fn fraction_at(&self, x: Pixels) -> f32 {
        let Some(bounds) = self.bounds.get() else {
            return 0.0;
        };
        let width = f32::from(bounds.size.width);
        ((f32::from(x) - f32::from(bounds.origin.x) - 16.0) / (width - 32.0)).clamp(0.0, 1.0)
    }

    fn begin(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let f = self.fraction_at(position.x);
        self.active_thumb = if (f - self.low).abs() <= (f - self.high).abs() && f < self.high {
            0
        } else {
            1
        };
        self.drag.begin(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        self.lift.set_target(1.0);
        self.apply(f, window, cx);
        self.ensure_ticker(window, cx);
    }

    fn moved(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        self.drag.update(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        self.apply(self.fraction_at(position.x), window, cx);
    }

    fn finish(&mut self, _position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        let settle = self.drag.position;
        self.drag.release(settle, self.clock.now_seconds());
        self.lift.set_target(0.0);
        self.ensure_ticker(window, cx);
    }

    fn touch(&mut self, event: &TouchDragEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.phase {
            TouchPhase::Started => {
                let Some(bounds) = self.bounds.get() else {
                    return;
                };
                if !bounds.contains(&event.start_position) {
                    return;
                }
                window.prevent_default();
                self.begin(event.start_position, window, cx);
            }
            TouchPhase::Moved => {
                if self.drag.is_active() {
                    self.moved(event.position, window, cx);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.drag.is_active() {
                    let at = self.drag.position;
                    self.finish(gpui::point(px(at.x), px(at.y)), window, cx);
                }
            }
        }
    }

    fn apply(&mut self, f: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_thumb == 0 {
            self.low = f.min(self.high);
        } else {
            self.high = f.max(self.low);
        }
        if let Some(action) = self.on_change.clone() {
            action(self.low, self.high, window, &mut *cx);
        }
        cx.notify();
    }

    fn ensure_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        crate::start_ticker(window, cx, |this, cx| {
            let dt = this.clock.dt();
            this.lift.step(dt);
            cx.notify();
            let keep = !this.lift.is_settled() || this.drag.is_active();
            if !keep {
                this.ticking = false;
            }
            keep
        });
    }
}

impl Render for GlassRangeSlider {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let low = self.low;
        let high = self.high;
        let lift = self.lift.value;
        let width = self.width;
        let bounds = self.bounds.clone();
        let bounds_for_paint = bounds.clone();
        let entity = cx.entity();
        let active = self.drag.is_active() || !self.lift.is_settled();
        div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .w(px(width))
            .h(px(40.0))
            .child(
                canvas(
                    move |b, _, _| {
                        bounds_for_paint.set(Some(b));
                    },
                    move |bounds, _, window, _| {
                        let w = f32::from(bounds.size.width);
                        let center_y = bounds.center().y;
                        let track = Bounds {
                            origin: gpui::point(bounds.origin.x + px(16.0), center_y - px(3.0)),
                            size: gpui::size(px(w - 32.0), px(6.0)),
                        };
                        glass_render::fill_rounded(
                            window,
                            track,
                            3.0,
                            theme.rail,
                            rubber_physics::StretchGeometry::default(),
                        );
                        glass_render::stroke_rounded(
                            window,
                            track.inset(px(0.6)),
                            3.0,
                            0.8,
                            theme.edge.with_alpha(0.35),
                            rubber_physics::StretchGeometry::default(),
                        );
                        let left = 16.0 + low * (w - 32.0);
                        let right = 16.0 + high * (w - 32.0);
                        if right > left {
                            let fill = Bounds {
                                origin: gpui::point(bounds.origin.x + px(left), center_y - px(3.0)),
                                size: gpui::size(px(right - left), px(6.0)),
                            };
                            glass_render::fill_rounded(
                                window,
                                fill,
                                3.0,
                                theme.fill,
                                rubber_physics::StretchGeometry::default(),
                            );
                            glass_render::stroke_rounded(
                                window,
                                fill.inset(px(0.7)),
                                3.0,
                                0.8,
                                Color::WHITE.with_alpha(0.22),
                                rubber_physics::StretchGeometry::default(),
                            );
                        }
                        // Held, the track reads thicker under the whole range,
                        // the same magnified band the single slider shows.
                        if lift > 0.001 {
                            let band_h = 6.0 + 3.0 * lift;
                            let band = Bounds {
                                origin: gpui::point(
                                    bounds.origin.x + px(16.0),
                                    center_y - px(band_h * 0.5),
                                ),
                                size: gpui::size(px(w - 32.0), px(band_h)),
                            };
                            glass_render::fill_rounded(
                                window,
                                band,
                                band_h * 0.5,
                                theme.rail.with_alpha(0.5 * lift),
                                rubber_physics::StretchGeometry::default(),
                            );
                        }
                        for (index, f) in [low, high].into_iter().enumerate() {
                            let x = 16.0 + f * (w - 32.0);
                            let tw = 24.0 + 10.0 * lift;
                            let th = 18.0 + 9.0 * lift;
                            let thumb = Bounds {
                                origin: gpui::point(
                                    bounds.origin.x + px(x - tw * 0.5),
                                    center_y - px(th * 0.5),
                                ),
                                size: gpui::size(px(tw), px(th)),
                            };
                            // While held, the thumbs become clear lenses rather
                            // than white discs, so the selected range stays
                            // readable through them.
                            crate::surface::paint_thumb(
                                window,
                                thumb,
                                lift,
                                theme.fill,
                                theme.shadow.with_alpha(0.20),
                            );
                            let _ = index;
                        }
                        if active {
                            crate::install_pointer_drag(
                                window,
                                entity.clone(),
                                Self::moved,
                                Self::finish,
                            );
                        }
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.begin(event.position, window, cx)
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.moved(event.position, window, cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.finish(event.position, window, cx)
                }),
            )
            .child({
                let entity = cx.entity();
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _cx| {
                        crate::install_touch_listener(window, entity.clone(), Self::touch);
                    },
                )
                .absolute()
                .inset_0()
            })
    }
}

// ---------------------------------------------------------------------------
// Knob
// ---------------------------------------------------------------------------

pub struct GlassKnob {
    id: SharedString,
    value: f32,
    size: f32,
    lift: Spring,
    drag: DragGesture,
    start_y: f32,
    start_value: f32,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_change: Option<ValueAction>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassKnob {
    pub fn new(value: f32) -> Self {
        Self {
            id: id("glass-knob"),
            value: value.clamp(0.0, 1.0),
            size: 68.0,
            lift: Spring::new(0.0, SpringConfig::new(1800.0, 70.0)),
            drag: DragGesture::new(1.0),
            start_y: 0.0,
            start_value: 0.0,
            bounds: Rc::new(Cell::new(None)),
            on_change: None,
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn on_change(mut self, action: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    fn begin(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.start_y = f32::from(position.y);
        self.start_value = self.value;
        self.drag.begin(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        self.lift.set_target(1.0);
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn moved(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        self.drag.update(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        let next =
            (self.start_value - (f32::from(position.y) - self.start_y) / 160.0).clamp(0.0, 1.0);
        if (next - self.value).abs() > 0.0001 {
            self.value = next;
            if let Some(action) = self.on_change.clone() {
                action(next, window, &mut *cx);
            }
            cx.notify();
        }
    }

    fn finish(&mut self, _position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        let settle = self.drag.position;
        self.drag.release(settle, self.clock.now_seconds());
        self.lift.set_target(0.0);
        self.ensure_ticker(window, cx);
    }

    fn touch(&mut self, event: &TouchDragEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.phase {
            TouchPhase::Started => {
                let Some(bounds) = self.bounds.get() else {
                    return;
                };
                if !bounds.contains(&event.start_position) {
                    return;
                }
                window.prevent_default();
                self.begin(event.start_position, window, cx);
            }
            TouchPhase::Moved => {
                if self.drag.is_active() {
                    self.moved(event.position, window, cx);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.drag.is_active() {
                    let at = self.drag.position;
                    self.finish(gpui::point(px(at.x), px(at.y)), window, cx);
                }
            }
        }
    }

    fn ensure_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        crate::start_ticker(window, cx, |this, cx| {
            let dt = this.clock.dt();
            this.lift.step(dt);
            cx.notify();
            let keep = !this.lift.is_settled() || this.drag.is_active();
            if !keep {
                this.ticking = false;
            }
            keep
        });
    }
}

impl Render for GlassKnob {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let value = self.value;
        let lift = self.lift.value;
        let size = self.size;
        let bounds = self.bounds.clone();
        let paint_bounds = bounds.clone();
        let entity = cx.entity();
        let active = self.drag.is_active() || !self.lift.is_settled();
        div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .w(px(size))
            .h(px(size))
            .child(
                canvas(
                    move |b, _, _| paint_bounds.set(Some(b)),
                    move |bounds, _, window, _| {
                        let radius = f32::from(bounds.size.width) * 0.5;
                        let center = bounds.center();
                        glass_render::fill_rounded(
                            window,
                            bounds,
                            radius,
                            theme.rail,
                            rubber_physics::StretchGeometry::default(),
                        );
                        let inner = bounds.inset(px(4.0));
                        let glass =
                            GlassPaint::new(theme.glass_recipe(), theme.mode).radius(radius - 4.0);
                        glass_render::paint_glass(
                            window,
                            inner,
                            &glass,
                            &glass_render::PreparedGlass::default(),
                        );
                        let angle =
                            -std::f32::consts::FRAC_PI_2 + value * std::f32::consts::TAU * 0.75;
                        let mut builder = gpui::PathBuilder::stroke(px(3.0));
                        builder.move_to(center);
                        builder.line_to(gpui::point(
                            center.x + px((radius - 12.0) * angle.cos()),
                            center.y + px((radius - 12.0) * angle.sin()),
                        ));
                        if let Ok(path) = builder.build() {
                            window.paint_path(path, crate::surface::hsla_from(theme.fill));
                        }
                        if lift > 0.001 {
                            glass_render::stroke_rounded(
                                window,
                                bounds.inset(px(2.0)),
                                radius - 2.0,
                                1.0,
                                Color::WHITE.with_alpha(0.2 * lift),
                                rubber_physics::StretchGeometry::default(),
                            );
                        }
                        if active {
                            crate::install_pointer_drag(
                                window,
                                entity.clone(),
                                Self::moved,
                                Self::finish,
                            );
                        }
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.begin(event.position, window, cx)
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.moved(event.position, window, cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.finish(event.position, window, cx)
                }),
            )
            .child({
                let entity = cx.entity();
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _cx| {
                        crate::install_touch_listener(window, entity.clone(), Self::touch);
                    },
                )
                .absolute()
                .inset_0()
            })
    }
}

// ---------------------------------------------------------------------------
// Rating and colour swatches
// ---------------------------------------------------------------------------

pub struct GlassRating {
    id: SharedString,
    value: usize,
    max: usize,
    on_change: Option<IndexAction>,
    subscribing: bool,
}

impl GlassRating {
    pub fn new(value: usize) -> Self {
        Self {
            id: id("glass-rating"),
            value: value.min(5),
            max: 5,
            on_change: None,
            subscribing: false,
        }
    }

    pub fn max(mut self, max: usize) -> Self {
        self.max = max.max(1);
        self.value = self.value.min(self.max);
        self
    }

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl Render for GlassRating {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let entity = cx.entity();
        div()
            .id(ElementId::Name(self.id.clone()))
            .flex()
            .items_center()
            .gap(px(2.0))
            .children((1..=self.max).map(|star| {
                let filled = star <= self.value;
                let entity = entity.clone();
                div()
                    .cursor_pointer()
                    .text_size(px(22.0))
                    .text_color(crate::surface::hsla_from(if filled {
                        Color::hex(0xffb01e)
                    } else {
                        theme.muted.with_alpha(0.35)
                    }))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        entity.update(cx, |this, cx| {
                            this.value = star;
                            if let Some(action) = this.on_change.clone() {
                                action(star, window, &mut *cx);
                            }
                            cx.notify();
                        });
                    })
                    .child(if filled { "★" } else { "☆" })
            }))
    }
}

pub struct GlassColorSwatches {
    id: SharedString,
    colors: Vec<Color>,
    selected: usize,
    on_change: Option<IndexAction>,
    subscribing: bool,
}

impl GlassColorSwatches {
    pub fn new(colors: Vec<Color>, selected: usize) -> Self {
        let selected = selected.min(colors.len().saturating_sub(1));
        Self {
            id: id("glass-swatches"),
            colors,
            selected,
            on_change: None,
            subscribing: false,
        }
    }

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

impl Render for GlassColorSwatches {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let entity = cx.entity();
        div()
            .id(ElementId::Name(self.id.clone()))
            .flex()
            .items_center()
            .gap(px(8.0))
            .children(
                self.colors
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, color)| {
                        let selected = index == self.selected;
                        let entity = entity.clone();
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(26.0))
                            .rounded_full()
                            .bg(crate::surface::hsla_from(color))
                            .when(selected, |this| {
                                this.border_2().border_color(crate::surface::hsla_from(
                                    theme.foreground.with_alpha(0.7),
                                ))
                            })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.selected = index;
                                    if let Some(action) = this.on_change.clone() {
                                        action(index, window, &mut *cx);
                                    }
                                    cx.notify();
                                });
                            })
                    }),
            )
    }
}

/// A group of small glass buttons. For the public API this is the segmented
/// control with a narrower slot: same track, thumb, lens and spring.
pub type GlassButtonGroup = crate::segmented::GlassSegmentedControl;
