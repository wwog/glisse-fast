#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(not(target_family = "wasm"))]
fn main() -> anyhow::Result<()> {
    gpui_glass_demo::run()
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    if let Err(error) = gpui_glass_demo::run() {
        web_sys::console::error_1(&format!("gpui glass failed: {error:#}").into());
    }
}
