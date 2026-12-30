//! Bindings of `geometry::path` for the page about paths. Points come as x, y and z.

use geometry::path::{Curve, Route, thin};
use wasm_bindgen::prelude::*;

/// A curve with an even speed along it.
#[wasm_bindgen]
pub struct PathRoute(Route);

#[wasm_bindgen]
impl PathRoute {
    /// `curve` is `straight`, `smooth` or `loose`.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f32], curve: &str, closed: bool) -> Result<Self, String> {
        let curve = match curve {
            "straight" => Curve::Straight,
            "smooth" => Curve::Smooth,
            "loose" => Curve::Loose,
            _ => return Err(format!("unknown curve {curve}")),
        };
        Ok(Self(Route::new(points.as_chunks().0, curve, closed)))
    }

    /// In the unit of the points.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> f32 {
        self.0.length()
    }

    /// Corners of the line that is drawn.
    pub fn line(&self) -> Vec<f32> {
        self.0.corners().as_flattened().to_vec()
    }

    /// The place at this distance from the start.
    pub fn at(&self, way: f32) -> Vec<f32> {
        self.0.at(way).to_vec()
    }

    /// Where the path goes at this distance from the start.
    pub fn direction(&self, way: f32) -> Vec<f32> {
        self.0.direction(way).to_vec()
    }

    /// How far a point is from the path.
    pub fn gap(&self, p: &[f32]) -> Result<f32, JsError> {
        let p = crate::vector("point", p)?;
        let near = self.0.at(self.0.nearest(p));
        Ok(collision::vec3::len(collision::vec3::sub(near, p)))
    }
}

/// The numbers of the points that a line needs, if no other point may be farther than `error` from
/// it.
#[wasm_bindgen(js_name = thinLine)]
#[must_use]
pub fn thin_line(points: &[f32], error: f32) -> Vec<u32> {
    let kept = thin(points.as_chunks().0, error).into_iter();
    kept.map(|k| k as u32).collect()
}
