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
#[wasm_bindgen(start)]
pub fn main_js() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    Ok(())
}
