use std::{cell::RefCell, rc::Rc, sync::Arc};

use glass_theme::Theme;
use gpui::{
    AppContext as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, point, px, size,
};
use liquid_components::GlassThemeGlobal;

fn main() -> anyhow::Result<()> {
    let platform = gpui_platform::current_platform(true);
    let text_system = platform.text_system();
    let mut cx = gpui::HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    let slot = Rc::new(RefCell::new(None));
    let slot2 = slot.clone();
    let window = cx.open_window(size(px(500.0), px(701.0)), move |_, cx| {
        cx.set_global(GlassThemeGlobal(Theme::dark()));
        let demo = cx.new(gpui_glass_demo::Demo::new);
        *slot2.borrow_mut() = Some(demo.clone());
        demo
    })?;
    cx.run_until_parked();
    let handle = window.into();
    let demo = slot.borrow().clone().unwrap();
    let _ = cx.update_window(handle, |_, window, cx| {
        let _ = window.draw(cx);
    });

    let bounds = cx
        .update(|cx| demo.read(cx).continue_button.read(cx).bounds())
        .unwrap();
    println!("button bounds {bounds:?}");
    let start = bounds.center();
    let state = |cx: &mut gpui::HeadlessAppContext| {
        cx.update(|cx| demo.read(cx).continue_button.read(cx).debug_state())
    };
    let mut send = |cx: &mut gpui::HeadlessAppContext, event: PlatformInput| {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(event, cx);
        })
        .unwrap();
    };
    send(
        &mut cx,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: start,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        }),
    );
    let s = state(&mut cx);
    println!("down {s:?}");
    for (label, dx) in [("right+80", 80.0), ("center", 0.0), ("left-80", -80.0)] {
        send(
            &mut cx,
            PlatformInput::MouseMove(MouseMoveEvent {
                position: point(start.x + px(dx), start.y),
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            }),
        );
        let s = state(&mut cx);
        println!("{label} {s:?}");
    }
    send(
        &mut cx,
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: point(start.x - px(80.0), start.y),
            modifiers: Modifiers::default(),
            click_count: 1,
        }),
    );
    let s = state(&mut cx);
    println!("up {s:?}");

    let tab_bounds = cx
        .update(|cx| demo.read(cx).tabs.read(cx).bounds())
        .unwrap();
    println!(
        "tabs {tab_bounds:?} before {:?}",
        cx.update(|cx| demo.read(cx).tabs.read(cx).debug_state())
    );
    let studio = point(
        tab_bounds.origin.x + px(4.0 + 72.0 + 36.0),
        tab_bounds.origin.y + px(30.0),
    );
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: studio,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
    })?;
    println!(
        "tabs down {:?}",
        cx.update(|cx| demo.read(cx).tabs.read(cx).debug_state())
    );
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: studio,
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
            cx,
        );
    })?;
    println!(
        "tabs up {:?}",
        cx.update(|cx| demo.read(cx).tabs.read(cx).debug_state())
    );

    let wifi = cx.update(|cx| demo.read(cx).wifi.read(cx).debug_state());
    println!("wifi {wifi:?}");

    // Native touch-drag through the same TouchDragEvent path used on the web.
    let seg_bounds = cx
        .update(|cx| demo.read(cx).segmented.read(cx).bounds())
        .unwrap();
    println!(
        "seg bounds {seg_bounds:?} before {:?}",
        cx.update(|cx| demo.read(cx).segmented.read(cx).debug_state())
    );
    let week = point(
        seg_bounds.origin.x + px(84.0 + 42.0),
        seg_bounds.origin.y + px(16.0),
    );
    let month = point(
        seg_bounds.origin.x + px(84.0 * 2.0 + 42.0),
        seg_bounds.origin.y + px(16.0),
    );
    for (phase, pos) in [
        (gpui::TouchPhase::Started, week),
        (gpui::TouchPhase::Moved, month),
    ] {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::TouchDrag(gpui::TouchDragEvent {
                    phase,
                    start_position: week,
                    position: pos,
                }),
                cx,
            );
        })?;
        println!(
            "seg touch {phase:?} {:?}",
            cx.update(|cx| demo.read(cx).segmented.read(cx).debug_state())
        );
    }
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::TouchDrag(gpui::TouchDragEvent {
                phase: gpui::TouchPhase::Ended,
                start_position: week,
                position: week,
            }),
            cx,
        );
    })?;
    println!(
        "seg touch ended {:?}",
        cx.update(|cx| demo.read(cx).segmented.read(cx).debug_state())
    );
    Ok(())
}
