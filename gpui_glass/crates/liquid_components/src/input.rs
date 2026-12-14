//! GLISSE's text field and search field.
//!
//! A field is the field glass: capsule, lit along its rim, with a faint
//! hairline and an inner top shade. Text entry is handled by GPUI keyboard
//! events (no native text input handle), which is enough for the demo and
//! keeps the field level with the rest of the material.

use std::{
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use glass_render::GlassPaint;
use glass_theme::Theme;
use gpui::{
    App, Context, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement, Render, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::{Action, GlassThemeGlobal, TextAction, theme};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct GlassInput {
    id: SharedString,
    focus: FocusHandle,
    text: String,
    placeholder: SharedString,
    width: f32,
    height: f32,
    leading_icon: Option<SharedString>,
    show_clear: bool,
    disabled: bool,
    on_change: Option<TextAction>,
    on_submit: Option<Action>,
    cursor: usize,
    subscribing: bool,
}

impl GlassInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            id: SharedString::from(format!(
                "glass-input-{}",
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            )),
            focus: cx.focus_handle(),
            text: String::new(),
            placeholder: placeholder.into(),
            width: 300.0,
            height: 40.0,
            leading_icon: None,
            show_clear: false,
            disabled: false,
            on_change: None,
            on_submit: None,
            cursor: 0,
            subscribing: false,
        }
    }

    pub fn search(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut input = Self::new(placeholder, cx);
        input.leading_icon = Some("◎".into());
        input.show_clear = true;
        input
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(120.0);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(28.0);
        self
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }

    pub fn clear_button(mut self, show: bool) -> Self {
        self.show_clear = show;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, action: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }

    pub fn on_submit(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(action));
        self
    }

    pub fn value(&self) -> &str {
        &self.text
    }

    pub fn set_value(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.cursor = self.text.chars().count();
        cx.notify();
    }

    fn byte_index(&self, char_index: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_index)
            .map(|(byte, _)| byte)
            .unwrap_or(self.text.len())
    }

    fn emit(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(action) = self.on_change.clone() {
            action(&self.text, window, &mut *cx);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let keystroke = &event.keystroke;
        let mut changed = false;
        match keystroke.key.as_str() {
            "backspace" => {
                if self.cursor > 0 {
                    let end = self.byte_index(self.cursor);
                    let start = self.byte_index(self.cursor - 1);
                    self.text.replace_range(start..end, "");
                    self.cursor -= 1;
                    changed = true;
                }
            }
            "delete" => {
                if self.cursor < self.text.chars().count() {
                    let start = self.byte_index(self.cursor);
                    let end = self.byte_index(self.cursor + 1);
                    self.text.replace_range(start..end, "");
                    changed = true;
                }
            }
            "left" => {
                self.cursor = self.cursor.saturating_sub(1);
                cx.notify();
                return;
            }
            "right" => {
                self.cursor = (self.cursor + 1).min(self.text.chars().count());
                cx.notify();
                return;
            }
            "home" => {
                self.cursor = 0;
                cx.notify();
                return;
            }
            "end" => {
                self.cursor = self.text.chars().count();
                cx.notify();
                return;
            }
            "enter" | "return" => {
                if let Some(action) = self.on_submit.clone() {
                    action(window, &mut *cx);
                }
                return;
            }
            "escape" => {
                cx.notify();
                return;
            }
            _ => {}
        }

        if !changed && keystroke.modifiers.platform {
            // Leave command shortcuts to the host application.
            return;
        }
        if !changed {
            if let Some(text) = &keystroke.key_char {
                let byte = self.byte_index(self.cursor);
                self.text.insert_str(byte, text);
                self.cursor += text.chars().count();
                changed = true;
            }
        }
        if changed {
            self.emit(window, cx);
            cx.notify();
        }
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.text.is_empty() {
            return;
        }
        self.text.clear();
        self.cursor = 0;
        self.focus.focus(window, cx);
        self.emit(window, cx);
        cx.notify();
    }

    fn subscribe_theme(&mut self, cx: &mut Context<Self>) {
        if self.subscribing {
            return;
        }
        self.subscribing = true;
        let _ = cx.observe_global::<GlassThemeGlobal>(|_, cx| cx.notify());
    }
}

fn paint_field(theme: &Theme) -> GlassPaint {
    GlassPaint::new(theme.field_recipe(), theme.mode).capsule()
}

impl Render for GlassInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.subscribe_theme(cx);
        let theme = theme(cx);
        let focused = self.focus.is_focused(window);
        let paint = paint_field(&theme);
        let mut root = div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .gap(px(9.0))
            .h(px(self.height))
            .w(px(self.width))
            .px(px(14.0))
            .cursor_text()
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.focus.focus(window, cx);
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.key_down(event, window, cx);
            }))
            .child(crate::surface::GlassSurface { paint }.background());

        if focused {
            root = root
                .border_1()
                .border_color(crate::surface::hsla_from(theme.ring.with_alpha(0.45)));
        }
        if self.disabled {
            root = root.opacity(0.5);
        }

        if let Some(icon) = &self.leading_icon {
            root = root.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(17.0))
                    .text_color(crate::surface::hsla_from(theme.muted))
                    .child(icon.clone()),
            );
        }

        let show_placeholder = self.text.is_empty();
        let content = if show_placeholder {
            div()
                .flex_1()
                .text_size(px(14.0))
                .text_color(crate::surface::hsla_from(theme.placeholder))
                .child(self.placeholder.clone())
        } else {
            let byte = self.byte_index(self.cursor);
            let before = self.text[..byte].to_string();
            let after = self.text[byte..].to_string();
            div()
                .flex_1()
                .flex()
                .items_center()
                .overflow_hidden()
                .text_size(px(14.0))
                .text_color(crate::surface::hsla_from(theme.foreground))
                .child(div().whitespace_nowrap().child(before))
                .when(focused, |this| {
                    this.child(
                        div()
                            .flex_none()
                            .w(px(1.5))
                            .h(px(17.0))
                            .bg(crate::surface::hsla_from(theme.foreground.with_alpha(0.7))),
                    )
                })
                .child(div().whitespace_nowrap().child(after))
        };
        root = root.child(content);

        if self.show_clear && !self.text.is_empty() {
            root = root.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(18.0))
                    .rounded_full()
                    .bg(crate::surface::hsla_from(theme.foreground.with_alpha(0.12)))
                    .text_size(px(11.0))
                    .text_color(crate::surface::hsla_from(theme.muted))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.clear(window, cx);
                        }),
                    )
                    .child("×"),
            );
        }

        root
    }
}

/// GLISSE's search field is the field glass with a magnifier and a clear
/// button. The type is a distinct name for the public API; construction goes
/// through [`GlassInput::search`].
pub type GlassSearchField = GlassInput;
