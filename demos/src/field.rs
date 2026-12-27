//! Signed distance fields: slices, ray marches and a small renderer.

use crate::vector;
use collision::sdf::{Torus, difference, rounded, smooth_union, union};
use collision::{Aabb, Obb, Sdf, SdfGrid, Sphere, sdf_sphere_contact};
use wasm_bindgen::prelude::*;

const NO_TURN: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// Half the size of the region that [`Field::grid`] samples.
const REGION: f32 = 2.0;

/// A scene made of a ball and a box that move and combine, or of a ring.
#[wasm_bindgen]
pub struct Field {
    field: Box<dyn Fn([f32; 3]) -> f32>,
}

#[wasm_bindgen]
impl Field {
    /// Combines a ball at (`x`, `y`) with a box in the middle.
    ///
    /// `kind` is `"union"`, `"smooth"`, `"difference"`, `"rounded"` (the box alone) or `"ring"`.
    /// `blend` is the size of the fillet or the rounding radius.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: &str, x: f32, y: f32, blend: f32) -> Result<Field, JsError> {
        let ball = Sphere::new([x, y, 0.0], 0.6);
        let slab = Obb::new([0.0, -0.2, 0.0], [0.8, 0.45, 0.6], NO_TURN);
        let ring = Torus {
            center: [0.0; 3],
            major: 0.9,
            minor: 0.3,
        };
        let field: Box<dyn Fn([f32; 3]) -> f32> = match kind {
            "union" => boxed(union(slab, ball)),
            "smooth" => boxed(smooth_union(slab, ball, blend)),
            "difference" => boxed(difference(slab, ball)),
            "rounded" => boxed(rounded(slab, blend)),
            "ring" => boxed(ring),
            other => return Err(JsError::new(&format!("unknown field {other:?}"))),
        };
        Ok(Self { field })
    }

    /// The same field stored on a grid with `resolution` samples per axis.
    pub fn grid(&self, resolution: usize) -> Result<Field, JsError> {
        if !(2..=128).contains(&resolution) {
            return Err(JsError::new("resolution must be from 2 to 128"));
        }
        let bounds = Aabb::new([-REGION; 3], [REGION; 3]);
        let grid = SdfGrid::sample(&self.field, bounds, [resolution; 3]);
        Ok(Self { field: boxed(grid) })
    }

    /// Distance at one point.
    pub fn distance(&self, point: &[f32]) -> Result<f32, JsError> {
        Ok((self.field)(vector("point", point)?))
    }

    /// Outward direction at one point.
    pub fn normal(&self, point: &[f32]) -> Result<Vec<f32>, JsError> {
        Ok(self.field.normal(vector("point", point)?).to_vec())
    }

    /// Distances on the plane z = 0, row by row from the top, for an image of
    /// `width` × `height` that spans `half_width` to each side of the origin.
    #[must_use]
    pub fn slice(&self, width: usize, height: usize, half_width: f32) -> Vec<f32> {
        let pixel = 2.0 * half_width / width as f32;
        let mut out = Vec::with_capacity(width * height);
        for row in 0..height {
            let y = (0.5 * height as f32 - row as f32 - 0.5) * pixel;
            for column in 0..width {
                let x = (column as f32 + 0.5) * pixel - half_width;
                out.push((self.field)([x, y, 0.0]));
            }
        }
        out
    }

    /// Sphere tracing: position and distance at every step (four numbers), at most `limit` steps.
    ///
    /// Same stepping rule as [`Sdf::sphere_trace`].
    pub fn march(
        &self,
        origin: &[f32],
        direction: &[f32],
        limit: usize,
    ) -> Result<Vec<f32>, JsError> {
        let (o, dir) = (vector("origin", origin)?, vector("direction", direction)?);
        let length = dir.iter().map(|c| c * c).sum::<f32>().sqrt();
        if length <= 0.0 {
            return Err(JsError::new("direction must not be zero"));
        }
        let mut out = Vec::new();
        let mut t = 0.0;
        for _ in 0..limit {
            let p: [f32; 3] = std::array::from_fn(|i| o[i] + t * dir[i] / length);
            let d = (self.field)(p);
            out.extend(p);
            out.push(d);
            if d < 1e-3 || t > 8.0 {
                break;
            }
            t += d;
        }
        Ok(out)
    }

    /// Contact of a ball with the field: normal (ball toward field), point on the ball, point on
    /// the surface, gap. Empty when the ball is more than `margin` away.
    pub fn contact(&self, center: &[f32], radius: f32, margin: f32) -> Result<Vec<f32>, JsError> {
        let ball = Sphere::new(vector("center", center)?, radius);
        let Some(m) = sdf_sphere_contact(&ball, &self.field, margin) else {
            return Ok(Vec::new());
        };
        let p = m.points()[0];
        let mut out = m.normal.to_vec();
        out.extend(p.on_a);
        out.extend(p.on_b);
        out.push(p.separation);
        Ok(out)
    }

    /// Renders the scene by sphere tracing. Returns two bytes per pixel: brightness (0 = empty)
    /// and the number of steps the ray took.
    #[must_use]
    pub fn render(&self, width: usize, height: usize, yaw: f32, pitch: f32) -> Vec<u8> {
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        let turn = |v: [f32; 3]| {
            let [x, y, z] = [v[0], cp * v[1] + sp * v[2], cp * v[2] - sp * v[1]];
            [cy * x + sy * z, y, cy * z - sy * x]
        };
        let forward = turn([0.0, 0.0, -1.0]);
        let light = turn([0.45, 0.75, 0.5]);
        let pixel = 3.6 / height as f32;
        let mut out = Vec::with_capacity(2 * width * height);
        for row in 0..height {
            for column in 0..width {
                let u = (column as f32 + 0.5 - 0.5 * width as f32) * pixel;
                let v = (0.5 * height as f32 - row as f32 - 0.5) * pixel;
                let origin = turn([u, v, 4.0]);
                let (mut t, mut steps, mut shade) = (0.0, 0, 0.0);
                while t < 8.0 && steps < 96 {
                    let p = std::array::from_fn(|i| origin[i] + t * forward[i]);
                    let d = (self.field)(p);
                    steps += 1;
                    if d < 2e-3 {
                        let n = self.field.normal(p);
                        let facing: f32 = (0..3).map(|i| n[i] * light[i]).sum();
                        shade = 0.32 + 0.68 * (0.5 + 0.5 * facing).powi(2);
                        break;
                    }
                    t += d;
                }
                out.extend([(255.0 * shade) as u8, steps as u8]);
            }
        }
        out
    }
}

fn boxed(field: impl Sdf + 'static) -> Box<dyn Fn([f32; 3]) -> f32> {
    Box::new(move |p| field.distance(p))
}
