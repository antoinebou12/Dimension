//! WASM bindings for ICP (Iterative Closest Point): point cloud rigid alignment.

use wasm_bindgen::prelude::*;

use crate::decomposition::icp::{icp_run, icp_step};
use crate::{Matrix4f, Storage};

use super::matrix::WasmMatrix;

/// Run ICP until convergence. Source and target are 3×N (points as columns).
/// Returns the final 4×4 transform (column-major, 16 elements), final error, and iteration count.
#[wasm_bindgen(js_name = icpRun)]
pub fn icp_run_wasm(
    source: &WasmMatrix,
    target: &WasmMatrix,
    epsilon: f64,
    max_iter: usize,
) -> Result<JsValue, JsError> {
    if source.rows() != 3 || target.rows() != 3 {
        return Err(JsError::new("ICP expects 3×N matrices (3 rows)"));
    }
    if source.cols() != target.cols() {
        return Err(JsError::new(
            "Source and target must have the same number of points",
        ));
    }
    let mut transform = Matrix4f::with_storage(4, 4, Storage::Column);
    transform.set_identity();
    let (err, iters) = icp_run(
        &source.inner,
        &target.inner,
        &mut transform,
        epsilon,
        max_iter,
    );
    let mut arr = vec![0.0_f64; 16];
    for i in 0..4 {
        for j in 0..4 {
            arr[j * 4 + i] = f64::from(transform.get(i, j));
        }
    }
    let obj = js_sys::Object::new();
    set(
        &obj,
        "transform",
        &js_sys::Float64Array::from(arr.as_slice()).into(),
    )?;
    set(&obj, "error", &err.into())?;
    set(&obj, "iterations", &(iters as u32).into())?;
    Ok(obj.into())
}

/// One ICP step: current transform applied to source, nearest-neighbor, best-fit rigid.
/// Returns the delta 4×4 (column-major, 16 elements) to apply as T = delta * T, and current error.
#[wasm_bindgen(js_name = icpStep)]
pub fn icp_step_wasm(
    source: &WasmMatrix,
    target: &WasmMatrix,
    transform_array: &[f64],
) -> Result<JsValue, JsError> {
    if source.rows() != 3 || target.rows() != 3 {
        return Err(JsError::new("ICP expects 3×N matrices (3 rows)"));
    }
    if source.cols() != target.cols() {
        return Err(JsError::new(
            "Source and target must have the same number of points",
        ));
    }
    if transform_array.len() < 16 {
        return Err(JsError::new(
            "Transform must have at least 16 elements (4×4 column-major)",
        ));
    }
    let mut t = Matrix4f::with_storage(4, 4, Storage::Column);
    for i in 0..4 {
        for j in 0..4 {
            t.set(i, j, transform_array[j * 4 + i] as f32);
        }
    }
    let (delta, err) = icp_step(&source.inner, &target.inner, &t);
    let mut arr = vec![0.0_f64; 16];
    for i in 0..4 {
        for j in 0..4 {
            arr[j * 4 + i] = f64::from(delta.get(i, j));
        }
    }
    let obj = js_sys::Object::new();
    set(
        &obj,
        "transformDelta",
        &js_sys::Float64Array::from(arr.as_slice()).into(),
    )?;
    set(&obj, "error", &err.into())?;
    Ok(obj.into())
}

fn set(object: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsError> {
    js_sys::Reflect::set(object, &key.into(), value)
        .map(|_| ())
        .map_err(|_| JsError::new(&format!("could not set the property `{key}`")))
}
