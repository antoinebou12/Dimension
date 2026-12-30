//! WASM bindings for the view volume of a camera.

use wasm_bindgen::prelude::*;

use super::matrix::WasmMatrix32;
use crate::frustum::{
    between_lenses, clip_to_view, cube_to_world, depth_step, distance_at, is_in_view,
    project_point, squeeze_matrix,
};
use crate::math3d::Vector3f;
use crate::vector3;

fn check(matrices: &[&WasmMatrix32]) -> Result<(), JsError> {
    if matrices.iter().all(|m| m.rows() == 4 && m.cols() == 4) {
        return Ok(());
    }
    Err(JsError::new("a camera needs 4×4 matrices"))
}

/// Points from x, y, z in a row.
fn points_of(flat: &[f32]) -> impl Iterator<Item = Vector3f> {
    flat.as_chunks::<3>()
        .0
        .iter()
        .map(|&[x, y, z]| vector3(x, y, z))
}

/// True if a camera sees the point. The matrix is `projection.mul(view)`.
#[wasm_bindgen(js_name = isInView)]
pub fn is_in_view_wasm(
    view_projection: &WasmMatrix32,
    x: f32,
    y: f32,
    z: f32,
) -> Result<bool, JsError> {
    check(&[view_projection])?;
    Ok(is_in_view(view_projection.inner(), &vector3(x, y, z)))
}

/// The part of a flat convex polygon that a camera sees. Points are x, y, z in a row.
#[wasm_bindgen(js_name = clipToView)]
pub fn clip_to_view_wasm(
    view_projection: &WasmMatrix32,
    points: &[f32],
) -> Result<Vec<f32>, JsError> {
    check(&[view_projection])?;
    let polygon: Vec<_> = points_of(points).collect();
    let kept = clip_to_view(view_projection.inner(), &polygon);
    Ok(kept
        .iter()
        .flat_map(|p| [p.get(0), p.get(1), p.get(2)])
        .collect())
}

/// Where a camera sees points, given as x, y, z in a row. The result has four numbers for each: x, y
/// and z after the division by w, and then w. It also takes the matrix of `squeezeMatrix`.
#[wasm_bindgen(js_name = projectPoints)]
pub fn project_points_wasm(matrix: &WasmMatrix32, points: &[f32]) -> Result<Vec<f32>, JsError> {
    check(&[matrix])?;
    Ok(points_of(points)
        .flat_map(|p| project_point(matrix.inner(), &p))
        .collect())
}

/// Where a point of the projected cube (each number from -1 to 1) is in the world.
#[wasm_bindgen(js_name = cubeToWorld)]
pub fn cube_to_world_wasm(
    view: &WasmMatrix32,
    projection: &WasmMatrix32,
    x: f32,
    y: f32,
    z: f32,
) -> Result<Vec<f32>, JsError> {
    check(&[view, projection])?;
    let p = cube_to_world(view.inner(), projection.inner(), &vector3(x, y, z));
    Ok(vec![p.get(0), p.get(1), p.get(2)])
}

/// A matrix between the world (`amount` 0) and the cube of the projection (`amount` 1), which gets
/// edges of `2 * half`. Its result needs the division by w.
#[wasm_bindgen(js_name = squeezeMatrix)]
pub fn squeeze_matrix_wasm(
    view: &WasmMatrix32,
    projection: &WasmMatrix32,
    amount: f32,
    half: f32,
) -> Result<WasmMatrix32, JsError> {
    check(&[view, projection])?;
    let matrix = squeeze_matrix(view.inner(), projection.inner(), amount, half);
    Ok(WasmMatrix32::from_inner(matrix))
}

/// A lens between a perspective (`amount` 0) and an orthographic view (`amount` 1). Things at
/// `distance` keep their size if both matrices show them equally large.
#[wasm_bindgen(js_name = betweenLenses)]
pub fn between_lenses_wasm(
    perspective: &WasmMatrix32,
    orthographic: &WasmMatrix32,
    distance: f32,
    amount: f32,
) -> Result<WasmMatrix32, JsError> {
    check(&[perspective, orthographic])?;
    let matrix = between_lenses(perspective.inner(), orthographic.inner(), distance, amount);
    Ok(WasmMatrix32::from_inner(matrix))
}

/// The distance along the line of sight that gets a depth from -1 (near) to 1 (far).
#[wasm_bindgen(js_name = distanceAt)]
pub fn distance_at_wasm(projection: &WasmMatrix32, depth: f64) -> Result<f64, JsError> {
    check(&[projection])?;
    Ok(distance_at(projection.inner(), depth))
}

/// How far apart two surfaces must be for a depth buffer with `bits` bits to tell them apart.
#[wasm_bindgen(js_name = depthStep)]
pub fn depth_step_wasm(
    projection: &WasmMatrix32,
    distance: f64,
    bits: u32,
) -> Result<f64, JsError> {
    check(&[projection])?;
    Ok(depth_step(projection.inner(), distance, bits))
}
