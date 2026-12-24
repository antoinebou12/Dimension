//! Example: WASM ICP (Iterative Closest Point) API.
//! Run with: cargo run --example wasm_icp --features wasm
//!
//! Demonstrates icp_run_wasm and icp_step_wasm: 3×N point clouds, rigid alignment.

#![cfg_attr(not(feature = "wasm"), allow(dead_code))]

#[cfg(not(feature = "wasm"))]
fn main() {
    eprintln!("Build with: cargo run --example wasm_icp --features wasm");
}

#[cfg(feature = "wasm")]
fn main() {
    use mathlib::wasm::{WasmMatrix, icp_run_wasm, icp_step_wasm};

    // Reference: 3 points in a column (3×3 matrix)
    let mut target = WasmMatrix::new(3, 3);
    target.set(0, 0, 0.0);
    target.set(1, 0, 0.0);
    target.set(2, 0, 0.0);
    target.set(0, 1, 1.0);
    target.set(1, 1, 0.0);
    target.set(2, 1, 0.0);
    target.set(0, 2, 0.5);
    target.set(1, 2, 1.0);
    target.set(2, 2, 0.0);

    // Source: same points shifted by (0.2, 0.1, 0)
    let mut source = WasmMatrix::new(3, 3);
    source.set(0, 0, 0.2);
    source.set(1, 0, 0.1);
    source.set(2, 0, 0.0);
    source.set(0, 1, 1.2);
    source.set(1, 1, 0.1);
    source.set(2, 1, 0.0);
    source.set(0, 2, 0.7);
    source.set(1, 2, 1.1);
    source.set(2, 2, 0.0);

    let result = icp_run_wasm(&source, &target, 1e-9, 20).expect("icp_run");
    let err = js_sys::Reflect::get(&result, &"error".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(-1.0);
    let iters = js_sys::Reflect::get(&result, &"iterations".into())
        .ok()
        .and_then(|v| v.as_f64())
        .map(|x| x as u32)
        .unwrap_or(0);
    println!("ICP run: error = {:.6}, iterations = {}", err, iters);
    assert!(
        err >= 0.0 && err < 0.01,
        "ICP should converge for this pair"
    );

    // One step from identity transform
    let identity: Vec<f64> = (0..16)
        .map(|i| if i % 5 == 0 { 1.0 } else { 0.0 })
        .collect();
    let step_result = icp_step_wasm(&source, &target, &identity).expect("icp_step");
    let step_err = js_sys::Reflect::get(&step_result, &"error".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(-1.0);
    println!("ICP step (from identity): error = {:.6}", step_err);

    println!("wasm_icp example OK");
}
