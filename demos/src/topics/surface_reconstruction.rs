//! Bindings of `geometry::reconstruct` for the page about surfaces from points.

use algorithms::fields::lines::contour;
use geometry::reconstruct::{GridField, PointCloud, plane_field, poisson_field, wanted_changes};
use geometry::scan::distances_to_mesh;
use geometry::wasm::WasmTriMesh;
use geometry::{GeometryError, scan_mesh};
use wasm_bindgen::prelude::*;

fn failed(error: GeometryError) -> JsError {
    JsError::new(&error.to_string())
}

fn rows<const N: usize>(flat: &[f32]) -> Result<Vec<[f32; N]>, JsError> {
    let (rows, rest) = flat.as_chunks::<N>();
    if !rest.is_empty() {
        return Err(JsError::new(&format!("points need {N} numbers each")));
    }
    Ok(rows.to_vec())
}

fn normals<const D: usize>(cloud: &PointCloud<D>) -> Vec<f32> {
    cloud.planes.iter().flat_map(|p| p.normal()).collect()
}

/// Pieces of the line at a level in a flat picture, as x and y of both ends in cells.
fn pieces(values: &[f32], width: usize, level: f32) -> Vec<f32> {
    let values: Vec<f64> = values.iter().map(|v| f64::from(*v)).collect();
    let lines = contour(&values, width, f64::from(level));
    lines.as_flattened().iter().map(|v| *v as f32).collect()
}

/// The points that a scanner measures from places around a mesh, see `geometry::scan_mesh`.
#[wasm_bindgen(js_name = scanMesh)]
pub fn scan(
    mesh: &WasmTriMesh,
    eyes: &[f32],
    count: usize,
    noise: f32,
) -> Result<Vec<f32>, JsError> {
    if count > 20_000 {
        return Err(JsError::new("this page scans at most 20000 points"));
    }
    let points = scan_mesh(mesh.mesh(), &rows::<3>(eyes)?, count, noise);
    Ok(points.into_flattened())
}

/// How far each point is from a mesh.
#[wasm_bindgen(js_name = distancesToMesh)]
pub fn distances(points: &[f32], mesh: &WasmTriMesh) -> Result<Vec<f32>, JsError> {
    Ok(distances_to_mesh(&rows::<3>(points)?, mesh.mesh()))
}

/// Points of a surface with their normals.
#[wasm_bindgen]
pub struct SurfaceCloud {
    cloud: PointCloud<3>,
}

#[wasm_bindgen]
impl SurfaceCloud {
    /// Finds the normals of points (xyz each) from `neighbors` points.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f32], neighbors: usize) -> Result<SurfaceCloud, JsError> {
        let cloud = PointCloud::new(rows(points)?, neighbors).map_err(failed)?;
        Ok(Self { cloud })
    }

    /// The normal of every point.
    #[must_use]
    pub fn normals(&self) -> Vec<f32> {
        normals(&self.cloud)
    }

    /// Pairs of points in the order in which one told the other which side is outside.
    #[must_use]
    pub fn tree(&self) -> Vec<u32> {
        self.cloud.tree().as_flattened().to_vec()
    }

    /// The points that made the plane of point `i`.
    pub fn neighbors(&self, i: usize) -> Result<Vec<u32>, JsError> {
        self.check(i)?;
        Ok(self.cloud.neighbors(i).to_vec())
    }

    /// The plane of point `i`: center, three axes with the normal first, and the spread along each.
    pub fn plane(&self, i: usize) -> Result<Vec<f32>, JsError> {
        self.check(i)?;
        let plane = &self.cloud.planes[i];
        Ok([&plane.center[..], plane.axes.as_flattened(), &plane.spread].concat())
    }

    /// The point closest to a place.
    #[must_use]
    pub fn closest(&self, x: f32, y: f32, z: f32) -> usize {
        let near = self.cloud.nearest([x, y, z], 1, f32::INFINITY);
        near.first().map_or(0, |&(_, i)| i as usize)
    }

    /// How far each place is from the closest point.
    pub fn gaps(&self, places: &[f32]) -> Result<Vec<f32>, JsError> {
        let nearest = |place| {
            let near = self.cloud.nearest(place, 1, f32::INFINITY);
            near.first().map_or(f32::INFINITY, |&(far, _)| far)
        };
        Ok(rows(places)?.into_iter().map(nearest).collect())
    }

    /// The function on a grid, from `"poisson"` or from the nearest `"plane"`.
    pub fn field(&self, method: &str, cells: usize) -> Result<SurfaceField, JsError> {
        let grid = GridField::around(&self.cloud, cells).map_err(failed)?;
        let field = match method {
            "poisson" => poisson_field(&self.cloud, grid),
            "plane" => plane_field(&self.cloud, grid),
            other => return Err(JsError::new(&format!("unknown method {other:?}"))),
        };
        Ok(SurfaceField { field })
    }

    fn check(&self, i: usize) -> Result<(), JsError> {
        if i < self.cloud.points().len() {
            Ok(())
        } else {
            Err(JsError::new("there is no such point"))
        }
    }
}

/// A function on a grid in space. Where it is higher than `level` is inside.
#[wasm_bindgen]
pub struct SurfaceField {
    field: GridField<3>,
}

#[wasm_bindgen]
impl SurfaceField {
    /// Cells along x, y and z.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cells(&self) -> Vec<usize> {
        self.field.cells.to_vec()
    }

    /// The corner with the lowest coordinates.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn min(&self) -> Vec<f32> {
        self.field.min.to_vec()
    }

    /// Side of a cell.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cell(&self) -> f32 {
        self.field.cell
    }

    /// The value on the surface.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn level(&self) -> f32 {
        self.field.level
    }

    /// The values at one height, `layer` cells above the lowest one. x runs fastest, then z.
    #[must_use]
    pub fn slice(&self, layer: usize) -> Vec<f32> {
        let [nx, ny, nz] = self.field.cells.map(|n| n + 1);
        let row = |z: usize| (z * ny + layer.min(ny - 1)) * nx;
        (0..nz)
            .flat_map(|z| &self.field.values[row(z)..][..nx])
            .copied()
            .collect()
    }

    /// Where the surface cuts through [`slice`](Self::slice): x and z of both ends of each piece.
    #[wasm_bindgen(js_name = sliceLine)]
    #[must_use]
    pub fn slice_line(&self, layer: usize) -> Vec<f32> {
        let field = &self.field;
        let mut line = pieces(&self.slice(layer), field.cells[0] + 1, field.level);
        for (i, v) in line.iter_mut().enumerate() {
            *v = field.min[2 * (i % 2)] + *v * field.cell;
        }
        line
    }

    /// The triangles where the function has the value `level`.
    #[must_use]
    pub fn surface(&self) -> WasmTriMesh {
        self.field.surface().into()
    }
}

/// Points of a curve in the plane with their normals, and the Poisson function for them.
#[wasm_bindgen]
pub struct CurveCloud {
    cloud: PointCloud<2>,
    field: GridField<2>,
}

#[wasm_bindgen]
impl CurveCloud {
    /// Finds the normals of points (xy each) from five of them, turns around those in `flipped`,
    /// and then finds the function on a grid around the origin that is `width` cells wide and
    /// `height` cells high.
    #[wasm_bindgen(constructor)]
    pub fn new(
        points: &[f32],
        flipped: &[u32],
        cell: f32,
        width: usize,
        height: usize,
    ) -> Result<CurveCloud, JsError> {
        if width > 256 || height > 256 {
            return Err(JsError::new("this page has at most 256 cells on a side"));
        }
        let mut cloud = PointCloud::new(rows(points)?, 5).map_err(failed)?;
        for &i in flipped {
            if let Some(line) = cloud.planes.get_mut(i as usize) {
                line.flip();
            }
        }
        let cells = [width, height];
        let grid = GridField::new(cells.map(|n| -0.5 * n as f32 * cell), cell, cells);
        let field = poisson_field(&cloud, grid);
        Ok(Self { cloud, field })
    }

    /// The normal of every point.
    #[must_use]
    pub fn normals(&self) -> Vec<f32> {
        normals(&self.cloud)
    }

    /// Cells along x and y.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cells(&self) -> Vec<usize> {
        self.field.cells.to_vec()
    }

    /// The corner with the lowest coordinates.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn min(&self) -> Vec<f32> {
        self.field.min.to_vec()
    }

    /// Side of a cell.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cell(&self) -> f32 {
        self.field.cell
    }

    /// The value on the curve.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn level(&self) -> f32 {
        self.field.level
    }

    /// The function at the corners of the grid, row by row from below.
    #[must_use]
    pub fn values(&self) -> Vec<f32> {
        self.field.values.clone()
    }

    /// How much the points want the function to rise around each corner of the grid, in x and y.
    /// 1 is all the way from outside to inside, within one cell.
    #[must_use]
    pub fn wishes(&self) -> Vec<f32> {
        let wanted = wanted_changes(&self.cloud, &self.field);
        let step = [1, self.field.cells[0] + 1];
        // Half of the edge before the corner and half of the edge after it.
        let around = |i: usize, k: usize| {
            let before = i.checked_sub(step[k]).map_or(0.0, |j| wanted[j][k]);
            0.5 * (before + wanted[i][k])
        };
        (0..wanted.len())
            .flat_map(|i| [around(i, 0), around(i, 1)])
            .collect()
    }

    /// `count` values of the function along a line from left to right at height `y`.
    #[must_use]
    pub fn profile(&self, left: f32, right: f32, y: f32, count: usize) -> Vec<f32> {
        let field = &self.field;
        let top = field.place(field.cells);
        let at =
            |i: usize| left + (right - left) * i as f32 / count.max(2).saturating_sub(1) as f32;
        let value = |x: f32| {
            let outside = x < field.min[0] || x > top[0] || y < field.min[1] || y > top[1];
            if outside { 0.0 } else { field.value([x, y]) }
        };
        (0..count).map(|i| value(at(i))).collect()
    }

    /// The curve where the function has the value `level`: x and y of both ends of each piece.
    #[must_use]
    pub fn line(&self) -> Vec<f32> {
        let field = &self.field;
        let mut line = pieces(&field.values, field.cells[0] + 1, field.level);
        for (i, v) in line.iter_mut().enumerate() {
            *v = field.min[i % 2] + *v * field.cell;
        }
        line
    }
}
