//! GLISSE's menu: a glass trigger that opens a frosted card. Rows can be
//! scrubbed by dragging; the highlight plate is spring-driven and the plate
//! gets rubber resistance beyond the first and last row.

use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_render::GlassPaint;
use glass_theme::Theme;
use gpui::{
    App, Bounds, Context, ElementId, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Styled, TouchDragEvent,
    TouchPhase, Window, canvas, deferred, div, prelude::*, px,
};
use liquid_interaction::MenuScrub;
use rubber_physics::{Spring, SpringConfig};

use crate::{Clock, GlassThemeGlobal, IndexAction, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct GlassMenuItem {
    pub label: SharedString,
    pub icon: Option<SharedString>,
    pub destructive: bool,
    pub disabled: bool,
    pub separator_before: bool,
}

impl GlassMenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            destructive: false,
            disabled: false,
            separator_before: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    pub fn separator_before(mut self) -> Self {
        self.separator_before = true;
        self
    }

    pub fn height(&self) -> f32 {
        34.0 + if self.separator_before { 14.0 } else { 0.0 }
    }
}

impl From<&str> for GlassMenuItem {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

pub struct GlassMenu {
    id: SharedString,
    label: SharedString,
    icon: Option<SharedString>,
    items: Vec<GlassMenuItem>,
    selected: Option<usize>,
    open: bool,
    width: f32,
    highlight: Option<usize>,
    plate_y: Spring,
    open_t: Spring,
    scrub: MenuScrub,
    card_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    trigger_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_select: Option<IndexAction>,
    on_open: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassMenu {
    pub fn new(
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = impl Into<GlassMenuItem>>,
    ) -> Self {
        let items: Vec<GlassMenuItem> = items.into_iter().map(Into::into).collect();
        let mut offsets = Vec::with_capacity(items.len());
        let mut y = 6.0;
        for item in &items {
            if item.separator_before {}
            offsets.push(y + 17.0);
            y += 34.0;
        }
        let mut scrub = MenuScrub::new(items.len(), 34.0, 6.0);
        scrub.clear();
        let plate_y = Spring::new(
            offsets.first().copied().unwrap_or(0.0),
            SpringConfig::new(900.0, 62.0),
        );
        let open_t = Spring::new(0.0, SpringConfig::new(820.0, 52.0));
        Self {
            id: SharedString::from(format!(
                "glass-menu-{}",
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            )),
            label: label.into(),
            icon: None,
            items,
            selected: None,
            open: false,
            width: 220.0,
            highlight: None,
            plate_y,
            open_t,
            scrub,
            card_bounds: Rc::new(Cell::new(None)),
            trigger_bounds: Rc::new(Cell::new(None)),
            on_select: None,
            on_open: None,
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(160.0);
        self
    }

    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_select(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(action));
        self
    }

    pub fn on_open(mut self, action: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(action));
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        if open {
            self.open_t.snap_to(1.0);
            self.highlight = self.selected.or(Some(0));
            if let Some(index) = self.highlight {
                self.plate_y.snap_to(self.row_center(index));
            }
        } else {
            self.open_t.snap_to(0.0);
            self.highlight = None;
            self.scrub.clear();
        }
        cx.notify();
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = !self.open;
        if self.open {
            self.open_t.snap_to(0.0);
            self.open_t.set_target(1.0);
            self.highlight = self.selected.or(Some(0));
            if let Some(index) = self.highlight {
                self.plate_y.snap_to(self.row_center(index));
            }
            self.ensure_ticker(window, cx);
        } else {
            self.highlight = None;
            self.scrub.clear();
        }
        if let Some(action) = self.on_open.clone() {
            action(self.open, window, &mut *cx);
        }
        cx.notify();
    }

    fn row_center(&self, index: usize) -> f32 {
        let mut y = 6.0;
        for (i, item) in self.items.iter().enumerate() {
            if item.separator_before {}
            if i == index {
                return y + 17.0;
            }
            y += 34.0;
        }
        y
    }

    fn row_at(&self, local_y: f32) -> Option<usize> {
        let mut y = 6.0;
        for (index, item) in self.items.iter().enumerate() {
            if item.separator_before {}
            if local_y >= y && local_y < y + 34.0 {
                return Some(index);
            }
            y += 34.0;
        }
        None
    }

    fn begin_scrub(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = self.card_bounds.get() else {
            return;
        };
        let local = f32::from(position.y) - f32::from(bounds.origin.y);
        self.scrub.begin(local);
        if let Some(index) = self.scrub.index_at() {
            self.highlight = Some(index);
            self.plate_y.set_target(self.scrub.plate_y());
        }
        self.ensure_ticker(window, cx);
        cx.notify();
    }

    fn moved_scrub(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = self.card_bounds.get() else {
            return;
        };
        let local = f32::from(position.y) - f32::from(bounds.origin.y);
        self.scrub.update(local);
        if let Some(index) = self.scrub.index_at() {
            self.highlight = Some(index);
            self.plate_y.set_target(self.scrub.plate_y());
            self.ensure_ticker(window, cx);
        }
        cx.notify();
    }

    fn finish_scrub(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = self.card_bounds.get() else {
            return;
        };
        let local = f32::from(position.y) - f32::from(bounds.origin.y);
        let index = self.row_at(local).or(self.scrub.index_at());
        self.open = false;
        self.scrub.clear();
        self.highlight = None;
        if let Some(index) = index {
            if let Some(item) = self.items.get(index) {
                if !item.disabled {
                    self.selected = Some(index);
                    if let Some(action) = self.on_select.clone() {
                        action(index, window, &mut *cx);
                    }
                }
            }
        }
        cx.notify();
    }

    fn touch(&mut self, event: &TouchDragEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.phase {
            TouchPhase::Started => {
                let Some(bounds) = self.card_bounds.get() else {
                    return;
                };
                if !bounds.contains(&event.start_position) {
                    return;
                }
                window.prevent_default();
                self.begin_scrub(event.start_position, window, cx);
            }
            TouchPhase::Moved => {
                if self.scrub.index_at().is_some() {
                    self.moved_scrub(event.position, window, cx);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(bounds) = self.card_bounds.get() else {
                    return;
                };
                let y = f32::from(bounds.origin.y) + self.scrub.raw_y;
                self.finish_scrub(gpui::point(px(0.0), px(y)), window, cx);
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
            this.plate_y.step(dt);
            this.open_t.step(dt);
            cx.notify();
            let keep = !this.plate_y.is_settled() || !this.open_t.is_settled();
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

impl Render for GlassMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        let theme = theme(cx);
        let trigger_bounds = self.trigger_bounds.clone();
        let card_bounds = self.card_bounds.clone();
        let trigger_paint = GlassPaint::new(theme.field_recipe(), theme.mode).capsule();
        let mut root = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .h(px(40.0))
            .px(px(16.0))
            .gap(px(8.0))
            .cursor_pointer()
            .child(
                crate::surface::GlassSurface {
                    paint: trigger_paint,
                }
                .layer(trigger_bounds),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(crate::surface::hsla_from(theme.foreground))
                    .child(self.label.clone()),
            )
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(crate::surface::hsla_from(theme.muted))
                    .child("▾"),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle(window, cx);
                }),
            );

        if self.open {
            let dropdown = self.render_dropdown(&theme, card_bounds, cx);
            root = root.child(deferred(dropdown).with_priority(20));
        }
        root
    }
}

impl GlassMenu {
    fn render_dropdown(
        &self,
        theme: &Theme,
        card_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let width = self.width;
        let appear = self.open_t.value.clamp(0.0, 1.0);
        let mut card = div()
            .absolute()
            .top(px(44.0 - 6.0 * (1.0 - appear)))
            .left(px(0.0))
            .w(px(width))
            .opacity(appear)
            .cursor_default()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.begin_scrub(event.position, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.moved_scrub(event.position, window, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.finish_scrub(event.position, window, cx);
                }),
            );

        let paint = GlassPaint::new(theme.menu_recipe(), theme.mode).radius(20.0);
        card = card.child(
            crate::surface::GlassSurface { paint }
                .layer(card_bounds)
                .into_any_element(),
        );

        let padding = 6.0;
        let plate_top = self.plate_y.value;
        if self.highlight.is_some() {
            card = card.child(
                div()
                    .absolute()
                    .left(px(padding))
                    .top(px(plate_top - 17.0))
                    .w(px(width - padding * 2.0))
                    .h(px(34.0))
                    .rounded(px(12.0))
                    .bg(crate::surface::hsla_from(theme.highlight)),
            );
        }

        for (index, item) in self.items.iter().enumerate() {
            if item.separator_before {
                card = card.child(
                    div().h(px(14.0)).flex().items_center().px(px(10.0)).child(
                        div()
                            .w_full()
                            .h(px(1.0))
                            .bg(crate::surface::hsla_from(theme.separator)),
                    ),
                );
            }
            let selected = self.selected == Some(index);
            let color = if item.disabled {
                theme.muted.with_alpha(0.38)
            } else if item.destructive {
                theme.destructive
            } else {
                theme.foreground
            };
            let mut row = div()
                .relative()
                .flex()
                .items_center()
                .h(px(34.0))
                .px(px(10.0))
                .gap(px(10.0))
                .rounded(px(12.0))
                .text_size(px(14.0))
                .text_color(crate::surface::hsla_from(color))
                .when(!item.disabled, |this| {
                    this.hover(|this| this.bg(crate::surface::hsla_from(theme.highlight)))
                });
            if let Some(icon) = &item.icon {
                row = row.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(20.0))
                        .text_size(px(15.0))
                        .child(icon.clone()),
                );
            }
            row = row.child(div().flex_1().child(item.label.clone()));
            if selected {
                row = row.child(
                    div()
                        .text_size(px(13.0))
                        .text_color(crate::surface::hsla_from(theme.selection_text()))
                        .child("✓"),
                );
            }
            card = card.child(row);
        }
        // Touch scrubbing follows the same path as mouse scrubbing.
        card = card.child({
            let entity = cx.entity();
            canvas(
                |_, _, _| (),
                move |_, _, window, _cx| {
                    crate::install_touch_listener(window, entity.clone(), Self::touch);
                },
            )
            .absolute()
            .inset_0()
        });
        // Let the card size itself from the rows; the glass fills it.
        card.child(div().h(px(6.0)))
    }
}
