//! GLISSE's glass button.
//!
//! The button grows to 1.04 while pressed, pulls from its anchor after a 3 pt
//! dead zone, and returns on a spring. The pull only rewrites the glass path:
//! the layout box, label and hit target never move.

use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_render::GlassPaint;
use glass_theme::{ButtonVariant, Color, ControlSize, Theme};
use gpui::{
    App, Bounds, Context, ElementId, FontWeight, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Styled,
    TouchDragEvent, TouchPhase, Window, canvas, div, prelude::*, px,
};
use liquid_interaction::StretchGesture;
use rubber_physics::{PressModel, PressPhase, StretchParams, Vec2};

use crate::{Action, Clock, GlassThemeGlobal, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct GlassButton {
    id: SharedString,
    label: SharedString,
    icon: Option<SharedString>,
    icon_only: bool,
    variant: ButtonVariant,
    tint: Option<Color>,
    size: ControlSize,
    disabled: bool,
    loading: bool,
    on_action: Option<Action>,
    press: PressModel,
    stretch: StretchGesture,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    clock: Clock,
    ticking: bool,
    hovering: bool,
    subscribing: bool,
}

impl GlassButton {
    pub fn new(label: impl Into<SharedString>) -> Self {
        let label = label.into();
        let id = SharedString::from(format!(
            "glass-button-{}",
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        Self {
            id,
            label,
            icon: None,
            icon_only: false,
            variant: ButtonVariant::Glass,
            tint: None,
            size: ControlSize::Large,
            disabled: false,
            loading: false,
            on_action: None,
            press: PressModel::default(),
            stretch: StretchGesture::new(StretchParams::default()),
            bounds: Rc::new(Cell::new(None)),
            clock: Clock::new(),
            ticking: false,
            hovering: false,
            subscribing: false,
        }
    }

    pub fn icon_only(icon: impl Into<SharedString>) -> Self {
        let mut button = Self::new("");
        button.icon = Some(icon.into());
        button.icon_only = true;
        button
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = Some(tint);
        self
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Accepts a plain closure; it is boxed once, not per frame.
    pub fn on_action(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(action));
        self
    }

    pub fn action(mut self, action: Action) -> Self {
        self.on_action = Some(action);
        self
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.bounds.get()
    }

    /// Acceptance-harness introspection: pressed phase, current strain, glow.
    pub fn debug_state(&self) -> (bool, f32, f32) {
        (
            self.press.phase != PressPhase::Idle,
            self.stretch.geometry.strain,
            self.press.glow,
        )
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    fn subscribe_theme(&mut self, cx: &mut Context<Self>) {
        if self.subscribing {
            return;
        }
        self.subscribing = true;
        let _ = cx.observe_global::<GlassThemeGlobal>(|_, cx| cx.notify());
    }

    fn ensure_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        crate::start_ticker(window, cx, |this, cx| {
            let dt = this.clock.dt();
            this.press.step(dt);
            this.stretch.step(dt);
            cx.notify();
            let keep = this.press.is_animating() || this.stretch.is_animating();
            if !keep {
                this.ticking = false;
            }
            keep
        });
    }

    fn normalized(&self, position: Point<Pixels>) -> Option<Vec2> {
        let bounds = self.bounds.get()?;
        let width: f32 = bounds.size.width.into();
        let height: f32 = bounds.size.height.into();
        if width <= 1.0 || height <= 1.0 {
            return None;
        }
        Some(Vec2::new(
            (f32::from(position.x) - f32::from(bounds.origin.x)) / width,
            (f32::from(position.y) - f32::from(bounds.origin.y)) / height,
        ))
    }

    fn pointer_down(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || self.stretch.drag.is_active() {
            return;
        }
        let Some(bounds) = self.bounds.get() else {
            return;
        };
        let size = Vec2::new(f32::from(bounds.size.width), f32::from(bounds.size.height));
        let Some(center) = self.normalized(position) else {
            return;
        };
        let t = self.clock.now_seconds();
        self.stretch.begin(
            size,
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            t,
        );
        self.press.press(center);
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn pointer_move(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || self.press.phase != PressPhase::Pressed {
            return;
        }
        let t = self.clock.now_seconds();
        if let Some(center) = self.normalized(position) {
            self.press.track(center);
        }
        self.stretch
            .update(Vec2::new(f32::from(position.x), f32::from(position.y)), t);
        cx.notify();
    }

    fn pointer_up(
        &mut self,
        _position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || !self.stretch.drag.is_active() {
            return;
        }
        let t = self.clock.now_seconds();
        let settle = self.stretch.drag.position;
        let release = self.stretch.release(settle, t);
        self.press.release();
        if release.distance <= 3.0 && !self.loading {
            if let Some(action) = self.on_action.clone() {
                action(window, &mut *cx);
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
                self.pointer_down(event.start_position, window, cx);
            }
            TouchPhase::Moved => {
                if self.stretch.drag.is_active() {
                    self.pointer_move(event.position, window, cx);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.stretch.drag.is_active() {
                    // Ended position is not reliable on every platform; use
                    // the last moved sample so a drag commits where it ended.
                    let at = self.stretch.drag.position;
                    self.pointer_up(gpui::point(px(at.x), px(at.y)), window, cx);
                }
            }
        }
    }

    fn release_elsewhere(&mut self, cx: &mut Context<Self>) {
        if self.press.phase == PressPhase::Idle {
            return;
        }
        let t = self.clock.now_seconds();
        let position = Vec2::new(
            f32::from(self.bounds.get().map(|b| b.center().x).unwrap_or(px(0.0))),
            f32::from(self.bounds.get().map(|b| b.center().y).unwrap_or(px(0.0))),
        );
        self.stretch.release(position, t);
        self.press.release();
        cx.notify();
    }

    fn render_glass(&self, theme: &Theme, stretch: rubber_physics::StretchGeometry) -> GlassPaint {
        let mut recipe = theme.button_recipe(self.variant, self.tint);
        if self.variant == ButtonVariant::Tinted {
            if let Some(tint) = self.tint {
                recipe.label = tint;
            }
        }
        let active = self.hovering || self.press.phase == PressPhase::Pressed;
        GlassPaint::new(recipe, theme.mode)
            .capsule()
            .pressed(active)
            .stretch(stretch)
            .glow(self.press.glow_center, self.press.glow)
    }
}

impl Render for GlassButton {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        let theme = theme(cx);
        let mut geometry = self.stretch.geometry;
        let s = self.press.scale.value;
        geometry.scale_along *= s;
        geometry.scale_across *= s;
        let paint = self.render_glass(&theme, geometry);
        let (height, padding, font) = theme.control_size(self.size);
        let color = if self.variant == ButtonVariant::Tinted {
            self.tint.unwrap_or(theme.foreground)
        } else if matches!(
            self.variant,
            ButtonVariant::Filled | ButtonVariant::Destructive
        ) {
            Color::WHITE
        } else {
            theme.foreground
        };

        let mut root = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .h(px(height))
            .child(crate::surface::GlassSurface { paint }.layer(self.bounds.clone()));

        // The glass path translates toward the pull. Carry the label/icon by
        // the same damped amount so it stays centred in the material; the
        // layout box and hit target remain exactly where they were.
        let shift = geometry.deform(rubber_physics::Vec2::ZERO);
        let mut content = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .left(px(shift.x))
            .top(px(shift.y));

        if self.icon_only {
            root = root.w(px(height)).px(px(0.0));
        } else {
            root = root.px(px(padding));
        }

        if self.disabled {
            root = root.opacity(0.42);
        }

        let content_color = color;
        if self.loading {
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(16.0))
                    .text_size(px(13.0))
                    .text_color(crate::surface::hsla_from(content_color))
                    .child("◌"),
            );
        } else if let Some(icon) = &self.icon {
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(if self.icon_only { 20.0 } else { 16.0 }))
                    .text_color(crate::surface::hsla_from(content_color))
                    .child(icon.clone()),
            );
        }
        if !self.icon_only && !self.label.is_empty() {
            content = content.child(
                div()
                    .text_size(px(font))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(crate::surface::hsla_from(content_color))
                    .child(self.label.clone()),
            );
        }
        root = root.child(content);

        if !self.disabled {
            root = root
                .cursor_pointer()
                .on_hover(cx.listener(|this, hovered, _, cx| {
                    if this.hovering != *hovered {
                        this.hovering = *hovered;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        this.pointer_down(event.position, window, cx)
                    }),
                )
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                    this.pointer_move(event.position, window, cx)
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseUpEvent, window, cx| {
                        this.pointer_up(event.position, window, cx)
                    }),
                );
        }

        if self.stretch.drag.is_active() || self.press.phase != PressPhase::Idle {
            let entity = cx.entity();
            root = root.child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _cx| {
                        crate::install_pointer_drag(
                            window,
                            entity.clone(),
                            Self::pointer_move,
                            Self::pointer_up,
                        );
                    },
                )
                .absolute()
                .inset_0(),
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

        let _ = window;
        root
    }
}

impl GlassButton {
    /// Called by a parent when a pointer is released outside the button.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.release_elsewhere(cx);
    }
}
