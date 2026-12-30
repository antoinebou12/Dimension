//! Bindings of `geometry::topology`, and the shapes with holes that its page starts with.

use crate::vector;
use collision::sdf::smooth_union;
use geometry::models::{mesh_around, mug};
use geometry::topology::{Topology, TreeCotree, angle_defects, loop_length, tighten};
use geometry::wasm::WasmTriMesh;
use geometry::{TriMesh, remesh_isotropic};
use std::collections::HashMap;
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

fn failed(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

/// A ring that faces the reader: its hole is along z.
fn ring(x: f32, y: f32, major: f32, minor: f32) -> impl Fn([f32; 3]) -> f32 {
    move |p| ((p[0] - x).hypot(p[1] - y) - major).hypot(p[2]) - minor
}

/// A band around the y axis with some half turns in it.
fn band(half_turns: u32, along: u32, across: u32) -> TriMesh {
    TriMesh::twisted_band(0.95, 0.36, half_turns, along, across)
}

/// A shape for the page about topology, about 2 wide and in the middle.
///
/// `name` is `ball`, `cube`, `ring`, `mug`, `two` or `three` (rings that hang together), `band` or
/// `mobius`. `detail` goes from 0 for a few large triangles to 4 for many small ones.
#[wasm_bindgen(js_name = topologyShape)]
pub fn topology_shape(name: &str, detail: u32) -> Result<WasmTriMesh, JsError> {
    if detail > 4 {
        return Err(JsError::new("the detail must be from 0 to 4"));
    }
    // The largest triangles must still be smaller than the thinnest part.
    let fine = |mesh: TriMesh, largest: f32| {
        let edge = largest * 0.75_f32.powi(detail as i32);
        remesh_isotropic(&mesh, edge, 6).map_err(failed)
    };
    let cell = 0.05;
    let mesh = match name {
        "ball" => TriMesh::icosphere(1.0, detail),
        // Its sides must not share their vertices.
        "cube" => return Ok(TriMesh::cuboid_grid([0.66; 3], 1 << detail).into()),
        "ring" => TriMesh::torus(0.75, 0.32, 6 << detail, 3 << detail)
            .map_positions(|[x, y, z]| [x, -z, y]),
        "mug" => {
            // Its wall is thin, and larger triangles could join both sides of it.
            let cell = [0.115, 0.09, 0.07, 0.05, 0.038][detail as usize];
            mesh_around([1.3, 0.8, 0.75], cell, mug(0.0))
        }
        "two" => {
            let rings = [-1.0, 1.0].map(|side| ring(0.5 * side, 0.0, 0.4, 0.17));
            let [a, b] = rings;
            fine(
                mesh_around([1.2, 0.7, 0.3], cell, move |p| {
                    collision::Sdf::distance(&smooth_union(&a, &b, 0.12), p)
                }),
                0.22,
            )?
        }
        "three" => {
            let place =
                |k: f32| (0.5 * std::f32::consts::PI + k * std::f32::consts::TAU / 3.0).sin_cos();
            let [a, b, c] = [0.0, 1.0, 2.0].map(|k| {
                let (sin, cos) = place(k);
                ring(0.52 * cos, 0.52 * sin, 0.38, 0.15)
            });
            fine(
                mesh_around([1.15, 1.15, 0.3], cell, move |p| {
                    let two = smooth_union(&a, &b, 0.1);
                    collision::Sdf::distance(&smooth_union(two, &c, 0.1), p)
                }),
                0.2,
            )?
        }
        "band" => band(0, 6 << detail, 1 << detail),
        "mobius" => band(1, 9 << detail, 1 << detail),
        _ => return Err(JsError::new(&format!("there is no shape {name}"))),
    };
    Ok(mesh.welded().into())
}

/// A mug that becomes a ring while `t` goes from 0 to 1.
#[wasm_bindgen(js_name = mugToRing)]
#[must_use]
pub fn mug_to_ring(t: f32) -> WasmTriMesh {
    mesh_around([1.3, 0.92, 0.75], 0.05, mug(t)).into()
}

/// The numbers of vertices, edges, triangles, parts, borders and holes, and 1 if the surface has
/// two sides or 0 if it has only one.
#[wasm_bindgen(js_name = surfaceTopology)]
pub fn surface_topology(mesh: &WasmTriMesh) -> Result<Vec<u32>, JsError> {
    let found = Topology::of(mesh.mesh()).map_err(failed)?;
    let numbers = [
        found.vertices,
        found.edges,
        found.faces,
        found.parts,
        found.borders,
        found.genus(),
        usize::from(found.two_sided),
    ];
    Ok(numbers.map(|n| n as u32).to_vec())
}

/// How much is missing from a full turn, in radians: first all vertices together, then only the
/// ones where something is missing, then the ones with too much, and then each vertex of the mesh.
///
/// Vertices at the same place have the same number, but count once.
#[wasm_bindgen(js_name = angleDefects)]
pub fn missing_angles(mesh: &WasmTriMesh) -> Result<Vec<f64>, JsError> {
    let mesh = mesh.mesh();
    let missing = angle_defects(mesh).map_err(failed)?;
    let key = |p: &[f32; 3]| p.map(|x| (x + 0.0).to_bits());
    let places = mesh.welded().positions;
    let at: HashMap<_, _> = places.iter().map(key).zip(&missing).collect();
    let sum = |sign: f64| missing.iter().map(|m| (sign * m).max(0.0)).sum::<f64>();
    let (less, more) = (sum(1.0), sum(-1.0));
    let each = mesh.positions.iter().map(|p| at.get(&key(p)));
    let each = each.map(|m| m.map_or(0.0, |m| **m));
    Ok([less - more, less, -more].into_iter().chain(each).collect())
}

/// The mesh bent in all directions. `amount` 0 leaves it as it is.
#[wasm_bindgen(js_name = bentShape)]
#[must_use]
pub fn bent(mesh: &WasmTriMesh, amount: f32) -> WasmTriMesh {
    let bend = |[x, y, z]: [f32; 3]| {
        [
            x + amount * 0.32 * (3.1 * y + 0.6).sin(),
            y + amount * 0.26 * (2.7 * x + 1.9 * z).sin(),
            z + amount * 0.22 * (3.3 * x - 1.2).cos(),
        ]
    };
    mesh.mesh().map_positions(bend).into()
}

/// The two trees on a surface, and the loops around its holes.
#[wasm_bindgen]
pub struct SurfaceTrees {
    places: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    trees: TreeCotree,
}

#[wasm_bindgen]
impl SurfaceTrees {
    /// Finds them for a mesh in one part. All loops come by the corner `start`.
    #[wasm_bindgen(constructor)]
    pub fn new(mesh: &WasmTriMesh, start: usize) -> Result<SurfaceTrees, JsError> {
        let mesh = mesh.mesh().welded();
        Ok(Self {
            trees: TreeCotree::new(&mesh, start).map_err(failed)?,
            places: mesh.positions,
            triangles: mesh.indices,
        })
    }

    /// Both ends of each edge of the first tree, from the start outward.
    #[must_use]
    pub fn tree(&self) -> Vec<f32> {
        self.edges(&self.trees.tree)
    }

    /// Both ends of each edge that is in no tree.
    #[must_use]
    pub fn left(&self) -> Vec<f32> {
        self.edges(&self.trees.left)
    }

    /// Three points for each link of the second tree: the middle of a triangle, the middle of the
    /// edge that it crosses, and the middle of the next triangle.
    #[must_use]
    pub fn cotree(&self) -> Vec<f32> {
        let middle = |corners: &[u32]| {
            let sum = |k: usize| corners.iter().map(move |v| self.places[*v as usize][k]);
            [0, 1, 2].map(|k| sum(k).sum::<f32>() / corners.len() as f32)
        };
        let links = self.trees.cotree.iter().flat_map(|link| {
            let [a, b] = link.map(|f| self.triangles[f as usize]);
            let shared: Vec<u32> = a.into_iter().filter(|v| b.contains(v)).collect();
            [middle(&a), middle(&shared), middle(&b)]
        });
        links.flatten().collect()
    }

    /// Number of loops.
    #[must_use]
    pub fn loops(&self) -> usize {
        self.trees.loops.len()
    }

    /// The points along a loop. The last one is next to the first.
    #[wasm_bindgen(js_name = loopPoints)]
    #[must_use]
    pub fn loop_points(&self, index: usize) -> Vec<f32> {
        let line = self.trees.loops.get(index);
        let places = line
            .into_iter()
            .flatten()
            .flat_map(|v| self.places[*v as usize]);
        places.collect()
    }

    fn edges(&self, edges: &[[u32; 2]]) -> Vec<f32> {
        let ends = edges.iter().flatten();
        ends.flat_map(|v| self.places[*v as usize]).collect()
    }
}

/// Radii of the ring that a band lies on. [`crate::surfaces::surface_shape`] draws the same one.
const RING: [f64; 2] = [0.9, 0.36];

/// A rubber band that slides on a ball or a ring and gets shorter.
#[wasm_bindgen]
pub struct RubberBand {
    points: Vec<[f64; 3]>,
    field: fn([f64; 3]) -> f64,
    held: Option<(usize, [f64; 3])>,
}

#[wasm_bindgen]
impl RubberBand {
    /// Puts a wavy band on a `ball` or a `ring`. On the ring, it goes `around` times around the
    /// tube and `through` times around the hole.
    #[wasm_bindgen(constructor)]
    pub fn new(shape: &str, around: i32, through: i32) -> Result<RubberBand, JsError> {
        const COUNT: u32 = 96;
        let times = (around.unsigned_abs() + through.unsigned_abs()).max(1);
        if times > 6 {
            return Err(JsError::new("that is too many times around"));
        }
        let turns = (0..COUNT * times).map(|i| TAU * f64::from(i) / f64::from(COUNT * times));
        let (points, field): (Vec<_>, fn([f64; 3]) -> f64) = match shape {
            "ball" => {
                let point = |t: f64| {
                    // A wavy line below the equator.
                    let low: f64 = -0.35 + 0.16 * (3.0 * t).sin();
                    [low.cos() * t.cos(), low.sin(), low.cos() * t.sin()]
                };
                let field = |[x, y, z]: [f64; 3]| (x * x + y * y + z * z).sqrt() - 1.0;
                (turns.map(point).collect(), field)
            }
            "ring" => {
                let point = |t: f64| {
                    let tube = 0.9 + f64::from(around) * t + 0.45 * (3.0 * t).sin();
                    let hole = 1.2 + f64::from(through) * t + 0.35 * (2.0 * t).cos();
                    let far = RING[0] + RING[1] * tube.cos();
                    [far * hole.cos(), RING[1] * tube.sin(), far * hole.sin()]
                };
                let field = |[x, y, z]: [f64; 3]| (x.hypot(z) - RING[0]).hypot(y) - RING[1];
                (turns.map(point).collect(), field)
            }
            _ => return Err(JsError::new(&format!("there is no band on a {shape}"))),
        };
        Ok(Self {
            points,
            field,
            held: None,
        })
    }

    /// Lets the band pull itself shorter for some steps.
    pub fn tighten(&mut self, steps: usize) {
        for _ in 0..steps.min(2000) {
            tighten(&mut self.points, self.field, 1);
            if let Some((index, place)) = self.held {
                self.points[index] = place;
            }
        }
    }

    /// Holds one point of the band at a place on the surface.
    pub fn hold(&mut self, index: usize, place: &[f32]) -> Result<(), JsError> {
        if index >= self.points.len() {
            return Err(JsError::new("the band has no such point"));
        }
        self.held = Some((index, vector("place", place)?.map(f64::from)));
        Ok(())
    }

    /// Lets go of the point that is held.
    pub fn release(&mut self) {
        self.held = None;
    }

    /// The points of the band, three numbers each.
    #[must_use]
    pub fn points(&self) -> Vec<f32> {
        self.points.iter().flatten().map(|v| *v as f32).collect()
    }

    /// Length of the band.
    #[must_use]
    pub fn length(&self) -> f64 {
        loop_length(&self.points)
    }
}
