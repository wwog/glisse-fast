//! Overlays: dialog, sheet, popover, toast and tooltip.
//!
//! All of them are panes of the same static material. The sheet is the one
//! interactive overlay: it follows the hand with rubber resistance and
//! settles or dismisses on release by distance and velocity.

use std::{
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_theme::Theme;
use gpui::{
    AnyElement, App, Bounds, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Styled, TouchDragEvent,
    TouchPhase, Window, canvas, div, prelude::*, px,
};
use liquid_interaction::DragGesture;
use rubber_physics::{Spring, SpringConfig, Vec2, rubber_beyond};

use crate::{Action, Clock, GlassThemeGlobal, IndexAction, theme};

pub struct GlassDialog {
    open: bool,
    title: SharedString,
    message: SharedString,
    actions: Vec<SharedString>,
    destructive: Option<usize>,
    width: f32,
    on_action: Option<IndexAction>,
    on_dismiss: Option<Action>,
}

impl GlassDialog {
    pub fn new(title: impl Into<SharedString>, message: impl Into<SharedString>) -> Self {
        Self {
            open: false,
            title: title.into(),
            message: message.into(),
            actions: vec!["OK".into()],
            destructive: None,
            width: 320.0,
            on_action: None,
            on_dismiss: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.actions = actions.into_iter().map(Into::into).collect();
        self
    }

    pub fn destructive(mut self, index: usize) -> Self {
        self.destructive = Some(index);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn on_action(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(action));
        self
    }

    pub fn on_dismiss(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(action));
        self
    }

    pub fn render(self, theme: &Theme) -> AnyElement {
        if !self.open {
            return div().into_any_element();
        }
        let dialog = self;
        let mut card = crate::surface::GlassPanel::card(theme)
            .radius(26.0)
            .padding(20.0)
            .width(dialog.width)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(crate::surface::hsla_from(theme.foreground))
                            .child(dialog.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_center()
                            .text_color(crate::surface::hsla_from(theme.muted))
                            .child(dialog.message.clone()),
                    ),
            );

        let actions = dialog.actions.clone();
        let on_action = dialog.on_action.clone();
        let on_dismiss = dialog.on_dismiss.clone();
        let destructive = dialog.destructive;
        for (index, action) in actions.iter().enumerate() {
            let on_action = on_action.clone();
            let on_dismiss = on_dismiss.clone();
            let color = if destructive == Some(index) {
                theme.destructive
            } else {
                theme.foreground
            };
            let mut row = div()
                .flex()
                .items_center()
                .justify_center()
                .h(px(42.0))
                .w_full()
                .rounded(px(14.0))
                .bg(crate::surface::hsla_from(theme.dialog_action))
                .text_size(px(14.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(crate::surface::hsla_from(color))
                .cursor_pointer()
                .hover(|this| this.bg(crate::surface::hsla_from(theme.dialog_action_active)))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    if let Some(action) = &on_action {
                        action(index, window, cx);
                    }
                    if let Some(dismiss) = &on_dismiss {
                        dismiss(window, cx);
                    }
                })
                .child(action.clone());
            if index > 0 {
                row = row.mt(px(6.0));
            }
            card = card.child(row);
        }
        card = card.child(div().h(px(2.0)));

        let dismiss = dialog.on_dismiss.clone();
        let card_el = card.render().on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        });
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::hsla(0.0, 0.0, 0.0, 0.24))
            .occlude()
            .child(card_el)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if let Some(dismiss) = &dismiss {
                    dismiss(window, cx);
                }
            })
            .into_any_element()
    }
}

/// Convenience alias for an alert dialog with a destructive final action.
pub fn glass_alert_dialog(
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
) -> GlassDialog {
    GlassDialog::new(title, message).destructive(1)
}

static NEXT_SHEET: AtomicU64 = AtomicU64::new(1);

pub struct GlassSheet {
    id: SharedString,
    open: bool,
    title: SharedString,
    body: Vec<SharedString>,
    width: f32,
    height: f32,
    offset: f32,
    offset_spring: Spring,
    drag: DragGesture,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
    pub on_dismiss: Option<Action>,
}

impl GlassSheet {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            id: SharedString::from(format!(
                "glass-sheet-{}",
                NEXT_SHEET.fetch_add(1, Ordering::Relaxed)
            )),
            open: false,
            title: title.into(),
            body: Vec::new(),
            width: 560.0,
            height: 420.0,
            offset: 0.0,
            offset_spring: Spring::new(0.0, SpringConfig::new(900.0, 70.0)),
            drag: DragGesture::new(2.0),
            on_dismiss: None,
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn body(mut self, lines: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.body = lines.into_iter().map(Into::into).collect();
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn show(&mut self, cx: &mut Context<Self>) {
        self.open = true;
        self.offset = 0.0;
        self.offset_spring.snap_to(0.0);
        cx.notify();
    }

    pub fn hide(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        self.offset = 0.0;
        self.offset_spring.snap_to(0.0);
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    fn begin(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.drag.begin(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        // Interrupt a return spring cleanly if the hand comes back down.
        self.offset_spring.snap_to(self.offset);
        cx.notify();
    }

    fn moved(&mut self, position: Point<Pixels>, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        self.drag.update(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        let raw = self.drag.delta.y.max(0.0);
        self.offset = rubber_beyond(raw, 0.0, f32::MAX);
        cx.notify();
    }

    fn finish(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.drag.is_active() {
            return;
        }
        let release = self.drag.release(
            Vec2::new(f32::from(position.x), f32::from(position.y)),
            self.clock.now_seconds(),
        );
        if self.offset > 120.0 || release.velocity.y > 900.0 {
            self.open = false;
            self.offset = 0.0;
            if let Some(dismiss) = self.on_dismiss.clone() {
                dismiss(window, &mut *cx);
            }
        } else {
            self.offset_spring.snap_to(self.offset);
            self.offset_spring.set_target(0.0);
            self.ensure_ticker(window, cx);
        }
        cx.notify();
    }

    fn panel_bounds(&self, window: &Window) -> Bounds<Pixels> {
        let viewport = window.viewport_size();
        let width = self.width.min(f32::from(viewport.width) - 20.0).max(280.0);
        let height = self.height.min(f32::from(viewport.height) - 120.0);
        Bounds {
            origin: gpui::point(
                px((f32::from(viewport.width) - width) * 0.5),
                px(f32::from(viewport.height) - 8.0 - height + self.offset),
            ),
            size: gpui::size(px(width), px(height)),
        }
    }

    fn touch(&mut self, event: &TouchDragEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.phase {
            TouchPhase::Started => {
                if !self.panel_bounds(window).contains(&event.start_position) {
                    return;
                }
                window.prevent_default();
                self.begin(event.start_position, cx);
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
            if !this.drag.is_active() {
                this.offset = this.offset_spring.step(dt).max(0.0);
            }
            cx.notify();
            let keep = !this.offset_spring.is_settled();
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

impl Render for GlassSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        if !self.open {
            return div().into_any_element();
        }
        let theme = theme(cx);
        let offset = self.offset;
        let viewport = window.viewport_size();
        let width = self.width.min(f32::from(viewport.width) - 20.0).max(280.0);
        let height = self.height.min(f32::from(viewport.height) - 120.0);
        let panel = crate::surface::GlassPanel::card(&theme)
            .radius(36.0)
            .padding(20.0)
            .width(width)
            .height(height)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div().flex().justify_center().pb(px(10.0)).child(
                            div()
                                .w(px(42.0))
                                .h(px(5.0))
                                .rounded(px(3.0))
                                .bg(crate::surface::hsla_from(theme.muted.with_alpha(0.5))),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(crate::surface::hsla_from(theme.foreground))
                            .child(self.title.clone()),
                    )
                    .children(self.body.iter().map(|line| {
                        div()
                            .text_size(px(14.0))
                            .text_color(crate::surface::hsla_from(theme.muted))
                            .child(line.clone())
                    })),
            );

        let dismiss = self.on_dismiss.clone();
        let entity = cx.entity();
        let mut overlay = div()
            .id(gpui::ElementId::Name(self.id.clone()))
            .absolute()
            .inset_0()
            .flex()
            .items_end()
            .justify_center()
            .pb(px(8.0))
            .bg(gpui::hsla(0.0, 0.0, 0.0, 0.22))
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                if let Some(dismiss) = &dismiss {
                    dismiss(window, cx);
                }
            })
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.moved(event.position, window, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.finish(event.position, window, cx);
                }),
            );

        let drag_entity = entity.clone();
        let panel_wrap = div()
            .cursor_grab()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.begin(event.position, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.moved(event.position, window, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.finish(event.position, window, cx);
                }),
            )
            .child(panel.render());
        let _ = drag_entity;
        overlay = overlay.child(
            div()
                .absolute()
                .bottom(px(8.0 - offset))
                .left(px(0.0))
                .right(px(0.0))
                .flex()
                .justify_center()
                .child(panel_wrap),
        );
        let touch_entity = cx.entity();
        overlay = overlay.child(
            canvas(
                |_, _, _| (),
                move |_, _, window, _cx| {
                    crate::install_touch_listener(window, touch_entity.clone(), Self::touch);
                },
            )
            .absolute()
            .inset_0(),
        );
        overlay.into_any_element()
    }
}

pub struct GlassPopover {
    open: bool,
    x: f32,
    y: f32,
    width: f32,
    above: bool,
    children: Vec<AnyElement>,
}

impl Default for GlassPopover {
    fn default() -> Self {
        Self::new()
    }
}

impl GlassPopover {
    pub fn new() -> Self {
        Self {
            open: false,
            x: 0.0,
            y: 0.0,
            width: 240.0,
            above: false,
            children: Vec::new(),
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.x = x;
        self.y = y;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn above(mut self, above: bool) -> Self {
        self.above = above;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn render(self, theme: &Theme) -> AnyElement {
        if !self.open {
            return div().into_any_element();
        }
        let panel = crate::surface::GlassPanel::card(theme)
            .radius(20.0)
            .padding(10.0)
            .width(self.width)
            .children(self.children);
        div()
            .absolute()
            .left(px(self.x))
            .top(px(if self.above {
                self.y - 12.0
            } else {
                self.y + 12.0
            }))
            .child(panel.render())
            .into_any_element()
    }
}

#[derive(Clone, Debug)]
pub struct GlassToast {
    open: bool,
    message: SharedString,
    width: f32,
}

impl GlassToast {
    pub fn new(message: impl Into<SharedString>) -> Self {
        Self {
            open: false,
            message: message.into(),
            width: 280.0,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn render(self, theme: &Theme) -> AnyElement {
        if !self.open {
            return div().into_any_element();
        }
        let pill = crate::surface::GlassPanel::new(theme)
            .capsule()
            .padding(14.0)
            .width(self.width)
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(crate::surface::hsla_from(theme.foreground))
                    .child(self.message.clone()),
            );
        div()
            .absolute()
            .bottom(px(28.0))
            .left(px(0.0))
            .right(px(0.0))
            .flex()
            .justify_center()
            .child(pill.render())
            .into_any_element()
    }
}

#[derive(Clone, Debug)]
pub struct GlassTooltip {
    open: bool,
    label: SharedString,
}

impl GlassTooltip {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            open: false,
            label: label.into(),
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn render(self, theme: &Theme) -> AnyElement {
        if !self.open {
            return div().into_any_element();
        }
        div()
            .absolute()
            .top(px(-34.0))
            .left(px(0.0))
            .right(px(0.0))
            .flex()
            .justify_center()
            .child(
                crate::surface::GlassPanel::new(theme)
                    .radius(9.0)
                    .padding(7.0)
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(crate::surface::hsla_from(theme.foreground))
                            .child(self.label.clone()),
                    )
                    .render(),
            )
            .into_any_element()
    }
}

/// A context menu anchored at a window point. It shares the menu card's
/// material and rows; the drag-scrub physics belong to the menu button.
pub struct GlassContextMenu {
    open: bool,
    x: f32,
    y: f32,
    items: Vec<crate::menu::GlassMenuItem>,
    on_select: Option<IndexAction>,
}

impl GlassContextMenu {
    pub fn new(items: impl IntoIterator<Item = impl Into<crate::menu::GlassMenuItem>>) -> Self {
        Self {
            open: false,
            x: 0.0,
            y: 0.0,
            items: items.into_iter().map(Into::into).collect(),
            on_select: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.x = x;
        self.y = y;
        self
    }

    pub fn on_select(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(action));
        self
    }

    pub fn render(self, theme: &Theme) -> AnyElement {
        if !self.open {
            return div().into_any_element();
        }
        let on_select = self.on_select.clone();
        let mut card = crate::surface::GlassPanel::card(theme)
            .radius(18.0)
            .padding(6.0)
            .width(210.0);
        for (index, item) in self.items.iter().enumerate() {
            let on_select = on_select.clone();
            let color = if item.destructive {
                theme.destructive
            } else if item.disabled {
                theme.muted.with_alpha(0.38)
            } else {
                theme.foreground
            };
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(12.0))
                .text_size(px(13.0))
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
                        .child(icon.clone()),
                );
            }
            row = row.child(div().flex_1().child(item.label.clone()));
            if !item.disabled {
                row = row.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    if let Some(action) = &on_select {
                        action(index, window, cx);
                    }
                });
            }
            card = card.child(row);
        }
        div()
            .absolute()
            .inset_0()
            .occlude()
            .child(
                div()
                    .absolute()
                    .left(px(self.x))
                    .top(px(self.y))
                    .child(card.render()),
            )
            .into_any_element()
    }
}
