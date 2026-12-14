//! GLISSE's slider: a thick track, a white thumb that lifts into a lens, and
//! a magnified band of track seen through it.

use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_theme::{Color, Theme};
use gpui::{
    App, Bounds, Context, ElementId, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Styled, TouchDragEvent,
    TouchPhase, Window, canvas, div, prelude::*, px,
};
use liquid_interaction::DragGesture;
use rubber_physics::{Spring, SpringConfig, Vec2};

use crate::{Clock, GlassThemeGlobal, ValueAction, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const HEIGHT: f32 = 40.0;
const INSET: f32 = 16.0;
const TRACK_H: f32 = 6.0;

pub struct GlassSlider {
    id: SharedString,
    width: f32,
    fluid: bool,
    compact: bool,
    inset: f32,
    min: f32,
    max: f32,
    step: f32,
    value: f32,
    disabled: bool,
    on_change: Option<ValueAction>,
    lift: Spring,
    drag: DragGesture,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassSlider {
    pub fn new(value: f32) -> Self {
        Self {
            id: SharedString::from(format!(
                "glass-slider-{}",
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            )),
            width: 320.0,
            fluid: false,
            compact: false,
            inset: INSET,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            value,
            disabled: false,
            on_change: None,
            lift: Spring::new(0.0, SpringConfig::new(2000.0, 80.0)),
            drag: DragGesture::new(3.0),
            bounds: Rc::new(Cell::new(None)),
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(80.0);
        self
    }

    /// Fill the parent's width instead of using a fixed track width.
    pub fn fluid(mut self) -> Self {
        self.fluid = true;
        self
    }

    /// Use the same 24 x 18 handle as the range slider. The gallery turns
    /// this on for the Volume example so a slider and a range read as one
    /// control family; the uncoupled GLISSE slider keeps its 36 x 24 thumb.
    pub fn compact_thumb(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Inset of the track from the control's edges. GLISSE's default is 16 pt,
    /// which leaves room for the lifted thumb; a settings row that already has
    /// its own padding can use 0 so the track meets the row.
    pub fn track_inset(mut self, inset: f32) -> Self {
        self.inset = inset.max(0.0);
        self
    }

    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max.max(min + 0.0001);
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step.max(0.0001);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, action: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn set_value(&mut self, value: f32, cx: &mut Context<Self>) {
        self.value = self.quantize(value);
        cx.notify();
    }

    fn quantize(&self, value: f32) -> f32 {
        let clamped = value.clamp(self.min, self.max);
        if self.step <= 0.0 {
            return clamped;
        }
        let steps = ((clamped - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    fn progress(&self) -> f32 {
        (self.value - self.min) / (self.max - self.min).max(0.0001)
    }

    fn set_from_pointer(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = self.bounds.get() else {
            return;
        };
        let width = f32::from(bounds.size.width);
        let x = f32::from(position.x) - f32::from(bounds.origin.x);
        let travel = (width - self.inset * 2.0).max(1.0);
        let progress = ((x - self.inset) / travel).clamp(0.0, 1.0);
        let next = self.quantize(self.min + progress * (self.max - self.min));
        if (next - self.value).abs() > f32::EPSILON {
            self.value = next;
            if let Some(action) = self.on_change.clone() {
                action(next, window, &mut *cx);
            }
            cx.notify();
        }
    }

    fn begin(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        self.drag.begin(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        self.lift.set_target(1.0);
        self.set_from_pointer(position, window, cx);
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn moved(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() || self.disabled {
            return;
        }
        self.drag.update(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        self.set_from_pointer(position, window, cx);
    }

    fn finish(&mut self, _position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() || self.disabled {
            return;
        }
        let settle = self.drag.position;
        self.set_from_pointer(gpui::point(px(settle.x), px(settle.y)), window, cx);
        self.drag.release(settle, self.clock.now_seconds());
        self.lift.set_target(0.0);
        self.ensure_ticker(window, cx);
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
                self.begin(event.start_position, window, cx);
            }
            TouchPhase::Moved => {
                if self.drag.is_active() {
                    self.moved(event.position, window, cx);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.drag.is_active() {
                    // Ended position is not reliable on every platform; use
                    // the last moved sample so a drag commits where it ended.
                    let at = self.drag.position;
                    self.finish(gpui::point(px(at.x), px(at.y)), window, cx);
                }
            }
        }
    }

    fn subscribe_theme(&mut self, cx: &mut Context<Self>) {
        if self.subscribing {
            return;
        }
        self.subscribing = true;
        let _ = cx.observe_global::<GlassThemeGlobal>(|_, cx| cx.notify());
    }
}

#[derive(Clone)]
struct SliderDraw {
    theme: Theme,
    progress: f32,
    lift: f32,
    value: f32,
    inset: f32,
    compact: bool,
}

fn paint_slider(bounds: Bounds<Pixels>, draw: &SliderDraw, window: &mut Window) {
    let theme = &draw.theme;
    let width = f32::from(bounds.size.width);
    let center_y = bounds.center().y;
    let lift = draw.lift.clamp(0.0, 1.0);
    let progress = draw.progress.clamp(0.0, 1.0);
    let inset = draw.inset;

    let track = Bounds {
        origin: gpui::point(bounds.origin.x + px(inset), center_y - px(TRACK_H * 0.5)),
        size: gpui::size(px((width - inset * 2.0).max(1.0)), px(TRACK_H)),
    };
    glass_render::fill_rounded(
        window,
        track,
        TRACK_H * 0.5,
        theme.rail,
        rubber_physics::StretchGeometry::default(),
    );
    glass_render::stroke_rounded(
        window,
        track.inset(px(0.6)),
        TRACK_H * 0.5,
        0.8,
        theme.edge.with_alpha(0.35),
        rubber_physics::StretchGeometry::default(),
    );

    let thumb_center_x = f32::from(track.origin.x) + (width - inset * 2.0) * progress;
    let fill_right = (thumb_center_x - f32::from(track.origin.x)).max(0.0);
    if fill_right > 1.0 {
        let fill = Bounds {
            origin: track.origin,
            size: gpui::size(px(fill_right), px(TRACK_H)),
        };
        glass_render::fill_rounded(
            window,
            fill,
            TRACK_H * 0.5,
            theme.fill,
            rubber_physics::StretchGeometry::default(),
        );
        glass_render::stroke_rounded(
            window,
            fill.inset(px(0.7)),
            TRACK_H * 0.5,
            0.8,
            Color::WHITE.with_alpha(0.22),
            rubber_physics::StretchGeometry::default(),
        );
    }

    // Lifted, the track between the caps reads thicker, as if magnified.
    if lift > 0.001 {
        let band_h = TRACK_H + 3.0 * lift;
        let band = Bounds {
            origin: gpui::point(track.origin.x, center_y - px(band_h * 0.5)),
            size: gpui::size(track.size.width, px(band_h)),
        };
        glass_render::fill_rounded(
            window,
            band,
            band_h * 0.5,
            theme.rail.with_alpha(0.5 * lift),
            rubber_physics::StretchGeometry::default(),
        );
    }

    let (base_w, base_h, grown_w, grown_h) = if draw.compact {
        (24.0, 18.0, 34.0, 27.0)
    } else {
        (36.0, 24.0, 50.0, 36.0)
    };
    let thumb_w = base_w + (grown_w - base_w) * lift;
    let thumb_h = base_h + (grown_h - base_h) * lift;
    let thumb = Bounds {
        origin: gpui::point(
            px(thumb_center_x - thumb_w * 0.5),
            center_y - px(thumb_h * 0.5),
        ),
        size: gpui::size(px(thumb_w), px(thumb_h)),
    };
    crate::surface::paint_thumb(
        window,
        thumb,
        lift,
        theme.fill,
        theme.shadow.with_alpha(0.22),
    );

    let _ = draw.value;
}

impl Render for GlassSlider {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        let theme = theme(cx);
        let draw = SliderDraw {
            theme,
            progress: self.progress(),
            lift: self.lift.value,
            value: self.value,
            inset: self.inset,
            compact: self.compact,
        };
        let bounds_cell = self.bounds.clone();
        let width = self.width;
        let entity = cx.entity();
        let active = self.drag.is_active() || !self.lift.is_settled();

        let mut root = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .h(px(HEIGHT))
            .child(
                canvas(
                    move |bounds, _window, _cx| {
                        bounds_cell.set(Some(bounds));
                        draw
                    },
                    move |bounds, draw, window, _cx| {
                        paint_slider(bounds, &draw, window);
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
            );

        if self.fluid {
            root = root.w_full();
        } else {
            root = root.w(px(width));
        }

        if self.disabled {
            root = root.opacity(0.35);
        } else {
            root = root
                .cursor_pointer()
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
                );
        }
        let touch_entity = cx.entity();
        root = root.child(
            canvas(
                |_, _, _| (),
                move |_, _, window, _cx| {
                    crate::install_touch_listener(window, touch_entity.clone(), Self::touch);
                },
            )
            .absolute()
            .inset_0(),
        );

        root
    }
}
