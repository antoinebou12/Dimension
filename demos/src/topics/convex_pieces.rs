//! Bindings of `geometry::convex`, one step at a time, and bodies made of its pieces.

use geometry::convex::{ConvexCut, ConvexDecomposition};
use geometry::models::{duck, mesh_around, mug};
use geometry::wasm::WasmTriMesh;
use geometry::{ConvexSettings, TriMesh, VoxelGrid, csg_union, marching_cubes};
use physics::wasm::PhysicsWorld;
use physics::{CollisionShape, Compound, RigidBody};
use std::sync::Arc;
use wasm_bindgen::prelude::*;

fn failed(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

/// A solid with a dent or a hole: `mug`, `ring`, `duck` or `corner`.
///
/// # Errors
///
/// Returns an error for any other name.
#[wasm_bindgen(js_name = dentedSolid)]
pub fn dented_solid(name: &str) -> Result<WasmTriMesh, JsError> {
    let mesh = match name {
        "mug" => mesh_around([1.3, 0.8, 0.75], 0.065, mug(0.0)),
        "ring" => TriMesh::torus(0.75, 0.24, 48, 16),
        "duck" => duck(32),
        "corner" => {
            let arm = |half: [f32; 3], x: f32, y: f32| {
                TriMesh::cuboid(half).map_positions(|p| [p[0] + x, p[1] + y, p[2]])
            };
            let (wide, high) = (
                arm([0.8, 0.25, 0.4], 0.0, -0.55),
                arm([0.25, 0.8, 0.4], -0.55, 0.0),
            );
            csg_union(&wide, &high).map_err(failed)?
        }
        _ => return Err(failed(format!("there is no solid called {name}"))),
    };
    Ok(mesh.into())
}

/// Takes a solid apart, one cut or one join at a time.
#[wasm_bindgen]
pub struct ConvexLab {
    parts: ConvexDecomposition,
}

#[wasm_bindgen]
impl ConvexLab {
    /// Starts with one hull around the solid. `air` is a share of its volume.
    ///
    /// # Errors
    ///
    /// Returns an error if the mesh is open or a setting is out of range.
    #[wasm_bindgen(constructor)]
    pub fn new(mesh: &WasmTriMesh, most: usize, air: f32, cells: usize) -> Result<Self, JsError> {
        let settings = ConvexSettings { most, air, cells };
        let parts = ConvexDecomposition::new(mesh.mesh(), &settings).map_err(failed)?;
        Ok(Self { parts })
    }

    /// The next cut as its axis and its place there. Empty after the last one.
    ///
    /// The part behind the plane keeps the place in the list, and the other part comes last.
    pub fn cut(&mut self) -> Vec<f32> {
        let cut = self.parts.cut();
        cut.map_or_else(Vec::new, |c| vec![c.axis as f32, c.at])
    }

    /// Joins two pieces and returns their places in the list. Empty after the last one.
    ///
    /// The new piece gets the first place, and the last piece moves to the second one.
    pub fn join(&mut self) -> Vec<usize> {
        self.parts.join().map_or_else(Vec::new, Vec::from)
    }

    /// Call it after the last join. `true` if cutting alone was better, and these pieces are back.
    pub fn settle(&mut self) -> bool {
        self.parts.settle()
    }

    /// The number of each piece. It changes whenever the piece does.
    pub fn ids(&self) -> Vec<usize> {
        self.parts.pieces().iter().map(|p| p.id).collect()
    }

    /// The volume of each piece.
    pub fn volumes(&self) -> Vec<f32> {
        self.parts.pieces().iter().map(|p| p.volume).collect()
    }

    /// The volume of the air in each piece, in whole voxels.
    pub fn air(&self) -> Vec<f32> {
        let cube = self.parts.voxels().cell_size.powi(3);
        let pieces = self.parts.pieces().iter();
        pieces.map(|p| p.air as f32 * cube).collect()
    }

    /// The surface of a piece.
    ///
    /// # Errors
    ///
    /// Returns an error if there are fewer pieces.
    pub fn piece(&self, index: usize) -> Result<WasmTriMesh, JsError> {
        let piece = self.parts.pieces().get(index);
        let piece = piece.ok_or_else(|| failed(format!("there is no piece {index}")))?;
        Ok(piece.mesh().into())
    }

    /// The surface around all air that the pieces catch.
    #[wasm_bindgen(js_name = airMesh)]
    pub fn air_mesh(&self) -> WasmTriMesh {
        let g = self.parts.voxels();
        let mut air = VoxelGrid {
            cells: vec![false; g.cells.len()],
            ..g.clone()
        };
        for piece in self.parts.pieces() {
            for center in self.parts.air_in(&piece.hull) {
                let [i, j, k] = [0, 1, 2].map(|a| ((center[a] - g.min[a]) / g.cell_size) as usize);
                air.cells[i + g.nx * (j + g.ny * k)] = true;
            }
        }
        marching_cubes(&air).into()
    }

    /// All cuts through the first piece: axis, place, volume of both hulls and cost of each.
    pub fn cuts(&self) -> Vec<f32> {
        let all = self.parts.cuts(0).into_iter();
        all.flat_map(|c| [c.axis as f32, c.at, c.volume, c.cost])
            .collect()
    }

    /// The two hulls after one of these [`cuts`](Self::cuts).
    pub fn halves(&self, index: usize) -> Vec<WasmTriMesh> {
        let cut: Option<ConvexCut> = self.parts.cuts(0).get(index).copied();
        let mut parts = self.parts.clone();
        match cut {
            Some(cut) if parts.cut_at(0, &cut) => {
                parts.pieces().iter().map(|p| p.mesh().into()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Adds a body with the mass of the mesh that collides with the pieces. Its place is its center
    /// of mass.
    ///
    /// # Errors
    ///
    /// Returns an error if the mesh has no volume.
    #[wasm_bindgen(js_name = addBody)]
    pub fn add_body(
        &self,
        world: &mut PhysicsWorld,
        mesh: &WasmTriMesh,
        density: f32,
    ) -> Result<usize, JsError> {
        let TriMesh {
            positions, indices, ..
        } = mesh.mesh();
        let body = RigidBody::from_mesh(positions, indices, density);
        let mut body = body.ok_or_else(|| failed("the mesh has no volume"))?;
        let corners = self.parts.pieces().iter().map(|piece| {
            let all = piece.hull.vertices().iter();
            all.map(|p| [0, 1, 2].map(|k| p[k] - body.x[k])).collect()
        });
        let parts = Compound::from_corners(&corners.collect::<Vec<_>>());
        let parts = parts.ok_or_else(|| failed("the pieces have no volume"))?;
        body.shape = CollisionShape::Compound(Arc::new(parts));
        Ok(world.inner_mut().add_body(body))
    }
}
