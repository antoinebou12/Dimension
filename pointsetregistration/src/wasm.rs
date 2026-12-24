//! WASM bindings for the ICP demo: global state and JavaScript-callable functions.
//!
//! Used when building for `wasm32`; the demo uses these to set point clouds, run ICP, and
//! read back the transform and correspondence lines.

use crate::IcpDemoState;
use wasm_bindgen::prelude::*;

static mut STATE: Option<IcpDemoState> = None;

fn state() -> &'static mut IcpDemoState {
    unsafe {
        if STATE.is_none() {
            STATE = Some(IcpDemoState::new());
        }
        STATE.as_mut().unwrap()
    }
}

#[wasm_bindgen(js_name = setReferencePoints)]
pub fn set_reference_points(n: usize, data: &[f64]) {
    state().set_reference(n, data);
}

#[wasm_bindgen(js_name = setSourcePoints)]
pub fn set_source_points(n: usize, data: &[f64]) {
    state().set_source(n, data);
}

#[wasm_bindgen(js_name = resetIcp)]
pub fn reset_icp() {
    state().reset();
}

#[wasm_bindgen(js_name = stepIcp)]
pub fn step_icp() -> f64 {
    state().step()
}

#[wasm_bindgen(js_name = runIcp)]
pub fn run_icp(epsilon: f64, max_iter: usize) -> JsValue {
    let (err, iters) = state().run(epsilon, max_iter);
    let obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&obj, &"error".into(), &err.into());
    let _ = js_sys::Reflect::set(&obj, &"iterations".into(), &(iters as u32).into());
    obj.into()
}

#[wasm_bindgen(js_name = getLastError)]
pub fn get_last_error() -> f64 {
    state().last_error()
}

#[wasm_bindgen(js_name = getTransform)]
pub fn get_transform() -> Vec<f64> {
    let mut out = vec![0.0_f64; 16];
    state().get_transform(&mut out);
    out
}

#[wasm_bindgen(js_name = getTransformedSource)]
pub fn get_transformed_source() -> Vec<f64> {
    let n = state().point_count();
    let mut out = vec![0.0_f64; n * 3];
    state().get_transformed_source(&mut out);
    out
}

#[wasm_bindgen(js_name = getPointCount)]
pub fn get_point_count() -> usize {
    state().point_count()
}

#[wasm_bindgen(js_name = getReferencePoints)]
pub fn get_reference_points() -> Vec<f64> {
    let n = state().point_count();
    let mut out = vec![0.0_f64; n * 3];
    state().get_reference_points(&mut out);
    out
}

#[wasm_bindgen(js_name = hasCorrespondence)]
pub fn has_correspondence() -> bool {
    state().has_correspondence()
}

#[wasm_bindgen(js_name = getLastCorrespondenceA)]
pub fn get_last_correspondence_a() -> Vec<f64> {
    let n = state().point_count() * 3;
    let mut out = vec![0.0_f64; n];
    state().get_last_correspondence_a(&mut out);
    out
}

#[wasm_bindgen(js_name = getLastCorrespondenceB)]
pub fn get_last_correspondence_b() -> Vec<f64> {
    let n = state().point_count() * 3;
    let mut out = vec![0.0_f64; n];
    state().get_last_correspondence_b(&mut out);
    out
}
