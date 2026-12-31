//! geometry — Mesh processing: voxelization, tetrahedralization, CSG, remeshing, smoothing.
//!
//! This crate provides:
//! - **[`TriMesh`](mesh::TriMesh)** — Indexed triangle mesh with conversions to/from parse and render.
//! - **Voxelization** — Surface voxelization, flood fill, marching cubes.
//! - **Tetrahedralization** — Grid and surface-based tet meshes.
//! - **CSG** — Boolean operations (union, intersection, difference) on watertight meshes.
//! - **[Exact cutting](exact)**: the same boolean operations with whole numbers, without rounding.
//! - **[Geodesics](geodesic)**: heat on a surface, distances along it and shortest paths.
//! - **[Convex pieces](convex)**: a solid with dents and holes as a few convex ones.
//! - **Cutting** — Splitting a solid along a plane, and into its loose parts.
//! - **Remeshing** — Isotropic remeshing (split/collapse/flip/smooth).
//! - **[Reconstruction](reconstruct)**: a closed mesh from a cloud of points, as a [scanner](scan)
//!   gives it.
//! - **[Paths](path)**: smooth curves through a few points, and an even speed along them.
//! - **Smoothing** — Laplacian diffusion (uniform, cotangent, implicit).
//! - **Shapes and [models]**: box, ball, ring, cylinder, twisted band and knot, a duck and a mug.
//! - **Quality** — Edge lengths and smallest angles of triangles, roughness, balls of tetrahedra.
//! - **[Topology](topology)**: holes, borders and sides of a surface, and loops around its holes.

#![warn(missing_docs)]
#![warn(rust_2018_idioms)]

pub mod convex;
pub mod csg;
pub mod decal;
pub mod error;
pub mod exact;
pub mod geodesic;
pub mod half_edge;
mod hash;
pub mod inside;
pub mod liquid;
pub mod mesh;
pub mod models;
pub mod path;
mod quality;
pub mod reconstruct;
pub mod remesh;
pub mod scan;
mod shapes;
pub mod shatter;
pub mod smooth;
pub mod split;
pub mod tet;
pub mod topology;
pub mod uv;
mod vec3;
pub mod voxel;

#[cfg(feature = "wasm")]
pub mod wasm;

pub use convex::{convex_pieces, ConvexPiece, ConvexSettings};
pub use csg::{csg_difference, csg_intersection, csg_union, CsgCut, CsgOp};
pub use error::GeometryError;
pub use half_edge::{FaceId, HalfEdge, HalfEdgeId, HalfEdgeMesh, HeFace, HeVertex, VertexId};
pub use inside::{Crossing, InsideTest, Stretch};
pub use liquid::LiquidSurface;
pub use mesh::TriMesh;
pub use reconstruct::reconstruct_surface;
pub use remesh::{remesh_isotropic, Remesher};
pub use scan::scan_mesh;
pub use shatter::{break_points, shatter, Cell};
pub use smooth::{smooth_cotangent, smooth_implicit, smooth_uniform};
pub use split::{loose_parts, split_by_plane};
pub use tet::TetMesh;
pub use voxel::{flood_fill, flood_steps, isosurface, marching_cubes, voxelize_mesh, VoxelGrid};

/// Prelude: commonly used types.
pub mod prelude {
    pub use crate::{GeometryError, HalfEdgeMesh, TriMesh};
}
