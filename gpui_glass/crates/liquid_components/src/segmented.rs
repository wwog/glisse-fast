//! GLISSE's segmented control: a spring-driven thumb in a glass track that
//! lifts into a wider dispersion lens over the labels while held.

use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_render::{GlassPaint, glass_element_capturing};
use glass_theme::{Color, Theme};
use gpui::{
    App, Bounds, BoxShadow, Context, Corners, ElementId, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Styled,
    TouchDragEvent, TouchPhase, Window, canvas, div, prelude::*, px,
};
use liquid_interaction::DragGesture;
use rubber_physics::{SnapConfig, Spring, SpringConfig, Vec2, snap_index, velocity_squash};

use crate::{Clock, GlassThemeGlobal, IndexAction, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct GlassSegmentedControl {
    id: SharedString,
    options: Vec<SharedString>,
    icons: Vec<SharedString>,
    selected: usize,
    segment_width: f32,
    height: f32,
    selected_color: Option<glass_theme::Color>,
    position: Spring,
    lift: Spring,
    squash: Spring,
    drag: DragGesture,
    last_move_at: f64,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_change: Option<IndexAction>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassSegmentedControl {
    pub fn new(
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
    ) -> Self {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        let selected = selected.min(options.len().saturating_sub(1));
        Self {
            id: SharedString::from(format!(
                "glass-segmented-{}",
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            )),
            options,
            icons: Vec::new(),
            selected,
            segment_width: 84.0,
            height: 32.0,
            selected_color: None,
            position: Spring::new(selected as f32, SpringConfig::new(1000.0, 80.0)),
            lift: Spring::new(0.0, SpringConfig::new(2000.0, 80.0)),
            squash: Spring::new(0.0, SpringConfig::new(2200.0, 65.0)),
            drag: DragGesture::new(3.0),
            last_move_at: 0.0,
            bounds: Rc::new(Cell::new(None)),
            on_change: None,
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn segment_width(mut self, width: f32) -> Self {
        self.segment_width = width.max(48.0);
        self
    }

    /// A taller control, used by toolbars that stack an icon over its label.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(32.0);
        self
    }

    /// Optional leading glyphs. When present, each segment draws the glyph
    /// above the label and the selected label may carry an accent colour.
    pub fn icons(mut self, icons: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.icons = icons.into_iter().map(Into::into).collect();
        self
    }

    pub fn selected_color(mut self, color: glass_theme::Color) -> Self {
        self.selected_color = Some(color);
        self
    }

    /// Start with the lens open, for a static reference/screenshot target.
    /// The first press/release still settles it back to the normal resting
    /// thumb, so this only changes the initial state.
    pub fn preview_lift(mut self, lift: f32) -> Self {
        let lift = lift.clamp(0.0, 1.0);
        self.lift.snap_to(lift);
        self.lift.set_target(lift);
        self
    }

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn debug_state(&self) -> (usize, f32, f32) {
        (self.selected, self.position.value, self.lift.value)
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.bounds.get()
    }

    pub fn set_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let index = index.min(self.options.len().saturating_sub(1));
        if index == self.selected {
            return;
        }
        self.selected = index;
        self.position.set_target(index as f32);
        cx.notify();
    }

    fn index_at(&self, x: Pixels) -> usize {
        let Some(bounds) = self.bounds.get() else {
            return 0;
        };
        let local = f32::from(x) - f32::from(bounds.origin.x);
        ((local / self.segment_width).floor() as usize).min(self.options.len().saturating_sub(1))
    }

    fn continuous_at(&self, x: Pixels) -> f32 {
        let Some(bounds) = self.bounds.get() else {
            return 0.0;
        };
        let local = f32::from(x) - f32::from(bounds.origin.x);
        (local / self.segment_width - 0.5).clamp(0.0, self.options.len().saturating_sub(1) as f32)
    }

    fn begin(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.options.is_empty() {
            return;
        }
        self.drag.begin(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        self.lift.set_target(1.0);
        self.position.set_target(self.continuous_at(position.x));
        self.squash.set_target(0.0);
        self.last_move_at = self.clock.now_seconds();
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn moved(&mut self, position: Point<Pixels>, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        let now = self.clock.now_seconds();
        self.drag
            .update(Vec2::new(f32::from(position.x), f32::from(position.y)), now);
        self.position.set_target(self.continuous_at(position.x));
        self.last_move_at = now;
        let speed = self.drag.velocity.velocity().length();
        self.squash.set_target(velocity_squash(speed));
        cx.notify();
    }

    fn finish(&mut self, _position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        // The release event's coordinate is not trustworthy on every
        // platform. Settle from the last moved sample and the velocity that
        // was measured before the release.
        let settle = self.drag.position;
        let velocity = self.drag.velocity.velocity();
        let release = self.drag.release(settle, self.clock.now_seconds());
        let tap = release.distance <= 3.0;
        let next = if tap {
            self.index_at(px(settle.x))
        } else {
            // Snap in point units, not slot units: SnapConfig's 6 pt
            // hysteresis and 420 pt/s flick threshold are absolute. The old
            // slot-space call made the current slot win every drag.
            let origin = self
                .bounds
                .get()
                .map(|b| f32::from(b.origin.x))
                .unwrap_or(0.0);
            let starts: Vec<f32> = (0..self.options.len())
                .map(|index| index as f32 * self.segment_width + self.segment_width * 0.5)
                .collect();
            let current = self.selected.min(self.options.len().saturating_sub(1));
            snap_index(
                &starts,
                f32::from(settle.x) - origin,
                velocity.x,
                current,
                SnapConfig::default(),
            )
        };
        let changed = next != self.selected;
        self.selected = next;
        self.position.set_target(next as f32);
        self.lift.set_target(0.0);
        self.squash.set_target(0.0);
        if changed {
            if let Some(action) = self.on_change.clone() {
                action(next, window, &mut *cx);
            }
        }
        self.ensure_ticker(window, cx);
        cx.notify();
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

    fn ensure_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        crate::start_ticker(window, cx, |this, cx| {
            let dt = this.clock.dt();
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

    fn subscribe_theme(&mut self, cx: &mut Context<Self>) {
        if self.subscribing {
            return;
        }
        self.subscribing = true;
        let _ = cx.observe_global::<GlassThemeGlobal>(|_, cx| cx.notify());
    }
}

fn lens_paint(theme: &Theme, pressed: bool) -> GlassPaint {
    let mut recipe = theme.field_recipe();
    if theme.mode == glass_theme::ThemeMode::Dark {
        // Without a sampled backdrop the lifted lens needs a darker film to
        // sit at the same value as GLISSE's refracted glass.
        recipe.face = theme.field_glass.with_alpha(0.26);
        recipe.face_active = theme.field_glass_active.with_alpha(0.26);
    }
    recipe.drop_shadow = theme.lens_drop;
    recipe.inner_shadow = theme.edge.with_alpha(0.08);
    GlassPaint::new(recipe, theme.mode)
        .capsule()
        .pressed(pressed)
        .dispersion(true)
}

#[derive(Clone)]
struct SegmentedDraw {
    theme: Theme,
    position: f32,
    lift: f32,
    segment_width: f32,
}

impl GlassSegmentedControl {
    fn build_draw(&self, theme: Theme) -> SegmentedDraw {
        SegmentedDraw {
            theme,
            position: self.position.value,
            lift: self.lift.value,
            segment_width: self.segment_width,
        }
    }
}

impl Render for GlassSegmentedControl {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        let theme = theme(cx);
        let draw = self.build_draw(theme.clone());
        let bounds_for_bg = self.bounds.clone();
        let width = self.segment_width * self.options.len() as f32 + 4.0;
        let height = self.height;
        let thumb_height = (height - 4.0).max(24.0);
        let entity = cx.entity();
        let active = self.drag.is_active() || !self.lift.is_settled();
        let lens_lift = self.lift.value.clamp(0.0, 1.0);
        let lens_x = draw.position * self.segment_width + self.segment_width * 0.5;
        let squash = self.squash.value.clamp(0.0, 1.0);
        let lens_w = (self.segment_width + 24.0) * (1.0 + 0.05 * squash);
        let lens_h = (self.height + 16.0) * (1.0 - 0.18 * squash);
        let lens_paint = lens_paint(&theme, true);
        let mut track_recipe = theme.field_recipe();
        if theme.mode == glass_theme::ThemeMode::Dark {
            // No backdrop sampling: brighten the film so the dark segmented
            // control still reads as glass on the near-black page.
            track_recipe.face = theme.field_glass.with_alpha(0.50);
            track_recipe.face_active = theme.field_glass_active.with_alpha(0.46);
        }
        let track_paint = GlassPaint::new(track_recipe, theme.mode).capsule();

        let mut root = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .w(px(width))
            .h(px(height));

        // Track glass.
        root = root.child(
            glass_element_capturing(track_paint, bounds_for_bg)
                .absolute()
                .inset_0(),
        );

        // Selection thumb + lift lens.
        let thumb = canvas(
            move |_, _, _| (),
            move |bounds, _, window, _cx| {
                let seg = draw.segment_width;
                let h = thumb_height;
                let x = 2.0 + draw.position * seg;
                let thumb_bounds = Bounds {
                    origin: gpui::point(bounds.origin.x + px(x), bounds.center().y - px(h * 0.5)),
                    size: gpui::size(px(seg - 4.0), px(h)),
                };
                let mut color = draw.theme.segment_thumb;
                if draw.theme.mode == glass_theme::ThemeMode::Dark {
                    // GLISSE's web lens is a backdrop effect; without sampling
                    // the film is a little too bright at the token's 30% white.
                    // Scale the painted film so it matches the reference's
                    // darker lens instead of becoming a grey slab.
                    color = color.with_alpha(color.a * 0.50);
                }
                // The resting selection is a raised glass thumb, not a flat
                // rectangle: GLISSE gives it a soft shadow before the lift.
                let shadow = BoxShadow::new(
                    px(0.0),
                    px(2.0),
                    crate::surface::hsla_from(
                        draw.theme.shadow.with_alpha(0.20 * (1.0 - draw.lift * 0.5)),
                    ),
                )
                .blur_radius(px(8.0));
                window.paint_drop_shadows(thumb_bounds, Corners::all(px(h * 0.5)), &[shadow]);
                glass_render::fill_rounded(
                    window,
                    thumb_bounds,
                    h * 0.5,
                    color.with_alpha(color.a * (1.0 - draw.lift * 1.5).max(0.0)),
                    rubber_physics::StretchGeometry::default(),
                );
                if draw.lift < 0.5 {
                    glass_render::stroke_rounded(
                        window,
                        thumb_bounds.inset(px(0.5)),
                        h * 0.5,
                        1.0,
                        Color::WHITE.with_alpha(0.09),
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

        if lens_lift > 0.01 && !self.options.is_empty() {
            let center_x = lens_x;
            root = root.child(
                div()
                    .absolute()
                    .left(px(center_x - lens_w * 0.5))
                    .top(px(height * 0.5 - lens_h * 0.5))
                    .w(px(lens_w))
                    .h(px(lens_h))
                    .opacity(lens_lift)
                    .child(glass_render::glass_element(lens_paint).size_full()),
            );
        }

        // Labels. A toolbar-sized control stacks an icon above its label; the
        // default 32 pt control keeps the single-line iOS layout.
        let stacked = self.icons.len() == self.options.len() && !self.icons.is_empty();
        let label_color = self.selected_color.unwrap_or(theme.segment_label);
        let inactive_color = theme.segment_label;
        let labels = div()
            .relative()
            .flex()
            .items_center()
            .h(px(height))
            .px(px(2.0))
            .children(self.options.iter().enumerate().map(|(index, option)| {
                let selected = index == self.selected;
                let color = if selected {
                    label_color
                } else {
                    inactive_color
                };
                let mut cell = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(self.segment_width))
                    .h(px(height));
                if stacked {
                    cell = cell
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(18.0))
                                .line_height(px(21.0))
                                .text_color(crate::surface::hsla_from(color))
                                .child(self.icons[index].clone()),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .line_height(px(13.0))
                                .font_weight(if selected {
                                    gpui::FontWeight::MEDIUM
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .text_color(crate::surface::hsla_from(color))
                                .child(option.clone()),
                        );
                } else {
                    cell = cell
                        .text_size(px(13.0))
                        .line_height(px(16.0))
                        .font_weight(if selected {
                            gpui::FontWeight::MEDIUM
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(crate::surface::hsla_from(color))
                        .child(option.clone());
                }
                cell
            }));
        root = root.child(labels);

        if !self.options.is_empty() {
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
