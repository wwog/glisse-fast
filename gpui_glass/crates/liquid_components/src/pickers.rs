//! Pickers: a wheel, date and time pickers, calendar and colour swatches.
//! Colour swatches live with the small controls; they are re-exported here.

use std::{
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_theme::{Color, Theme};
use gpui::{
    App, Context, ElementId, IntoElement, MouseButton, ParentElement, Render, ScrollDelta,
    ScrollEvent, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::{GlassThemeGlobal, IndexAction, theme};

pub use crate::controls::GlassColorSwatches;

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

// ---------------------------------------------------------------------------
// Wheel picker
// ---------------------------------------------------------------------------

pub struct GlassPicker {
    id: SharedString,
    items: Vec<SharedString>,
    selected: usize,
    width: f32,
    height: f32,
    on_change: Option<IndexAction>,
    subscribing: bool,
}

impl GlassPicker {
    pub fn new(items: impl IntoIterator<Item = impl Into<SharedString>>, selected: usize) -> Self {
        let items: Vec<SharedString> = items.into_iter().map(Into::into).collect();
        let selected = selected.min(items.len().saturating_sub(1));
        Self {
            id: id("glass-picker"),
            items,
            selected,
            width: 140.0,
            height: 170.0,
            on_change: None,
            subscribing: false,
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

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let index = index.min(self.items.len() - 1);
        if index == self.selected {
            return;
        }
        self.selected = index;
        if let Some(action) = self.on_change.clone() {
            action(index, window, &mut *cx);
        }
        cx.notify();
    }
}

impl Render for GlassPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let row_h = 34.0;
        let visible = 5usize;
        let selected = self.selected;
        let count = self.items.len();
        let entity = cx.entity();
        let entity_scroll = entity.clone();
        let start = selected.saturating_sub(visible / 2);

        let card = crate::surface::GlassPanel::card(&theme)
            .radius(18.0)
            .padding(4.0)
            .width(self.width)
            .height(self.height)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .w_full()
                    .h_full()
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .left(px(2.0))
                            .right(px(2.0))
                            .top(px(row_h * 2.0))
                            .h(px(row_h))
                            .rounded(px(12.0))
                            .bg(crate::surface::hsla_from(theme.selection)),
                    )
                    .children((0..visible).map(|slot| {
                        let index = start + slot;
                        let item = self.items.get(index).cloned();
                        let is_selected = index == selected;
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(row_h))
                            .text_size(px(14.0))
                            .font_weight(if is_selected {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(crate::surface::hsla_from(if is_selected {
                                theme.foreground
                            } else {
                                theme.muted
                            }))
                            .cursor_pointer()
                            .when_some(item, |this, item| {
                                let entity = entity.clone();
                                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                    entity.update(cx, |this, cx| this.select(index, window, cx));
                                })
                                .child(item)
                            })
                    })),
            );

        div()
            .id(ElementId::Name(format!("{}-wheel", self.id).into()))
            .on_scroll(move |event: &ScrollEvent, window, cx| {
                let delta = match event.delta {
                    ScrollDelta::Pixels(delta) => f32::from(delta.y),
                    ScrollDelta::Lines(delta) => delta.y * 18.0,
                };
                if delta.abs() < 1.0 {
                    return;
                }
                entity_scroll.update(cx, |this, cx| {
                    let direction = if delta < 0.0 { 1isize } else { -1 };
                    let next = (this.selected as isize + direction)
                        .clamp(0, count.saturating_sub(1) as isize)
                        as usize;
                    this.select(next, window, cx);
                });
            })
            .child(card.render())
    }
}

// ---------------------------------------------------------------------------
// Date / time pickers
// ---------------------------------------------------------------------------

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn first_weekday(year: i32, month: u32) -> u32 {
    // Sakamoto: 0 = Sunday.
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year;
    if month < 3 {
        y -= 1;
    }
    ((y + y / 4 - y / 100 + y / 400 + t[(month - 1) as usize] + 1).rem_euclid(7)) as u32
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn stepper_row(
    theme: &Theme,
    label: SharedString,
    value: SharedString,
    back: impl Fn(&mut Window, &mut App) + 'static,
    forward: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let back: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(back);
    let forward: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(forward);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(crate::surface::hsla_from(theme.muted))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(26.0))
                        .rounded_full()
                        .cursor_pointer()
                        .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                        .text_color(crate::surface::hsla_from(theme.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| back(window, cx))
                        .child("‹"),
                )
                .child(
                    div()
                        .min_w(px(88.0))
                        .text_center()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(crate::surface::hsla_from(theme.foreground))
                        .child(value),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(26.0))
                        .rounded_full()
                        .cursor_pointer()
                        .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                        .text_color(crate::surface::hsla_from(theme.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| forward(window, cx))
                        .child("›"),
                ),
        )
}

pub struct GlassDatePicker {
    _id: SharedString,
    year: i32,
    month: u32,
    day: u32,
    on_change: Option<IndexAction>,
    subscribing: bool,
}

impl GlassDatePicker {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self {
            _id: id("glass-date"),
            year,
            month: month.clamp(1, 12),
            day: day.max(1),
            on_change: None,
            subscribing: false,
        }
    }

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    fn shift(&mut self, days: i32, cx: &mut Context<Self>) {
        let mut day = self.day as i32 + days;
        while day < 1 {
            self.month = if self.month == 1 { 12 } else { self.month - 1 };
            if self.month == 12 {
                self.year -= 1;
            }
            day += days_in_month(self.year, self.month) as i32;
        }
        while day > days_in_month(self.year, self.month) as i32 {
            day -= days_in_month(self.year, self.month) as i32;
            self.month = if self.month == 12 { 1 } else { self.month + 1 };
            if self.month == 1 {
                self.year += 1;
            }
        }
        self.day = day as u32;
        cx.notify();
    }
}

impl Render for GlassDatePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let value: SharedString = format!(
            "{} {}, {}",
            MONTHS[(self.month - 1) as usize],
            self.day,
            self.year
        )
        .into();
        crate::surface::GlassPanel::card(&theme)
            .radius(16.0)
            .padding(10.0)
            .width(172.0)
            .child(stepper_row(
                &theme,
                "".into(),
                value,
                {
                    let entity = cx.entity();
                    move |_, cx| entity.update(cx, |this, cx| this.shift(-1, cx))
                },
                {
                    let entity = cx.entity();
                    move |_, cx| entity.update(cx, |this, cx| this.shift(1, cx))
                },
            ))
            .render()
    }
}

pub struct GlassTimePicker {
    _id: SharedString,
    hour: u32,
    minute: u32,
    on_change: Option<Rc<dyn Fn(u32, u32, &mut Window, &mut App)>>,
    subscribing: bool,
}

impl GlassTimePicker {
    pub fn new(hour: u32, minute: u32) -> Self {
        Self {
            _id: id("glass-time"),
            hour: hour % 24,
            minute: minute % 60,
            on_change: None,
            subscribing: false,
        }
    }

    pub fn on_change(mut self, action: impl Fn(u32, u32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    fn shift(&mut self, minutes: i32, window: &mut Window, cx: &mut Context<Self>) {
        let total = (self.hour as i32 * 60 + self.minute as i32 + minutes).rem_euclid(24 * 60);
        self.hour = (total / 60) as u32;
        self.minute = (total % 60) as u32;
        if let Some(action) = self.on_change.clone() {
            action(self.hour, self.minute, window, &mut *cx);
        }
        cx.notify();
    }
}

impl Render for GlassTimePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let value: SharedString = format!("{:02}:{:02}", self.hour, self.minute).into();
        let entity = cx.entity();
        crate::surface::GlassPanel::card(&theme)
            .radius(16.0)
            .padding(10.0)
            .width(172.0)
            .child(stepper_row(
                &theme,
                "".into(),
                value,
                {
                    let entity = entity.clone();
                    move |window, cx| {
                        entity.update(cx, |this, cx| this.shift(-15, window, cx));
                    }
                },
                move |window, cx| {
                    entity.update(cx, |this, cx| this.shift(15, window, cx));
                },
            ))
            .render()
    }
}

// ---------------------------------------------------------------------------
// Calendar
// ---------------------------------------------------------------------------

pub struct GlassCalendar {
    _id: SharedString,
    year: i32,
    month: u32,
    selected: u32,
    width: f32,
    on_change: Option<IndexAction>,
    subscribing: bool,
}

impl GlassCalendar {
    pub fn new(year: i32, month: u32, selected: u32) -> Self {
        Self {
            _id: id("glass-calendar"),
            year,
            month: month.clamp(1, 12),
            selected: selected.max(1),
            width: 286.0,
            on_change: None,
            subscribing: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn on_change(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    fn shift_month(&mut self, delta: i32, cx: &mut Context<Self>) {
        let total = (self.year * 12 + self.month as i32 - 1 + delta).max(0);
        self.year = total / 12;
        self.month = (total % 12 + 1) as u32;
        self.selected = self.selected.min(days_in_month(self.year, self.month));
        cx.notify();
    }
}

impl Render for GlassCalendar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.subscribing {
            self.subscribing = true;
            subscribe(cx);
        }
        let theme = theme(cx);
        let entity = cx.entity();
        let year = self.year;
        let month = self.month;
        let selected = self.selected;
        let days = days_in_month(year, month);
        let first = first_weekday(year, month);

        let mut grid = div().flex().flex_col().gap(px(2.0));
        for week in 0..6 {
            let mut row = div().flex().gap(px(2.0));
            for weekday in 0..7 {
                let slot = week * 7 + weekday;
                let day = slot as i32 - first as i32 + 1;
                if day < 1 || day > days as i32 {
                    row = row.child(div().size(px(34.0)));
                } else {
                    let day = day as u32;
                    let is_selected = day == selected;
                    let entity = entity.clone();
                    row = row.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(34.0))
                            .rounded_full()
                            .text_size(px(12.0))
                            .font_weight(if is_selected {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(crate::surface::hsla_from(if is_selected {
                                Color::WHITE
                            } else {
                                theme.foreground
                            }))
                            .when(is_selected, |this| {
                                this.bg(crate::surface::hsla_from(theme.fill))
                            })
                            .hover(|this| {
                                this.bg(crate::surface::hsla_from(if is_selected {
                                    theme.fill
                                } else {
                                    theme.hover
                                }))
                            })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.selected = day;
                                    if let Some(action) = this.on_change.clone() {
                                        action(day as usize, window, &mut *cx);
                                    }
                                    cx.notify();
                                });
                            })
                            .child(format!("{day}")),
                    );
                }
            }
            grid = grid.child(row);
        }

        crate::surface::GlassPanel::card(&theme)
            .radius(22.0)
            .padding(14.0)
            .width(self.width)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(26.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_color(crate::surface::hsla_from(theme.muted))
                                    .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.shift_month(-1, cx)),
                                    )
                                    .child("‹"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(crate::surface::hsla_from(theme.foreground))
                                    .child(format!("{} {}", MONTHS[(month - 1) as usize], year)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(26.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_color(crate::surface::hsla_from(theme.muted))
                                    .hover(|this| this.bg(crate::surface::hsla_from(theme.hover)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.shift_month(1, cx)),
                                    )
                                    .child("›"),
                            ),
                    )
                    .child(div().flex().gap(px(2.0)).children(
                        ["S", "M", "T", "W", "T", "F", "S"].into_iter().map(|day| {
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(34.0))
                                .text_size(px(10.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(crate::surface::hsla_from(theme.muted))
                                .child(day)
                        }),
                    ))
                    .child(grid),
            )
            .render()
    }
}
