//! Winding numbers along rays in any direction, and through a slice of a mesh.

use crate::vector;
use geometry::wasm::WasmTriMesh;
use geometry::{Crossing, InsideTest};
use wasm_bindgen::prelude::*;

/// Winding numbers of a mesh, with rays in one direction of the plane z = 0.
///
/// [`InsideTest`] sends its rays along +X. For another direction, the mesh turns the other way.
#[wasm_bindgen]
pub struct Winding {
    test: InsideTest,
    sin: f64,
    cos: f64,
}

impl Winding {
    /// Turns a point in the same way as the mesh.
    fn turned(&self, [x, y, z]: [f32; 3]) -> [f64; 3] {
        let [x, y, z] = [x, y, z].map(f64::from);
        [self.cos * x + self.sin * y, self.cos * y - self.sin * x, z]
    }

    fn ordered(&self, point: [f64; 3]) -> Vec<Crossing> {
        let mut all: Vec<_> = self.test.crossings(point).collect();
        all.sort_by(|a, b| a.x.total_cmp(&b.x));
        all
    }
}

#[wasm_bindgen]
impl Winding {
    /// Prepares a mesh for rays that go up by `angle`, in radians from the X axis.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(mesh: &WasmTriMesh, angle: f32) -> Winding {
        let (sin, cos) = f64::from(angle).sin_cos();
        let (s, c) = (sin as f32, cos as f32);
        let turned = mesh
            .mesh()
            .map_positions(|[x, y, z]| [c * x + s * y, c * y - s * x, z]);
        Self {
            test: InsideTest::new(&turned),
            sin,
            cos,
        }
    }

    /// Sum of the crossings of one ray.
    pub fn number(&self, point: &[f32]) -> Result<i32, JsError> {
        Ok(self.test.winding(self.turned(vector("point", point)?)))
    }

    /// Average over rays in all directions, which also works next to a hole.
    pub fn average(&self, point: &[f32]) -> Result<f64, JsError> {
        let point = self.turned(vector("point", point)?);
        Ok(self.test.average_winding(point))
    }

    /// Where the ray from `point` crosses the surface, from near to far. Three numbers each: the
    /// distance, 1 if the ray leaves or -1 if it enters, and the index of the triangle.
    pub fn crossings(&self, point: &[f32]) -> Result<Vec<f32>, JsError> {
        let point = self.turned(vector("point", point)?);
        let numbers = |c: Crossing| [(c.x - point[0]) as f32, c.turn as f32, c.triangle as f32];
        Ok(self.ordered(point).into_iter().flat_map(numbers).collect())
    }

    /// The slice z = 0 of a closed mesh as thin rows from `low` to `high`, for rays along +X.
    ///
    /// One ray per row is enough: between two crossings, the number stays the same. Each stretch
    /// where it is not zero gives four numbers: the row, its start and end, and the winding number.
    #[must_use]
    pub fn rows(&self, low: f32, high: f32, count: usize) -> Vec<f32> {
        let mut out = Vec::new();
        for row in 0..count {
            let y = low + (high - low) * (row as f32 + 0.5) / count as f32;
            let crossings = self.ordered([-1e6, f64::from(y), 0.0]);
            // Passing a crossing takes its turn away from what is still ahead.
            let mut number: i32 = crossings.iter().map(|c| c.turn).sum();
            for pair in crossings.windows(2) {
                number -= pair[0].turn;
                if number != 0 && pair[1].x > pair[0].x {
                    let [from, to] = [pair[0].x, pair[1].x].map(|x| x as f32);
                    out.extend([row as f32, from, to, number as f32]);
                }
            }
        }
        out
    }

    /// Averages over all directions on the plane z = 0, for `columns` × `rows` cells of the
    /// rectangle from (`x0`, `y0`) to (`x1`, `y1`), row by row from the bottom.
    #[must_use]
    pub fn averages(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        columns: usize,
        rows: usize,
    ) -> Vec<f32> {
        let along = |a: f32, b: f32, i: usize, n: usize| a + (b - a) * (i as f32 + 0.5) / n as f32;
        (0..rows * columns)
            .map(|i| {
                let x = along(x0, x1, i % columns, columns);
                let y = along(y0, y1, i / columns, rows);
                self.test.average_winding(self.turned([x, y, 0.0])) as f32
            })
            .collect()
    }
}
