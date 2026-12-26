//! Heat and distances on a surface, and chains of cuts with exact numbers.
//!
//! JavaScript passes a point on a surface as four numbers: the index of its triangle and the
//! weights of the three corners, as [`pick_surface`] returns them.

use crate::vector;
use geometry::exact::{ExactGrid, ExactSolid, Int256, bits_needed, side_of_line};
use geometry::geodesic::{
    DistanceField, HeatFlow, HeatMethod, SurfacePath, SurfacePaths, SurfacePoint,
};
use geometry::wasm::WasmTriMesh;
use geometry::{CsgCut, CsgOp, TriMesh, csg_union, remesh_isotropic};
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

fn failed(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

fn point(numbers: &[f64]) -> Result<SurfacePoint, JsError> {
    match *numbers {
        [triangle, a, b, c, ..] if triangle >= 0.0 => Ok(SurfacePoint {
            triangle: triangle as usize,
            weights: [a, b, c],
        }),
        _ => Err(JsError::new("a point is a triangle and three weights")),
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    a.map(|v| v / dot(a, a).sqrt())
}

fn narrow(values: &[f64]) -> Vec<f32> {
    values.iter().map(|v| *v as f32).collect()
}

/// A shape with triangles of about the same size: `duck`, `ring`, `knot` or `ball`.
#[wasm_bindgen(js_name = surfaceShape)]
pub fn surface_shape(name: &str, edge: f32) -> Result<WasmTriMesh, JsError> {
    if !(0.02..=0.5).contains(&edge) {
        return Err(JsError::new("the edges must be from 0.02 to 0.5 long"));
    }
    let steps = |around: f32| ((around / edge).round() as usize).max(3);
    let mesh = match name {
        "duck" => {
            let rough = crate::mesh::duck((2.4 / edge) as usize);
            remesh_isotropic(rough.mesh(), edge, 5).map_err(failed)?
        }
        "ring" => TriMesh::torus(0.9, 0.36, steps(0.95 * 5.65) as u32, steps(2.26) as u32),
        "ball" => TriMesh::icosphere(1.0, (1.2 / edge).log2().round().max(1.0) as u32),
        "knot" => knot(0.36, 0.22, edge),
        _ => return Err(JsError::new(&format!("there is no shape {name}"))),
    };
    Ok(mesh.into())
}

/// A tube along a knot with three loops.
fn knot(size: f64, radius: f64, edge: f32) -> TriMesh {
    let line = |t: f64| {
        let far = 2.0 + (3.0 * t).cos();
        [
            far * (2.0 * t).cos(),
            far * (2.0 * t).sin(),
            (3.0 * t).sin(),
        ]
        .map(|v| size * v)
    };
    let edge = f64::from(edge);
    let around = ((TAU * radius / edge) as usize).max(3);
    let length: f64 = (0..600)
        .map(|i| {
            let step = sub(
                line(TAU * f64::from(i + 1) / 600.0),
                line(TAU * f64::from(i) / 600.0),
            );
            dot(step, step).sqrt()
        })
        .sum();
    // Rows of even triangles are closer to each other than the points in a row.
    let along = ((length / (0.87 * edge)) as usize).max(8) & !1;
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for i in 0..along {
        let t = TAU * i as f64 / along as f64;
        let (p, tangent) = (line(t), unit(sub(line(t + 1e-4), line(t - 1e-4))));
        // The knot runs around a ring. Away from its middle line is never along the knot.
        let ring = [(2.0 * t).cos(), (2.0 * t).sin(), 0.0].map(|v| 2.0 * size * v);
        let out = sub(p, ring);
        let out = unit(sub(out, tangent.map(|v| v * dot(out, tangent))));
        let side = cross(tangent, out);
        for j in 0..around {
            // Every second row is turned by half a step.
            let (sin, cos) = (TAU * (j as f64 + 0.5 * (i % 2) as f64) / around as f64).sin_cos();
            positions
                .push([0, 1, 2].map(|k| (p[k] + radius * (cos * out[k] + sin * side[k])) as f32));
            let at = |i: usize, j: usize| ((i % along) * around + j % around) as u32;
            let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
            indices.extend(if i % 2 == 0 {
                [[a, b, c], [b, d, c]]
            } else {
                [[a, d, c], [a, b, d]]
            });
        }
    }
    TriMesh {
        positions,
        indices,
        normals: None,
    }
}

/// The point of a mesh under the pointer: its triangle, three weights, its position and the normal
/// of the triangle. Empty if the ray misses.
#[wasm_bindgen(js_name = pickSurface)]
pub fn pick_surface(
    mesh: &WasmTriMesh,
    origin: &[f32],
    direction: &[f32],
) -> Result<Vec<f64>, JsError> {
    let origin = vector("origin", origin)?.map(f64::from);
    let direction = vector("direction", direction)?.map(f64::from);
    let found = SurfacePoint::under_ray(mesh.mesh(), origin, direction);
    Ok(found.map_or_else(Vec::new, |p| {
        let [a, b, c] = p.weights;
        let mut numbers = vec![p.triangle as f64, a, b, c];
        numbers.extend(p.position(mesh.mesh()));
        let t = mesh.mesh().triangle(p.triangle).map(|p| p.map(f64::from));
        numbers.extend(unit(cross(sub(t[1], t[0]), sub(t[2], t[0]))));
        numbers
    }))
}

/// Heat that spreads over a mesh.
#[wasm_bindgen]
pub struct SurfaceHeat {
    flow: HeatFlow,
}

#[wasm_bindgen]
impl SurfaceHeat {
    /// A cold surface. `time` is the length of a step.
    #[wasm_bindgen(constructor)]
    pub fn new(mesh: &WasmTriMesh, time: f64) -> Result<SurfaceHeat, JsError> {
        let flow = HeatFlow::new(mesh.mesh(), time).map_err(failed)?;
        Ok(Self { flow })
    }

    /// Changes the length of a step.
    #[wasm_bindgen(js_name = setTime)]
    pub fn set_time(&mut self, time: f64) -> Result<(), JsError> {
        self.flow.set_time(time).map_err(failed)
    }

    /// Puts heat on a point.
    pub fn add(&mut self, at: &[f64], amount: f64) -> Result<(), JsError> {
        self.flow.add(point(at)?, amount).map_err(failed)
    }

    /// Lets one step pass.
    pub fn step(&mut self) {
        self.flow.step();
    }

    /// Temperature of each vertex.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn temperatures(&self) -> Vec<f32> {
        narrow(&self.flow.temperatures())
    }

    /// Heat on the whole surface.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn total(&self) -> f64 {
        self.flow.total()
    }
}

/// Distances and shortest ways from one source.
#[wasm_bindgen]
pub struct SurfaceDistance {
    mesh: TriMesh,
    method: HeatMethod,
    paths: SurfacePaths,
    source: SurfacePoint,
    field: DistanceField,
}

/// The length of a way, and then x, y and z of its corners.
fn flat(path: SurfacePath) -> Vec<f64> {
    let mut out = vec![path.length];
    out.extend(path.points.into_iter().flatten());
    out
}

#[wasm_bindgen]
impl SurfaceDistance {
    /// Factors both matrices and starts from `source`.
    #[wasm_bindgen(constructor)]
    pub fn new(mesh: &WasmTriMesh, source: &[f64]) -> Result<SurfaceDistance, JsError> {
        let mesh = mesh.mesh().clone();
        let method = HeatMethod::new(&mesh).map_err(failed)?;
        let paths = SurfacePaths::new(&mesh).map_err(failed)?;
        let source = point(source)?;
        let field = method.distances(&[source]).map_err(failed)?;
        Ok(Self {
            mesh,
            method,
            paths,
            source,
            field,
        })
    }

    /// Moves the source.
    #[wasm_bindgen(js_name = setSource)]
    pub fn set_source(&mut self, source: &[f64]) -> Result<(), JsError> {
        let source = point(source)?;
        self.field = self.method.distances(&[source]).map_err(failed)?;
        self.source = source;
        Ok(())
    }

    /// Lets the heat flow for `factor` times the recommended time.
    #[wasm_bindgen(js_name = setTime)]
    pub fn set_time(&mut self, factor: f64) -> Result<(), JsError> {
        self.method.set_time(factor).map_err(failed)?;
        self.field = self.method.distances(&[self.source]).map_err(failed)?;
        Ok(())
    }

    /// Heat of each vertex after the short time, as the power of ten below the hottest one.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn heat(&self) -> Vec<f32> {
        let most = self.field.heat.iter().copied().fold(0.0, f64::max);
        let power = |v: &f64| (v / most).max(1e-300).log10() as f32;
        self.field.heat.iter().map(power).collect()
    }

    /// For each triangle, the direction in which it gets colder.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn directions(&self) -> Vec<f32> {
        self.field
            .directions
            .iter()
            .flatten()
            .map(|v| *v as f32)
            .collect()
    }

    /// How much more of the directions leaves around each vertex than arrives.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn divergence(&self) -> Vec<f32> {
        narrow(&self.field.divergence)
    }

    /// Distance of each vertex to the source.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn distance(&self) -> Vec<f32> {
        narrow(&self.field.distance)
    }

    /// Distance of any point, from the distances of the corners of its triangle.
    #[wasm_bindgen(js_name = distanceTo)]
    pub fn distance_to(&self, to: &[f64]) -> Result<f64, JsError> {
        let to = point(to)?;
        let corners = self.mesh.indices.get(to.triangle);
        let corners = corners.ok_or_else(|| JsError::new("there is no such triangle"))?;
        let all = corners.iter().zip(to.weights);
        Ok(all.map(|(v, w)| w * self.field.distance[*v as usize]).sum())
    }

    /// The shortest way to a point: its length, and then its corners.
    #[wasm_bindgen(js_name = wayTo)]
    pub fn way_to(&self, to: &[f64]) -> Result<Vec<f64>, JsError> {
        let path = self
            .paths
            .shortest(self.source, point(to)?, &self.field.distance);
        path.map(flat).map_err(failed)
    }

    /// The shortest way to a point along the edges: its length, and then its corners.
    #[wasm_bindgen(js_name = edgesTo)]
    pub fn edges_to(&self, to: &[f64]) -> Result<Vec<f64>, JsError> {
        let path = self.paths.along_edges(self.source, point(to)?);
        path.map(flat).map_err(failed)
    }
}

/// The sides of a square grid of points next to the line from (12, 12) to (24, 24): first all
/// answers of `f32`, then the right ones. The middle of the grid is (0.5, 0.5), and its points are
/// `spacing` times 2⁻²⁴ apart. That is the step from one `f32` to the next above 0.5.
#[wasm_bindgen(js_name = exactSigns)]
pub fn exact_signs(count: u32, spacing: u32) -> Result<Vec<i8>, JsError> {
    if !(2..=256).contains(&count) || !(1..=1 << 14).contains(&spacing) {
        return Err(JsError::new("the grid is too large"));
    }
    // Whole numbers of steps, which an `f32` holds without rounding.
    const ONE: i32 = 1 << 24;
    let (a, b) = ([12 * ONE; 2], [24 * ONE; 2]);
    let place = |i: u32| ONE / 2 + (i as i32 - count as i32 / 2) * spacing as i32;
    let points = || (0..count).flat_map(|y| (0..count).map(move |x| [place(x), place(y)]));
    let rounded = |p: [i32; 2]| {
        let from_p =
            |q: [i32; 2]| [0, 1].map(|k| q[k] as f32 / ONE as f32 - p[k] as f32 / ONE as f32);
        let ([ax, ay], [bx, by]) = (from_p(a), from_p(b));
        let sum = ax * by - ay * bx;
        i8::from(sum > 0.0) - i8::from(sum < 0.0)
    };
    let exact = |p| side_of_line(a, b, p) as i8;
    Ok(points().map(rounded).chain(points().map(exact)).collect())
}

/// How many bits the numbers of the exact kernel need for a grid with `grid` bits: coordinate,
/// normal, offset, two normals multiplied, `w` of a point, its other numbers, and the sum that
/// tells the side.
#[wasm_bindgen(js_name = exactBits)]
pub fn exact_bits(grid: u32) -> Result<Vec<u32>, JsError> {
    if !(1..=60).contains(&grid) {
        return Err(JsError::new("the grid must have 1 to 60 bits"));
    }
    Ok(bits_needed(grid).to_vec())
}

/// Largest mesh that [`CsgCut`] still gets in a chain. With a tool that is flush with the block, its
/// triangles would soon take seconds for one cut.
const MOST_TRIANGLES: usize = 3000;

/// The same chain of cuts with the exact kernel and with [`CsgCut`].
#[wasm_bindgen]
pub struct ExactChain {
    kind: Chain,
    grid: ExactGrid,
    exact: ExactSolid,
    rounded: TriMesh,
    exact_steps: usize,
    rounded_steps: usize,
    problem: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Chain {
    Turning,
    Flush,
    Glue,
    Slices,
}

impl Chain {
    fn steps(self) -> usize {
        match self {
            Self::Turning | Self::Flush => 24,
            Self::Glue => 10,
            Self::Slices => 16,
        }
    }

    fn tool(self, step: usize) -> TriMesh {
        let i = step as f32;
        let cube = TriMesh::cuboid([0.5; 3]);
        match self {
            Self::Turning => {
                let angle = 0.26 * i;
                turned(&cube, angle, 0.7 * angle, [angle.cos(), 1.0, angle.sin()])
            }
            Self::Flush => turned(&cube, 0.065 * i, 0.0, [0.0, 0.5, 0.0]),
            Self::Glue => turned(&cube, 0.1, 0.0, [0.5, 0.75, 0.25]),
            Self::Slices => {
                let half = 1.0 / 16.0;
                let slice = TriMesh::cuboid([half, 1.0, 1.0]);
                slice.map_positions(|[x, y, z]| [x + half * (2.0 * i - 15.0), y, z])
            }
        }
    }
}

/// Turns a mesh around the upright axis, then around the x-axis, and moves it.
fn turned(mesh: &TriMesh, around: f32, over: f32, by: [f32; 3]) -> TriMesh {
    let ((s, c), (t, d)) = (around.sin_cos(), over.sin_cos());
    mesh.map_positions(|[x, y, z]| {
        let [x, z] = [c * x - s * z, s * x + c * z];
        let [y, z] = [d * y - t * z, t * y + d * z];
        [x + by[0], y + by[1], z + by[2]]
    })
}

#[wasm_bindgen]
impl ExactChain {
    /// `turning`, `flush`, `glue` or `slices`.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: &str) -> Result<ExactChain, JsError> {
        let kind = match kind {
            "turning" => Chain::Turning,
            "flush" => Chain::Flush,
            "glue" => Chain::Glue,
            "slices" => Chain::Slices,
            _ => return Err(JsError::new("unknown chain of cuts")),
        };
        let block = TriMesh::cuboid([1.0; 3]);
        let grid = ExactGrid::new([0.0; 3], 2.0).map_err(failed)?;
        Ok(Self {
            kind,
            grid,
            exact: ExactSolid::new(&block, &grid).map_err(failed)?,
            rounded: block,
            exact_steps: 0,
            rounded_steps: 0,
            problem: String::new(),
        })
    }

    /// Number of cuts in the chain.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn steps(&self) -> usize {
        self.kind.steps()
    }

    /// The tool of a cut.
    #[must_use]
    pub fn tool(&self, step: usize) -> WasmTriMesh {
        self.kind.tool(step).into()
    }

    /// The next cut with the exact kernel.
    #[wasm_bindgen(js_name = cutExact)]
    pub fn cut_exact(&mut self) -> Result<(), JsError> {
        let tool = ExactSolid::new(&self.kind.tool(self.exact_steps), &self.grid);
        let tool = tool.map_err(failed)?;
        let combine = |a: &ExactSolid, b, op| a.combine(b, op).map_err(failed);
        let mut rest = combine(&self.exact, &tool, CsgOp::Difference)?;
        if self.kind == Chain::Glue {
            let piece = combine(&self.exact, &tool, CsgOp::Intersection)?;
            rest = combine(&rest, &piece, CsgOp::Union)?;
        }
        self.exact = rest;
        self.exact_steps += 1;
        Ok(())
    }

    /// The next cut with [`CsgCut`]. Returns `false` if it stopped, see [`Self::problem`].
    #[wasm_bindgen(js_name = cutRounded)]
    pub fn cut_rounded(&mut self) -> bool {
        if self.problem.is_empty() {
            let tool = self.kind.tool(self.rounded_steps);
            let glue = self.kind == Chain::Glue;
            let result = CsgCut::new(&self.rounded, &tool).and_then(|cut| {
                let rest = cut.result(CsgOp::Difference);
                if glue {
                    csg_union(&rest, &cut.result(CsgOp::Intersection))
                } else {
                    Ok(rest)
                }
            });
            match result {
                Ok(mesh) if mesh.indices.len() > MOST_TRIANGLES => {
                    self.problem = "too many triangles".to_string();
                }
                Ok(mesh) => self.rounded = mesh,
                Err(error) => self.problem = error.to_string(),
            }
        }
        self.rounded_steps += 1;
        self.problem.is_empty()
    }

    /// Why [`CsgCut`] stopped, or an empty text.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn problem(&self) -> String {
        self.problem.clone()
    }

    /// The exact solid as triangles.
    #[wasm_bindgen(js_name = exactMesh)]
    #[must_use]
    pub fn exact_mesh(&self) -> WasmTriMesh {
        self.exact.to_mesh().into()
    }

    /// The last mesh of [`CsgCut`].
    #[wasm_bindgen(js_name = roundedMesh)]
    #[must_use]
    pub fn rounded_mesh(&self) -> WasmTriMesh {
        self.rounded.clone().into()
    }

    /// The volume of the exact solid.
    #[wasm_bindgen(getter, js_name = exactVolume)]
    #[must_use]
    pub fn exact_volume(&self) -> f64 {
        self.exact.volume()
    }

    /// The volume of the last mesh of [`CsgCut`], added up with `f64`.
    #[wasm_bindgen(getter, js_name = roundedVolume)]
    #[must_use]
    pub fn rounded_volume(&self) -> f64 {
        let at = |v: u32| self.rounded.positions[v as usize].map(f64::from);
        let parts = self.rounded.indices.iter();
        let six: f64 = parts
            .map(|t| dot(at(t[0]), cross(at(t[1]), at(t[2]))))
            .sum();
        six / 6.0
    }

    /// Bits of the longest number in a corner of the exact solid.
    #[wasm_bindgen(getter, js_name = longestNumber)]
    #[must_use]
    pub fn longest_number(&self) -> u32 {
        let corners = self.exact.faces().flatten();
        let bits = corners.flat_map(|corner| corner.numbers().map(Int256::bits));
        bits.max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_shapes_are_closed_and_even() {
        for name in ["duck", "ring", "knot", "ball"] {
            for edge in [0.2, 0.1, 0.05] {
                let mesh = surface_shape(name, edge).unwrap_or_else(|_| panic!("{name}"));
                let mesh = mesh.mesh();
                assert!(mesh.is_closed() && mesh.volume() > 0.0, "{name} {edge}");
                let lengths = crate::mesh::edge_lengths(&mesh.clone().into());
                let mean = lengths.iter().sum::<f32>() / lengths.len() as f32;
                assert!((0.6..1.4).contains(&(mean / edge)), "{name} {edge}: {mean}");
            }
        }
    }

    #[test]
    fn heat_stays_for_every_step_of_the_page() {
        let mesh = surface_shape("knot", 0.06).ok().unwrap();
        for time in [1e-5, 1e-3, 1.0, 100.0] {
            let mut heat = SurfaceHeat::new(&mesh, time).ok().unwrap();
            for i in 0..200 {
                if i % 20 == 0 {
                    heat.add(&[f64::from(i), 0.2, 0.3, 0.5], 1.0).ok().unwrap();
                }
                heat.step();
            }
            assert!(
                (heat.total() - 10.0).abs() < 1e-6,
                "{time}: {}",
                heat.total()
            );
            assert!(
                heat.temperatures()
                    .iter()
                    .all(|t| *t >= -1e-4 && t.is_finite())
            );
        }
    }

    #[test]
    fn signs_of_f32_are_only_wrong_next_to_the_line() {
        let wrong = |spacing| {
            let signs = exact_signs(64, spacing).ok().unwrap();
            let (rounded, exact) = signs.split_at(64 * 64);
            assert_eq!(exact.iter().filter(|s| **s == 0).count(), 64);
            rounded.iter().zip(exact).filter(|(r, e)| r != e).count()
        };
        assert!(wrong(1) > 2000, "{}", wrong(1));
        assert!((1..100).contains(&wrong(1 << 5)), "{}", wrong(1 << 5));
        assert_eq!(wrong(1 << 8), 0);
    }

    /// What the page says about the four chains.
    #[test]
    fn chains_do_what_the_page_says() {
        let run = |kind| {
            let mut chain = ExactChain::new(kind).ok().unwrap();
            let mut stopped = None;
            let (mut bits, mut open) = (0, Vec::new());
            for step in 1..=chain.steps() {
                chain.cut_exact().ok().unwrap();
                if !chain.cut_rounded() && stopped.is_none() {
                    stopped = Some(step);
                }
                assert_eq!(chain.exact_mesh().mesh().open_edges(), 0, "{kind} {step}");
                open.push(chain.rounded.open_edges());
                bits = bits.max(chain.longest_number());
            }
            assert!(bits <= 195, "{kind}: {bits}");
            (chain, stopped, open)
        };
        let (turning, stopped, open) = run("turning");
        assert_eq!((stopped, open.iter().max()), (None, Some(&0)));
        let error = turning.rounded_volume() - turning.exact_volume();
        assert!(error.abs() < 1e-5, "{error}");

        let (flush, stopped, open) = run("flush");
        assert!(stopped.is_some_and(|step| step > 4), "{stopped:?}");
        assert_eq!(flush.problem(), "too many triangles");
        assert_eq!(open.iter().max(), Some(&0));

        // If this fails because `CsgCut` got better, the text about the single round has to change.
        let (glue, stopped, open) = run("glue");
        assert_eq!((stopped, open.iter().max()), (Some(2), Some(&0)));
        assert_eq!(glue.exact.face_count(), 23);
        assert!((glue.exact_volume() - 8.0).abs() < 1e-14);

        let (slices, stopped, open) = run("slices");
        assert_eq!((stopped, open.iter().max()), (None, Some(&0)));
        assert!(slices.exact.is_empty());
        assert!(slices.rounded.indices.len() > 50 && slices.rounded_volume() < 1e-5);
    }
}
