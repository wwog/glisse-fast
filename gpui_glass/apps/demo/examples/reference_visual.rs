use std::sync::Arc;

use glass_theme::Theme;
use gpui::{App, AppContext as _, px, size};
use liquid_components::GlassThemeGlobal;

fn main() -> anyhow::Result<()> {
    let platform = gpui_platform::current_platform(true);
    let text_system = platform.text_system();
    let mut cx = gpui::HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    let window = cx.open_window(size(px(430.0), px(775.0)), move |_, cx: &mut App| {
        cx.set_global(GlassThemeGlobal(Theme::dark()));
        cx.new(gpui_glass_demo::reference::ReferenceSettings::new)
    })?;
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into())?;
    image.save("/tmp/gpui_glass_reference.png")?;
    println!(
        "saved /tmp/gpui_glass_reference.png {}x{}",
        image.width(),
        image.height()
    );
    Ok(())
}
