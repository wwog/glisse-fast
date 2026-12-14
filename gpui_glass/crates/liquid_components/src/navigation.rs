//! Navigation surfaces: navigation bar, back button, toolbar, list tiles,
//! sidebar and a macOS-style magnifying dock.

use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_theme::{Color, Theme};
use gpui::{
    App, Bounds, Context, IntoElement, MouseButton, ParentElement, Pixels, Render, SharedString,
    Styled, Window, div, prelude::*, px,
};
use rubber_physics::{Spring, SpringConfig};

use crate::{Action, Clock, GlassThemeGlobal, IndexAction, theme};

#[derive(Clone, Default)]
pub struct GlassNavigationBar {
    title: Option<SharedString>,
    subtitle: Option<SharedString>,
    trailing: Option<SharedString>,
    leading_icon: Option<SharedString>,
}

impl GlassNavigationBar {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: Some(title.into()),
            subtitle: None,
            trailing: None,
            leading_icon: None,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn trailing(mut self, trailing: impl Into<SharedString>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    pub fn leading_icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let mut bar = crate::surface::GlassPanel::new(theme)
            .radius(20.0)
            .padding(12.0)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .when_some(self.leading_icon, |this, icon| {
                                this.child(
                                    div()
                                        .text_size(px(20.0))
                                        .text_color(crate::surface::hsla_from(theme.foreground))
                                        .child(icon),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(crate::surface::hsla_from(theme.foreground))
                                            .child(self.title.unwrap_or_default()),
                                    )
                                    .when_some(self.subtitle, |this, subtitle| {
                                        this.child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(crate::surface::hsla_from(theme.muted))
                                                .child(subtitle),
                                        )
                                    }),
                            ),
                    )
                    .when_some(self.trailing, |this, trailing| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(14.0))
                                .bg(crate::surface::hsla_from(theme.within))
                                .text_size(px(12.0))
                                .text_color(crate::surface::hsla_from(theme.foreground))
                                .child(trailing),
                        )
                    }),
            );
        bar = bar.min_height(64.0);
        bar.render()
    }
}

#[derive(Clone, Default)]
pub struct GlassBackButton {
    label: Option<SharedString>,
    on_click: Option<Action>,
}

impl GlassBackButton {
    pub fn new() -> Self {
        Self {
            label: Some("Back".into()),
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_click(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(action));
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let paint = glass_render::GlassPaint::new(theme.field_recipe(), theme.mode).capsule();
        let on_click = self.on_click.clone();
        let mut button = div()
            .relative()
            .flex()
            .items_center()
            .gap(px(4.0))
            .h(px(32.0))
            .px(px(12.0))
            .cursor_pointer()
            .child(crate::surface::GlassSurface { paint }.background())
            .child(
                div()
                    .text_size(px(18.0))
                    .text_color(crate::surface::hsla_from(theme.foreground))
                    .child("‹"),
            );
        if let Some(label) = &self.label {
            button = button.child(
                div()
                    .text_size(px(13.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(crate::surface::hsla_from(theme.foreground))
                    .child(label.clone()),
            );
        }
        if let Some(action) = on_click {
            button = button.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                action(window, cx);
            });
        }
        button
    }
}

#[derive(Clone, Default)]
pub struct GlassToolbar {
    title: Option<SharedString>,
    actions: Vec<SharedString>,
    selected: Option<usize>,
    on_action: Option<IndexAction>,
}

impl GlassToolbar {
    pub fn new(actions: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        Self {
            title: None,
            actions: actions.into_iter().map(Into::into).collect(),
            selected: None,
            on_action: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn on_action(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(action));
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let entity = self.on_action.clone();
        let mut bar = crate::surface::GlassPanel::new(theme)
            .radius(16.0)
            .padding(6.0)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .when_some(self.title, |this, title| {
                        this.child(
                            div()
                                .px(px(10.0))
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(crate::surface::hsla_from(theme.muted))
                                .child(title),
                        )
                    })
                    .children(self.actions.iter().enumerate().map(|(index, action)| {
                        let selected = self.selected == Some(index);
                        let entity = entity.clone();
                        div()
                            .flex()
                            .items_center()
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(10.0))
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(crate::surface::hsla_from(if selected {
                                theme.foreground
                            } else {
                                theme.muted
                            }))
                            .when(selected, |this| {
                                this.bg(crate::surface::hsla_from(theme.selection))
                            })
                            .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                            .cursor_pointer()
                            .when_some(entity, |this, action| {
                                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                    action(index, window, cx);
                                })
                            })
                            .child(action.clone())
                    })),
            );
        bar = bar.min_height(40.0);
        bar.render()
    }
}

#[derive(Clone, Default)]
pub struct GlassListTile {
    title: SharedString,
    subtitle: Option<SharedString>,
    icon: Option<SharedString>,
    trailing: Option<SharedString>,
    selected: bool,
    destructive: bool,
    on_click: Option<Action>,
}

impl GlassListTile {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            icon: None,
            trailing: None,
            selected: false,
            destructive: false,
            on_click: None,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn trailing(mut self, trailing: impl Into<SharedString>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn on_click(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(action));
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let color = if self.destructive {
            theme.destructive
        } else {
            theme.foreground
        };
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(42.0))
            .px(px(10.0))
            .rounded(px(12.0))
            .when(self.selected, |this| {
                this.bg(crate::surface::hsla_from(theme.selection))
            })
            .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
            .cursor_pointer()
            .when_some(self.on_click.clone(), |this, action| {
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    action(window, cx);
                })
            });
        if let Some(icon) = &self.icon {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(24.0))
                    .text_size(px(16.0))
                    .text_color(crate::surface::hsla_from(theme.muted))
                    .child(icon.clone()),
            );
        }
        let mut text = div().flex_1().flex().flex_col().child(
            div()
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(crate::surface::hsla_from(color))
                .child(self.title.clone()),
        );
        if let Some(subtitle) = &self.subtitle {
            text = text.child(
                div()
                    .text_size(px(11.0))
                    .text_color(crate::surface::hsla_from(theme.muted))
                    .child(subtitle.clone()),
            );
        }
        row = row.child(text);
        if let Some(trailing) = &self.trailing {
            row = row.child(
                div()
                    .text_size(px(12.0))
                    .text_color(crate::surface::hsla_from(theme.muted))
                    .child(trailing.clone()),
            );
        }
        row
    }
}

#[derive(Clone, Default)]
pub struct GlassListSection {
    title: Option<SharedString>,
    tiles: Vec<GlassListTile>,
}

impl GlassListSection {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: Some(title.into()),
            tiles: Vec::new(),
        }
    }

    pub fn tile(mut self, tile: GlassListTile) -> Self {
        self.tiles.push(tile);
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        crate::surface::GlassPanel::card(theme)
            .radius(18.0)
            .padding(6.0)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .when_some(self.title, |this, title| {
                        this.child(
                            div()
                                .px(px(10.0))
                                .py(px(5.0))
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(crate::surface::hsla_from(theme.muted))
                                .child(title),
                        )
                    })
                    .children(self.tiles.into_iter().map(|tile| tile.render(theme))),
            )
            .render()
    }
}

// ---------------------------------------------------------------------------
// Dock
// ---------------------------------------------------------------------------

static NEXT_DOCK: AtomicU64 = AtomicU64::new(1);

pub struct GlassDock {
    id: SharedString,
    items: Vec<SharedString>,
    hovered: Option<usize>,
    magnify: Spring,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_select: Option<IndexAction>,
    clock: Clock,
    ticking: bool,
    subscribing: bool,
}

impl GlassDock {
    pub fn new(items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        Self {
            id: SharedString::from(format!(
                "glass-dock-{}",
                NEXT_DOCK.fetch_add(1, Ordering::Relaxed)
            )),
            items: items.into_iter().map(Into::into).collect(),
            hovered: None,
            magnify: Spring::new(0.0, SpringConfig::new(700.0, 42.0)),
            bounds: Rc::new(Cell::new(None)),
            on_select: None,
            clock: Clock::new(),
            ticking: false,
            subscribing: false,
        }
    }

    pub fn on_select(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(action));
        self
    }

    fn ensure_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        crate::start_ticker(window, cx, |this, cx| {
            let dt = this.clock.dt();
            this.magnify.step(dt);
            cx.notify();
            let keep = !this.magnify.is_settled();
            if !keep {
                this.ticking = false;
            }
            keep
        });
    }
}

impl Render for GlassDock {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            let _ = cx.observe_global::<GlassThemeGlobal>(|_, cx| cx.notify());
        }
        let theme = theme(cx);
        let count = self.items.len();
        let base = 38.0;
        let gap = 6.0;
        let height = 62.0;
        let width = count as f32 * (base + gap) + 10.0;
        let magnify = self.magnify.value.clamp(0.0, 1.0);
        let hovered = self.hovered;
        let bounds_cell = self.bounds.clone();
        let bounds_for_paint = bounds_cell.clone();
        let entity = cx.entity();
        let on_select = self.on_select.clone();

        let mut root = div()
            .id(gpui::ElementId::Name(self.id.clone()))
            .relative()
            .w(px(width))
            .h(px(height))
            .on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                if !*hovered {
                    this.hovered = None;
                    this.magnify.set_target(0.0);
                    this.ensure_ticker(window, cx);
                    cx.notify();
                }
            }))
            .on_mouse_move(
                cx.listener(move |this, event: &gpui::MouseMoveEvent, window, cx| {
                    let Some(bounds) = this.bounds.get() else {
                        return;
                    };
                    let local = f32::from(event.position.x) - f32::from(bounds.origin.x) - 5.0;
                    let index = (local / (base + gap)).floor() as isize;
                    let next = if index >= 0 && (index as usize) < count {
                        Some(index as usize)
                    } else {
                        None
                    };
                    if this.hovered != next {
                        this.hovered = next;
                        this.magnify
                            .set_target(if next.is_some() { 1.0 } else { 0.0 });
                        this.ensure_ticker(window, cx);
                        cx.notify();
                    }
                }),
            );

        // Dock well.
        root = root.child(
            crate::surface::GlassSurface::field(&theme)
                .radius(22.0)
                .layer(bounds_for_paint)
                .into_any_element(),
        );

        for (index, symbol) in self.items.iter().enumerate() {
            let scale = if hovered == Some(index) {
                1.0 + 0.5 * magnify
            } else if hovered.map(|h| h.abs_diff(index) == 1).unwrap_or(false) {
                1.0 + 0.2 * magnify
            } else {
                1.0
            };
            let size = base * scale;
            let center_x = 5.0 + index as f32 * (base + gap) + base * 0.5;
            let top = height - size - 8.0;
            let entity = entity.clone();
            let on_select = on_select.clone();
            root = root.child(
                div()
                    .absolute()
                    .left(px(center_x - size * 0.5))
                    .top(px(top))
                    .w(px(size))
                    .h(px(size))
                    .cursor_pointer()
                    .child(
                        crate::surface::GlassSurface::field(&theme)
                            .capsule()
                            .background(),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(17.0 * scale))
                            .text_color(crate::surface::hsla_from(theme.foreground))
                            .child(symbol.clone()),
                    )
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        if let Some(action) = &on_select {
                            action(index, window, cx);
                        }
                        entity.update(cx, |this, cx| {
                            this.magnify.kick(0.2);
                            this.ensure_ticker(window, cx);
                            cx.notify();
                        });
                    }),
            );
        }
        root
    }
}

#[derive(Clone, Default)]
pub struct GlassSidebar {
    title: Option<SharedString>,
    items: Vec<SharedString>,
    selected: usize,
    on_select: Option<IndexAction>,
}

impl GlassSidebar {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: Some(title.into()),
            items: Vec::new(),
            selected: 0,
            on_select: None,
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.items = items.into_iter().map(Into::into).collect();
        self
    }

    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_select(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(action));
        self
    }

    pub fn render(self, theme: &Theme) -> impl IntoElement {
        let on_select = self.on_select.clone();
        crate::surface::GlassPanel::surface(crate::surface::GlassSurface::recipe(
            theme,
            theme.sidebar_recipe(),
        ))
        .radius(20.0)
        .padding(10.0)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .when_some(self.title, |this, title| {
                    this.child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .text_size(px(11.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(crate::surface::hsla_from(theme.muted))
                            .child(title),
                    )
                })
                .children(self.items.iter().enumerate().map(|(index, item)| {
                    let selected = index == self.selected;
                    let on_select = on_select.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .h(px(32.0))
                        .px(px(10.0))
                        .rounded(px(10.0))
                        .text_size(px(13.0))
                        .text_color(crate::surface::hsla_from(if selected {
                            theme.foreground
                        } else {
                            theme.muted
                        }))
                        .when(selected, |this| {
                            this.bg(crate::surface::hsla_from(theme.selection))
                        })
                        .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                        .cursor_pointer()
                        .when_some(on_select, |this, action| {
                            this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                action(index, window, cx);
                            })
                        })
                        .child(
                            div()
                                .size(px(6.0))
                                .rounded_full()
                                .bg(crate::surface::hsla_from(if selected {
                                    theme.fill
                                } else {
                                    Color::TRANSPARENT
                                })),
                        )
                        .child(item.clone())
                })),
        )
        .render()
    }
}

/// A scroll container with the glass library's edge treatment. The layout
/// height is fixed; content overflows and scrolls without moving the frame.
#[derive(Default)]
pub struct GlassScrollArea {
    id: Option<SharedString>,
    height: f32,
    width: Option<f32>,
    padding: f32,
    children: Vec<gpui::AnyElement>,
}

impl GlassScrollArea {
    pub fn new(height: f32) -> Self {
        Self {
            id: None,
            height,
            width: None,
            padding: 0.0,
            children: Vec::new(),
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn render(self, _theme: &Theme) -> impl IntoElement {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = self.id.unwrap_or_else(|| {
            format!("glass-scroll-{}", NEXT.fetch_add(1, Ordering::Relaxed)).into()
        });
        let mut root = div()
            .id(gpui::ElementId::Name(id))
            .relative()
            .h(px(self.height))
            .overflow_y_scroll()
            .child(div().p(px(self.padding)).children(self.children));
        if let Some(width) = self.width {
            root = root.w(px(width));
        }
        root
    }
}
