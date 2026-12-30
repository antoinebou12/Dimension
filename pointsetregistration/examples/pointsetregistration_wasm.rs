//! WASM entry point for point set registration demo.
//! Build with: `cargo build -p pointsetregistration --target wasm32-unknown-unknown --example pointsetregistration_wasm`

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
fn main() {}

// Without this, the linker drops the library and the page gets none of its functions.
#[cfg(target_arch = "wasm32")]
use pointsetregistration as _;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn main_js() -> Result<(), JsValue> {
    std::panic::set_hook(Box::new(|panic| console_error(&panic.to_string())));
    Ok(())
}
