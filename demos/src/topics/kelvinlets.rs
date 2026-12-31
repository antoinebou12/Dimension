//! Elastic sculpting of a list of points.

use algorithms::shapes::kelvinlets::Brush;
use wasm_bindgen::prelude::*;

/// Moves xyz triples with one elastic brush. The handle is a displacement for a
/// grab, an axis times angle for a twist, or a stretch in its first component.
///
/// # Errors
/// Returns an error for malformed triples, an unknown brush or an invalid radius.
#[wasm_bindgen]
pub fn sculpt(
    points: &[f32],
    center: &[f32],
    radius: f32,
    kind: &str,
    handle: &[f32],
) -> Result<Vec<f32>, String> {
    let center: [f32; 3] = center.try_into().map_err(|_| "expected an xyz center")?;
    let h: [f32; 3] = handle.try_into().map_err(|_| "expected an xyz handle")?;
    if !points.len().is_multiple_of(3) || !radius.is_finite() || radius <= 0.0 {
        return Err("expected xyz points and a positive radius".into());
    }
    let brush = match kind {
        "grab" => Brush::Grab(h),
        "twist" => Brush::Twist(h),
        "pinch" => Brush::Pinch(h[0]),
        _ => return Err("unknown brush".into()),
    };
    let mut out = points.to_vec();
    for p in out.as_chunks_mut::<3>().0 {
        let delta = brush.displacement(std::array::from_fn(|i| p[i] - center[i]), radius);
        for (v, d) in p.iter_mut().zip(delta) {
            *v += d;
        }
    }
    Ok(out)
}
