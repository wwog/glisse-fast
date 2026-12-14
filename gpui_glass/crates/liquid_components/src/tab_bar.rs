//! GLISSE's tab bar: selection springs between labels, follows a drag, and
//! lifts into a dispersion lens. It is a selection control, not a menu.

use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_render::{GlassPaint, glass_element_capturing};
use glass_theme::Theme;
use gpui::{
    App, Bounds, Context, ElementId, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Styled, TouchDragEvent,
    TouchPhase, Window, canvas, div, prelude::*, px,
};
use liquid_interaction::DragGesture;
use rubber_physics::{SnapConfig, Spring, SpringConfig, Vec2, snap_index, velocity_squash};

use crate::{Clock, GlassThemeGlobal, IndexAction, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct GlassTab {
    pub label: SharedString,
    pub icon: Option<SharedString>,
}

impl GlassTab {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

impl From<&str> for GlassTab {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<SharedString> for GlassTab {
    fn from(label: SharedString) -> Self {
        Self::new(label)
    }
}

pub struct GlassTabBar {
    id: SharedString,
    tabs: Vec<GlassTab>,
    selected: usize,
    tab_width: f32,
    tab_height: f32,
    position: Spring,
    lift: Spring,
    /// Vertical compression of the floating lens while the hand moves fast.
    squash: Spring,
    drag: DragGesture,
    last_move_at: f64,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_change: Option<IndexAction>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassTabBar {
    pub fn new(tabs: impl IntoIterator<Item = impl Into<GlassTab>>, selected: usize) -> Self {
        let tabs: Vec<GlassTab> = tabs.into_iter().map(Into::into).collect();
        let selected = selected.min(tabs.len().saturating_sub(1));
        let icons = tabs.iter().any(|tab| tab.icon.is_some());
        Self {
            id: SharedString::from(format!(
                "glass-tab-bar-{}",
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            )),
            tabs,
            selected,
            tab_width: if icons { 72.0 } else { 84.0 },
            tab_height: if icons { 52.0 } else { 32.0 },
            position: Spring::new(selected as f32, SpringConfig::new(1000.0, 80.0)),
            lift: Spring::new(0.0, SpringConfig::new(1800.0, 78.0)),
            squash: Spring::new(0.0, SpringConfig::new(2200.0, 65.0)),
            drag: DragGesture::new(4.0),
            last_move_at: 0.0,
            bounds: Rc::new(Cell::new(None)),
            on_change: None,
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn tab_width(mut self, width: f32) -> Self {
        self.tab_width = width.max(56.0);
        self
    }

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.bounds.get()
    }

    /// Acceptance-harness introspection.
    pub fn debug_state(&self) -> (usize, f32, f32, f32) {
        (
            self.selected,
            self.position.value,
            self.position.target,
            self.lift.value,
        )
    }

    /// Used by the visual acceptance harness to show the long-press result
    /// without relying on wall-clock timing.
    pub fn set_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let index = index.min(self.tabs.len().saturating_sub(1));
        if index == self.selected {
            return;
        }
        self.selected = index;
        self.position.set_target(index as f32);
        cx.notify();
    }

    fn bar_width(&self) -> f32 {
        self.tab_width * self.tabs.len() as f32 + 8.0
    }

    fn bar_height(&self) -> f32 {
        self.tab_height + 8.0
    }

    fn index_at(&self, x: Pixels) -> usize {
        let Some(bounds) = self.bounds.get() else {
            return 0;
        };
        let local = f32::from(x) - f32::from(bounds.origin.x) - 4.0;
        ((local / self.tab_width).floor() as usize).min(self.tabs.len().saturating_sub(1))
    }

    fn continuous_at(&self, x: Pixels) -> f32 {
        let Some(bounds) = self.bounds.get() else {
            return 0.0;
        };
        let local = f32::from(x) - f32::from(bounds.origin.x) - 4.0;
        (local / self.tab_width - 0.5).clamp(0.0, self.tabs.len().saturating_sub(1) as f32)
    }

    fn begin(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        let now = self.clock.now_seconds();
        self.drag
            .begin(Vec2::new(f32::from(position.x), f32::from(position.y)), now);
        // Pressing a tab moves the selection lens immediately; release only
        // commits the selected index.
        self.position.set_target(self.continuous_at(position.x));
        self.lift.set_target(1.0);
        self.squash.set_target(0.0);
        self.last_move_at = now;
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn moved(&mut self, position: Point<Pixels>, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        let raw = Vec2::new(f32::from(position.x), f32::from(position.y));
        let now = self.clock.now_seconds();
        self.drag.update(raw, now);
        self.last_move_at = now;
        self.position.set_target(self.continuous_at(position.x));
        // A fast hand compresses the floating lens vertically; a slow one
        // leaves it round. The spring lags the target, so the squash eases in
        // and bounces back rather than stepping with each pointer sample.
        let speed = self.drag.velocity.velocity().length();
        self.squash.set_target(velocity_squash(speed));
        cx.notify();
    }

    fn finish(&mut self, _position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        let settle = self.drag.position;
        let velocity = self.drag.velocity.velocity();
        let release = self.drag.release(settle, self.clock.now_seconds());
        let tap = release.distance <= 4.0;
        let next = if tap {
            self.index_at(px(settle.x))
        } else {
            let origin = self
                .bounds
                .get()
                .map(|b| f32::from(b.origin.x))
                .unwrap_or(0.0)
                + 4.0;
            let starts: Vec<f32> = (0..self.tabs.len())
                .map(|i| i as f32 * self.tab_width + self.tab_width * 0.5)
                .collect();
            snap_index(
                &starts,
                f32::from(settle.x) - origin,
                velocity.x,
                self.selected,
                SnapConfig::default(),
            )
        };
        let changed = next != self.selected;
        self.selected = next;
        self.position.set_target(next as f32);
        if changed {
            if let Some(action) = self.on_change.clone() {
                action(next, window, &mut *cx);
            }
        }
        self.lift.set_target(0.0);
        self.squash.set_target(0.0);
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
            // A pause is not a slow hand: let the lens relax once the pointer
            // has been still for a moment, even while the finger is down.
            if this.drag.is_active() && this.clock.now_seconds() - this.last_move_at > 0.09 {
                this.squash.set_target(0.0);
            }
            this.position.step(dt);
            this.lift.step(dt);
            this.squash.step(dt);
            cx.notify();
            let keep = !this.position.is_settled()
                || !this.lift.is_settled()
                || !this.squash.is_settled()
                || this.drag.is_active();
            if !keep {
                this.ticking = false;
            }
            keep
        });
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

fn lens_paint(theme: &Theme) -> GlassPaint {
    let mut recipe = theme.field_recipe();
    recipe.drop_shadow = theme.lens_drop;
    recipe.shadow = glass_theme::GlassShadow {
        offset_y: 7.0,
        blur: 11.0,
        spread: 0.0,
    };
    GlassPaint::new(recipe, theme.mode)
        .capsule()
        .dispersion(true)
}

#[derive(Clone)]
struct TabDraw {
    theme: Theme,
    position: f32,
    lift: f32,
    tab_width: f32,
    tab_height: f32,
    icons: bool,
}

impl Render for GlassTabBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        let theme = theme(cx);
        let width = self.bar_width();
        let height = self.bar_height();
        let draw = TabDraw {
            theme: theme.clone(),
            position: self.position.value,
            lift: self.lift.value,
            tab_width: self.tab_width,
            tab_height: self.tab_height,
            icons: self.tabs.iter().any(|tab| tab.icon.is_some()),
        };
        let bounds_bg = self.bounds.clone();
        let entity = cx.entity();
        let active = self.drag.is_active() || !self.lift.is_settled();
        let lens_lift = self.lift.value.clamp(0.0, 1.0);
        let squash = self.squash.value.clamp(0.0, 1.0);
        // The lens keeps its area roughly constant: compressed in height,
        // a little wider across. This is the "jelly" read of a quick flick.
        let lens_w = (self.tab_width + 28.0) * (1.0 + 0.08 * squash);
        let lens_h = (self.tab_height + 20.0) * (1.0 - 0.26 * squash);
        let lens_x = 4.0 + self.position.value * self.tab_width + self.tab_width * 0.5;
        let lens_y = height * 0.5;
        let lens = lens_paint(&theme);

        let mut root = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .w(px(width))
            .h(px(height));

        root = root.child(
            glass_element_capturing(
                GlassPaint::new(theme.field_recipe(), theme.mode)
                    .radius(self.tab_height * 0.5 + 4.0),
                bounds_bg,
            )
            .absolute()
            .inset_0(),
        );

        let thumb = canvas(
            move |_, _, _| (),
            move |bounds, _, window, _cx| {
                let x = 4.0 + draw.position * draw.tab_width;
                let selection = match draw.theme.mode {
                    glass_theme::ThemeMode::Light => draw.theme.tab_selection,
                    glass_theme::ThemeMode::Dark => {
                        if draw.theme.tab_well.a > 0.0 {
                            draw.theme.tab_well
                        } else {
                            draw.theme.tab_selection
                        }
                    }
                };
                if selection.a > 0.001 {
                    let thumb = Bounds {
                        origin: gpui::point(bounds.origin.x + px(x), bounds.origin.y + px(4.0)),
                        size: gpui::size(px(draw.tab_width), px(draw.tab_height)),
                    };
                    glass_render::fill_rounded(
                        window,
                        thumb,
                        draw.tab_height * 0.5,
                        selection.with_alpha(selection.a * (1.0 - draw.lift * 1.5).max(0.0)),
                        rubber_physics::StretchGeometry::default(),
                    );
                    // At rest the selection carries a whisper of the same
                    // chromatic edge the lifted lens shows; no sampling.
                    glass_render::stroke_rounded(
                        window,
                        thumb.inset(gpui::px(0.75)),
                        draw.tab_height * 0.5,
                        0.9,
                        glass_theme::Color::rgba8(170, 215, 255, 56)
                            .saturate(draw.theme.field_saturate)
                            .with_alpha(0.22 * (1.0 - draw.lift)),
                        rubber_physics::StretchGeometry::default(),
                    );
                }
                if active {
                    crate::install_pointer_drag(window, entity.clone(), Self::moved, Self::finish);
                }
            },
        )
        .absolute()
        .inset_0();
        root = root.child(thumb);

        if lens_lift > 0.01 {
            root = root.child(
                div()
                    .absolute()
                    .left(px(lens_x - lens_w * 0.5))
                    .top(px(lens_y - lens_h * 0.5))
                    .w(px(lens_w))
                    .h(px(lens_h))
                    .opacity(lens_lift)
                    .child(glass_render::glass_element(lens).size_full()),
            );
        }

        let labels = div()
            .relative()
            .flex()
            .items_center()
            .h(px(height))
            .px(px(4.0))
            .children(self.tabs.iter().enumerate().map(|(index, tab)| {
                let selected = index == self.selected;
                let color = if selected {
                    theme.selection_text()
                } else {
                    theme.muted
                };
                let mut tab_el = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .w(px(self.tab_width))
                    .h(px(self.tab_height))
                    .text_size(px(if draw.icons { 10.0 } else { 14.0 }))
                    .font_weight(if selected {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(crate::surface::hsla_from(color));
                if let Some(icon) = &tab.icon {
                    tab_el = tab_el
                        .gap(px(1.0))
                        .child(div().text_size(px(24.0)).child(icon.clone()))
                        .child(div().child(tab.label.clone()));
                } else {
                    tab_el = tab_el.child(tab.label.clone());
                }
                tab_el
            }));
        root = root.child(labels);

        if !self.tabs.is_empty() {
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
