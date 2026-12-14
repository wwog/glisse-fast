use std::sync::Arc;

use glass_theme::Theme;
use gpui::{App, AppContext as _, px, size};
use liquid_components::GlassThemeGlobal;

fn capture(mode: Theme, path: &str) -> anyhow::Result<()> {
    let platform = gpui_platform::current_platform(true);
    let text_system = platform.text_system();
    let mut cx = gpui::HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    let window = cx.open_window(size(px(1320.0), px(1500.0)), move |_, cx: &mut App| {
        cx.set_global(GlassThemeGlobal(mode));
        cx.new(gpui_glass_demo::Demo::new)
    })?;
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into())?;
    image.save(path)?;
    println!("saved {path} {}x{}", image.width(), image.height());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    capture(Theme::dark(), "/tmp/gpui_glass_demo_dark.png")?;
    capture(Theme::light(), "/tmp/gpui_glass_demo_light.png")?;
    Ok(())
}
