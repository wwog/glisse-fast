//! GLISSE's component set on GPUI 0.3.0.
//!
//! Every component paints its material through `glass_render` and takes its
//! motion from `rubber_physics` / `liquid_interaction`. Components never
//! implement their own physics or layer stack.
//!
//! The theme is a GPUI global (`GlassThemeGlobal`). Components subscribe to it
//! and repaint when it changes, so a dark-mode switch updates every control
//! without rebuilding the tree.

pub mod button;
pub mod controls;
pub mod input;
pub mod menu;
pub mod navigation;
pub mod overlays;
pub mod pickers;
pub mod segmented;
pub mod slider;
pub mod surface;
pub mod switch;
pub mod tab_bar;

use std::rc::Rc;

use glass_theme::Theme;
use gpui::{App, Context, Global, Window};

pub struct GlassThemeGlobal(pub Theme);

impl std::fmt::Debug for GlassThemeGlobal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("GlassThemeGlobal").field(&self.0).finish()
    }
}

impl Global for GlassThemeGlobal {}

/// Read the active GLISSE theme. Defaults to light if the host has not set one.
pub fn theme(cx: &App) -> Theme {
    cx.try_global::<GlassThemeGlobal>()
        .map(|global| global.0.clone())
        .unwrap_or_default()
}

pub fn set_theme(cx: &mut App, next: Theme) {
    cx.set_global(GlassThemeGlobal(next));
}

pub fn toggle_theme(cx: &mut App) {
    let next = theme(cx).toggle();
    set_theme(cx, next);
}

pub type Action = Rc<dyn Fn(&mut Window, &mut App)>;
pub type BoolAction = Rc<dyn Fn(bool, &mut Window, &mut App)>;
pub type IndexAction = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub type ValueAction = Rc<dyn Fn(f32, &mut Window, &mut App)>;
pub type TextAction = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A 120 Hz stepper for springs. The future is polled on the main thread and
/// stops as soon as the component reports that it is at rest.
pub fn start_ticker<T: 'static>(
    window: &Window,
    cx: &mut Context<T>,
    mut tick: impl FnMut(&mut T, &mut Context<T>) -> bool + 'static,
) {
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(8))
                .await;
            let keep = this.update(cx, |this, cx| tick(this, cx)).unwrap_or(false);
            if !keep {
                break;
            }
        }
    })
    .detach();
}

/// Registers window-level move/up handlers for an active drag. GPUI clears
/// window listeners after each frame, so a component that is still dragging
/// re-registers them from its paint pass.
pub fn install_pointer_drag<E: 'static>(
    window: &mut Window,
    entity: gpui::Entity<E>,
    on_move: fn(&mut E, gpui::Point<gpui::Pixels>, &mut Window, &mut Context<E>),
    on_up: fn(&mut E, gpui::Point<gpui::Pixels>, &mut Window, &mut Context<E>),
) {
    use gpui::{MouseButton, MouseMoveEvent, MouseUpEvent};

    let move_entity = entity.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        move_entity.update(cx, |this, cx| {
            on_move(this, event.position, &mut *window, cx)
        });
    });
    let up_entity = entity.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, _, window, cx| {
        if event.button != MouseButton::Left {
            return;
        }
        up_entity.update(cx, |this, cx| on_up(this, event.position, window, cx));
    });
}

/// Registers a window-level touch-drag listener. Components check whether
/// the gesture began inside their bounds before claiming it, so a touch on a
/// button never steals a page scroll outside the button.
pub fn install_touch_listener<E: 'static>(
    window: &mut Window,
    entity: gpui::Entity<E>,
    on_touch: fn(&mut E, &gpui::TouchDragEvent, &mut Window, &mut Context<E>),
) {
    window.on_mouse_event(move |event: &gpui::TouchDragEvent, phase, window, cx| {
        if phase != gpui::DispatchPhase::Bubble {
            return;
        }
        entity.update(cx, |this, cx| on_touch(this, event, window, cx));
    });
}

/// Registers a phased touch long-press listener. The component claims the
/// gesture only when it starts inside its own bounds.
pub fn install_long_press_listener<E: 'static>(
    window: &mut Window,
    entity: gpui::Entity<E>,
    on_long_press: fn(&mut E, &gpui::LongPressEvent, &mut Window, &mut Context<E>),
) {
    window.on_mouse_event(move |event: &gpui::LongPressEvent, phase, window, cx| {
        if phase != gpui::DispatchPhase::Bubble {
            return;
        }
        entity.update(cx, |this, cx| on_long_press(this, event, window, cx));
    });
}

/// Wall clock used by the spring tickers. Kept as a tiny type so components
/// do not each invent their own time base.
#[derive(Debug)]
pub struct Clock {
    start: web_time::Instant,
    last: web_time::Instant,
}

impl Clock {
    pub fn new() -> Self {
        let now = web_time::Instant::now();
        Self {
            start: now,
            last: now,
        }
    }

    pub fn now_seconds(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    pub fn dt(&mut self) -> f32 {
        let now = web_time::Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        dt.clamp(0.0, 0.05)
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

pub use button::GlassButton;
pub use controls::{
    GlassBadge, GlassButtonGroup, GlassCheckbox, GlassChip, GlassColorSwatches, GlassKnob,
    GlassPageIndicator, GlassProgressBar, GlassProgressRing, GlassRadio, GlassRangeSlider,
    GlassRating, GlassSpinner, GlassStepper,
};
pub use input::{GlassInput, GlassSearchField};
pub use menu::{GlassMenu, GlassMenuItem};
pub use navigation::{
    GlassBackButton, GlassDock, GlassListSection, GlassListTile, GlassNavigationBar,
    GlassScrollArea, GlassSidebar, GlassToolbar,
};
pub use overlays::{
    GlassContextMenu, GlassDialog, GlassPopover, GlassSheet, GlassToast, GlassTooltip,
    glass_alert_dialog,
};
pub use pickers::{GlassCalendar, GlassDatePicker, GlassPicker, GlassTimePicker};
pub use segmented::GlassSegmentedControl;
pub use slider::GlassSlider;
pub use surface::{Glass, GlassPanel, GlassSurface, GlassVariant};
pub use switch::GlassSwitch;
pub use tab_bar::{GlassTab, GlassTabBar};

// GLISSE's component names map onto the same implementations where the
// material, physics and API are identical.
pub type GlassModal = GlassDialog;
pub type GlassAlertDialog = GlassDialog;
pub type GlassSelect = GlassMenu;
pub type GlassCombobox = GlassMenu;
pub type GlassActivityIndicator = GlassSpinner;
