use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

use glass_theme::Theme;
use gpui::{
    App, AppContext as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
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
    let slot_for_window = slot.clone();
    let window = cx.open_window(size(px(1320.0), px(900.0)), move |_, cx| {
        cx.set_global(GlassThemeGlobal(Theme::dark()));
        let demo = cx.new(gpui_glass_demo::Demo::new);
        *slot_for_window.borrow_mut() = Some(demo.clone());
        demo
    })?;
    cx.run_until_parked();
    let handle = window.into();
    let demo = slot.borrow().clone().expect("demo entity");

    let draw = |cx: &mut gpui::HeadlessAppContext, handle: gpui::AnyWindowHandle| {
        cx.update_window(handle, |_, window, cx| {
            let _ = window.draw(cx);
        })
        .expect("draw");
    };
    let shot = |cx: &mut gpui::HeadlessAppContext, handle: gpui::AnyWindowHandle, path: &str| {
        cx.capture_screenshot(handle)
            .expect("screenshot")
            .save(path)
            .expect("save");
        println!("saved {path}");
    };

    // Menu open.
    cx.update(|cx| {
        demo.update(cx, |this, cx| {
            this.menu.update(cx, |menu, cx| menu.set_open(true, cx));
            this.toast_open = false;
            cx.notify();
        });
    });
    draw(&mut cx, handle);
    shot(&mut cx, handle, "/tmp/glass_menu_open.png");

    // Close menu, open sheet.
    cx.update(|cx| {
        demo.update(cx, |this, cx| {
            this.menu.update(cx, |menu, cx| menu.set_open(false, cx));
            this.sheet.update(cx, |sheet, cx| sheet.show(cx));
            this.sheet_open = true;
            cx.notify();
        });
    });
    draw(&mut cx, handle);
    println!(
        "sheet open flag {}",
        cx.update(|cx| demo.read(cx).sheet_open)
    );
    shot(&mut cx, handle, "/tmp/glass_sheet_open.png");

    // Close sheet, open dialog.
    cx.update(|cx| {
        demo.update(cx, |this, cx| {
            this.sheet.update(cx, |sheet, cx| sheet.hide(cx));
            this.dialog_open = true;
            cx.notify();
        });
    });
    draw(&mut cx, handle);
    shot(&mut cx, handle, "/tmp/glass_dialog_open.png");

    cx.update(|cx| {
        demo.update(cx, |this, cx| {
            this.dialog_open = false;
            this.sheet_open = false;
            this.sheet.update(cx, |sheet, cx| sheet.hide(cx));
            this.toast_open = false;
            cx.notify();
        });
    });
    cx.run_until_parked();
    draw(&mut cx, handle);
    draw(&mut cx, handle);
    println!(
        "sheet closed flag {}",
        cx.update(|cx| demo.read(cx).sheet_open)
    );

    // Real pointer press + pull on Continue. The layout box must not change;
    // the path is stretched inside it.
    let button_bounds = cx
        .update(|cx| demo.read(cx).continue_button.read(cx).bounds())
        .expect("button bounds");
    let start = button_bounds.center();
    let end = point(start.x + px(36.0), start.y + px(14.0));
    println!(
        "button bounds {:?} start {start:?} end {end:?}",
        button_bounds
    );
    cx.update_window(handle, |_, window, cx| {
        let result = window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: start,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        println!("down result {:?}", result);
    })?;
    draw(&mut cx, handle);
    println!(
        "after down {:?}",
        cx.update(|cx| demo.read(cx).continue_button.read(cx).debug_state())
    );
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: end,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            }),
            cx,
        );
    })?;
    std::thread::sleep(Duration::from_millis(30));
    draw(&mut cx, handle);
    println!(
        "after move {:?}",
        cx.update(|cx| demo.read(cx).continue_button.read(cx).debug_state())
    );
    let after_bounds = cx
        .update(|cx| demo.read(cx).continue_button.read(cx).bounds())
        .expect("after bounds");
    assert_eq!(
        button_bounds, after_bounds,
        "layout box must not change during a pull"
    );
    println!("layout invariant: {button_bounds:?} == {after_bounds:?}");
    shot(&mut cx, handle, "/tmp/glass_button_pull.png");
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: end,
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
            cx,
        );
    })?;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(8));
        cx.advance_clock(Duration::from_millis(8));
        cx.run_until_parked();
        draw(&mut cx, handle);
    }
    shot(&mut cx, handle, "/tmp/glass_button_release.png");

    // Real long press: press the Home tab, hold past 350 ms, and let the
    // component's ticker open its popover.
    let tab_bounds = cx
        .update(|cx| demo.read(cx).tabs.read(cx).bounds())
        .expect("tab bounds");
    let home = point(
        tab_bounds.origin.x + px(4.0 + 42.0),
        tab_bounds.origin.y + px(30.0),
    );
    println!("tab bar bounds {tab_bounds:?} home {home:?}");
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: home,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
    })?;
    draw(&mut cx, handle);
    std::thread::sleep(Duration::from_millis(420));
    cx.advance_clock(Duration::from_millis(420));
    cx.run_until_parked();
    draw(&mut cx, handle);
    shot(&mut cx, handle, "/tmp/glass_tab_longpress.png");
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: home,
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
            cx,
        );
    })?;

    Ok(())
}
