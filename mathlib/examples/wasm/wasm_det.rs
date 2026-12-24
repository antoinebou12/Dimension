//! Example: WASM determinant via LU (WasmLu).
//! Run with: cargo run --example wasm_det --features wasm
//!
//! Demonstrates the same API that JavaScript would use: build a matrix, factor with WasmLu, call determinant().

#![cfg_attr(not(feature = "wasm"), allow(dead_code))]

#[cfg(not(feature = "wasm"))]
fn main() {
    eprintln!("Build with: cargo run --example wasm_det --features wasm");
}

#[cfg(feature = "wasm")]
fn main() {
    use mathlib::wasm::{WasmLu, WasmMatrix};

    // 2×2: [1 2; 3 4] -> det = 4 - 6 = -2
    let mut a = WasmMatrix::new(2, 2);
    a.set(0, 0, 1.0);
    a.set(0, 1, 2.0);
    a.set(1, 0, 3.0);
    a.set(1, 1, 4.0);
    let lu = WasmLu::new(&a).expect("LU of 2x2");
    let det = lu.det();
    println!("det([1 2; 3 4]) = {} (expected -2)", det);
    assert!((det - (-2.0)).abs() < 1e-10);

    // 3×3 identity -> det = 1
    let mut i = WasmMatrix::new(3, 3);
    i.set(0, 0, 1.0);
    i.set(1, 1, 1.0);
    i.set(2, 2, 1.0);
    let lu_i = WasmLu::new(&i).expect("LU of I");
    println!("det(I3) = {} (expected 1)", lu_i.det());
    assert!((lu_i.det() - 1.0).abs() < 1e-10);

    // 3×3 upper triangular [1 2 3; 0 4 5; 0 0 6] -> det = 24
    let mut u = WasmMatrix::new(3, 3);
    u.set(0, 0, 1.0);
    u.set(0, 1, 2.0);
    u.set(0, 2, 3.0);
    u.set(1, 1, 4.0);
    u.set(1, 2, 5.0);
    u.set(2, 2, 6.0);
    let lu_u = WasmLu::new(&u).expect("LU of upper tri");
    println!("det(upper tri) = {} (expected 24)", lu_u.det());
    assert!((lu_u.det() - 24.0).abs() < 1e-10);

    println!("wasm_det example OK");
}
