//! GLISSE's switch: a white knob that lifts into a lens, over a track that
//! swells and bends beneath it while held.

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

use crate::{BoolAction, Clock, GlassThemeGlobal, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const WIDTH: f32 = 62.0;
const HEIGHT: f32 = 26.0;
const THUMB_W: f32 = 34.0;
const THUMB_H: f32 = 22.0;
const INSET: f32 = 2.0;

pub struct GlassSwitch {
    id: SharedString,
    checked: bool,
    disabled: bool,
    on_change: Option<BoolAction>,
    position: Spring,
    lift: Spring,
    drag: DragGesture,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassSwitch {
    pub fn new(checked: bool) -> Self {
        Self {
            id: SharedString::from(format!(
                "glass-switch-{}",
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            )),
            checked,
            disabled: false,
            on_change: None,
            position: Spring::new(
                if checked { 1.0 } else { 0.0 },
                SpringConfig::new(1000.0, 80.0),
            ),
            lift: Spring::new(0.0, SpringConfig::new(2000.0, 80.0)),
            drag: DragGesture::new(3.0),
            bounds: Rc::new(Cell::new(None)),
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self.position.snap_to(if checked { 1.0 } else { 0.0 });
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, action: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    pub fn set_checked(&mut self, checked: bool, cx: &mut Context<Self>) {
        if self.checked == checked {
            return;
        }
        self.checked = checked;
        self.position.set_target(if checked { 1.0 } else { 0.0 });
        cx.notify();
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn debug_state(&self) -> (bool, f32, f32) {
        (self.checked, self.position.value, self.lift.value)
    }

    fn ensure_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        crate::start_ticker(window, cx, |this, cx| {
            let dt = this.clock.dt();
            this.position.step(dt);
            this.lift.step(dt);
            cx.notify();
            let keep =
                !this.position.is_settled() || !this.lift.is_settled() || this.drag.is_active();
            if !keep {
                this.ticking = false;
            }
            keep
        });
    }

    fn fraction_at(&self, x: Pixels) -> f32 {
        let Some(bounds) = self.bounds.get() else {
            return 0.0;
        };
        let travel = WIDTH - INSET * 2.0 - THUMB_W;
        let x = f32::from(x) - f32::from(bounds.origin.x) - INSET - THUMB_W * 0.5;
        (x / travel).clamp(0.0, 1.0)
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
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn moved(&mut self, position: Point<Pixels>, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() || self.disabled {
            return;
        }
        self.drag.update(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        self.position.set_target(self.fraction_at(position.x));
        cx.notify();
    }

    fn finish(&mut self, _position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() || self.disabled {
            return;
        }
        let settle = self.drag.position;
        let velocity = self.drag.velocity.velocity();
        let release = self.drag.release(settle, self.clock.now_seconds());
        let tap = release.distance <= 3.0;
        let next = if tap {
            !self.checked
        } else {
            let projected = self.fraction_at(px(settle.x)) + velocity.x / 900.0;
            projected >= 0.5
        };
        let changed = next != self.checked;
        self.checked = next;
        self.position.set_target(if next { 1.0 } else { 0.0 });
        self.lift.set_target(0.0);
        if changed {
            if let Some(action) = self.on_change.clone() {
                action(next, window, &mut *cx);
            }
        }
        self.ensure_ticker(window, cx);
        cx.notify();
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
struct SwitchDraw {
    theme: Theme,
    pos: f32,
    lift: f32,
    active: bool,
}

fn paint_switch(bounds: Bounds<Pixels>, draw: &SwitchDraw, window: &mut Window) {
    let theme = &draw.theme;
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    let radius = height * 0.5;
    let pos = draw.pos.clamp(0.0, 1.0);
    let lift = draw.lift.clamp(0.0, 1.0);
    let center_y = bounds.center().y;

    let track = Bounds {
        origin: gpui::point(bounds.origin.x, center_y - px(HEIGHT * 0.5)),
        size: gpui::size(px(width), px(HEIGHT)),
    };
    glass_render::fill_rounded(
        window,
        track,
        radius,
        theme.track,
        rubber_physics::StretchGeometry::default(),
    );
    if pos > 0.001 {
        glass_render::fill_rounded(
            window,
            track,
            radius,
            theme.on.with_alpha(pos),
            rubber_physics::StretchGeometry::default(),
        );
    }
    glass_render::stroke_rounded(
        window,
        track.inset(px(1.0)),
        (radius - 1.0).max(0.0),
        1.2,
        theme.edge.with_alpha(0.45),
        rubber_physics::StretchGeometry::default(),
    );

    // Held, the track swells under the lens as if magnified. It is a painted
    // band, not a sample of the page.
    if lift > 0.001 {
        let band_h = 10.0 + 9.0 * lift;
        let band = Bounds {
            origin: gpui::point(bounds.origin.x, center_y - px(band_h * 0.5)),
            size: gpui::size(px(width), px(band_h)),
        };
        glass_render::fill_rounded(
            window,
            band,
            band_h * 0.5,
            theme.track.with_alpha(0.45 * lift),
            rubber_physics::StretchGeometry::default(),
        );
    }

    if lift > 0.001 {
        let rim = track.dilate(px(1.0));
        glass_render::stroke_rounded(
            window,
            rim,
            radius + 1.0,
            0.8,
            Color::WHITE.with_alpha(0.18 * lift),
            rubber_physics::StretchGeometry::default(),
        );
    }
}

/// The switch thumb lives on its own larger canvas so it can actually leave
/// the 26 pt track while held. The old in-track canvas clipped it at the
/// track edge, which made the lens read as a wider pill rather than a floating
/// piece of glass.
fn paint_switch_thumb(bounds: Bounds<Pixels>, draw: &SwitchDraw, window: &mut Window) {
    const PAD: f32 = 12.0;
    let theme = &draw.theme;
    let pos = draw.pos.clamp(0.0, 1.0);
    let lift = draw.lift.clamp(0.0, 1.0);
    let travel = WIDTH - INSET * 2.0 - THUMB_W;
    let center_x = f32::from(bounds.origin.x) + PAD + INSET + pos * travel + THUMB_W * 0.5;
    let center_y = bounds.center().y;
    let scale = 1.0 + 0.45 * lift;
    let thumb_w = THUMB_W * scale;
    let thumb_h = THUMB_H * scale;
    let thumb = Bounds {
        origin: gpui::point(px(center_x - thumb_w * 0.5), center_y - px(thumb_h * 0.5)),
        size: gpui::size(px(thumb_w), px(thumb_h)),
    };
    crate::surface::paint_thumb(
        window,
        thumb,
        lift,
        if pos > 0.5 { theme.on } else { theme.muted },
        theme.shadow.with_alpha(0.38),
    );
}

impl Render for GlassSwitch {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        let theme = theme(cx);
        let draw = SwitchDraw {
            theme,
            pos: self.position.value,
            lift: self.lift.value,
            active: self.drag.is_active() || !self.lift.is_settled(),
        };
        let entity = cx.entity();
        let switch_bounds = self.bounds.clone();
        let thumb_draw = draw.clone();

        let mut root = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .child(
                canvas(
                    move |bounds, _window, _cx| {
                        switch_bounds.set(Some(bounds));
                        draw
                    },
                    move |bounds, draw, window, _cx| {
                        paint_switch(bounds, &draw, window);
                        if draw.active {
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
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        paint_switch_thumb(bounds, &thumb_draw, window);
                    },
                )
                .absolute()
                .left(px(-12.0))
                .top(px(-12.0))
                .w(px(WIDTH + 24.0))
                .h(px(HEIGHT + 24.0)),
            );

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
