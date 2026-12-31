//! Collision and spatial query crate for Dimension.
//!
//! Provides axis-aligned bounding boxes (3D [`Aabb`], 2D [`Aabb2`]), ray casting
//! (ray–AABB, ray–triangle, ray–segment, ray–sphere, ray–OBB, ray–capsule; 2D
//! [`ray_aabb_2d`], [`ray_circle_2d`]), view frustum extraction and AABB culling,
//! point-cloud AABB and bounding sphere ([`point_cloud_aabb`], [`local_point_cloud_aabb`],
//! [`point_cloud_bounding_sphere`], [`world_aabb`]), and spatial acceleration
//! structures (BSP tree, BVH). Shapes: sphere, OBB, capsule, half-space, convex solids
//! ([`Polyhedron`]), k-DOP ([`KDop`]), signed distance fields ([`Sdf`]); 2D [`Circle`].
//!
//! For contacts, [`contact`] and [`obb_obb()`] cover the primitive pairs and return a
//! [`Manifold`] with up to four points. [`gjk`] handles any pair of convex shapes, and
//! [`sdf`] handles anything that can report a distance. [`patch_contact`] finds the full contact
//! patch of any two convex shapes, and [`TriangleMesh`] is ground with dents and holes.
//!
//! For motion, [`shape_cast()`] slides a shape until it touches something, and [`sweep()`] does the
//! same for one that also turns.
//!
//! # Examples
//!
//! ```
//! use collision::{Aabb, ray_aabb, Frustum};
//! use mathlib::cg::matrix4f_identity;
//!
//! let aabb = Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
//! let origin = [0.5, 0.5, 2.0];
//! let dir = [0.0, 0.0, -1.0];
//! let t = ray_aabb(&origin, &dir, &aabb).unwrap();
//! assert!((t - 1.0).abs() < 1e-5);
//!
//! let view_proj = matrix4f_identity();
//! let frustum = Frustum::from_view_proj(&view_proj);
//! assert!(frustum.intersects_aabb(&aabb));
//! ```

pub mod aabb;
pub mod aabb2;
pub mod bsp;
pub mod bvh;
pub mod capsule;
pub mod cast;
pub mod circle;
pub mod contact;
pub mod convex2d;
pub mod frustum;
pub mod gjk;
pub mod half_space;
pub mod height_field;
pub mod kdop;
pub mod manifold;
pub mod obb;
pub mod obb_obb;
pub mod patch;
pub mod point_cloud;
pub mod polyhedron;
pub mod ray;
pub mod sdf;
pub mod sphere;
pub mod tapered;
pub mod triangle_mesh;
pub mod vec3;
#[cfg(feature = "wasm")]
pub mod wasm;

pub use aabb::Aabb;
pub use aabb2::{ray_aabb_2d, Aabb2};
pub use bsp::{BspNode, BspTree};
pub use bvh::{
    morton_code, BvhBuildStrategy, BvhFrustumIter, BvhNode, BvhRayIter, BvhTree, BvhVisit,
};
pub use capsule::ray_capsule;
pub use capsule::Capsule;
pub use cast::{shape_cast, sweep, sweep_half_space, sweep_steps, CastHit, Motion, SweepStep};
pub use circle::{ray_circle_2d, Circle};
pub use contact::{
    capsule_capsule, capsule_half_space, capsule_obb, obb_half_space, sphere_capsule,
    sphere_half_space, sphere_obb, sphere_sphere,
};
pub use convex2d::{convex_hull_2d, point_in_polygon_2d, ray_polygon_2d};
pub use frustum::Frustum;
pub use gjk::{convex_contact, gjk_distance, ConvexHull, GjkResult, Support};
pub use half_space::HalfSpace;
pub use height_field::{HeightField, PlacedHeightField};
pub use kdop::{Dop14, Dop18, Dop26, Dop6, KDop};
pub use manifold::{Manifold, ManifoldPoint, MAX_MANIFOLD_POINTS};
pub use obb::Obb;
pub use obb_obb::{
    obb_obb, obb_obb_contact, obb_sat_axes, ObbContactManifold, ObbContactPoint, SatAxis,
};
pub use patch::{patch_contact, Patch, Side};
pub use point_cloud::{
    local_point_cloud_aabb, local_point_cloud_aabb_ref, point_cloud_aabb, point_cloud_aabb_ref,
    point_cloud_bounding_sphere, world_aabb,
};
pub use polyhedron::{
    capsule_polyhedron, polyhedron_half_space, polyhedron_polyhedron, sphere_polyhedron, Face,
    MassProperties, PlacedPolyhedron, Polyhedron,
};
pub use ray::{ray_aabb, ray_obb, ray_segment, ray_sphere, ray_triangle};
pub use sdf::{sdf_sphere_contact, Sdf, SdfGrid};
pub use sphere::Sphere;
pub use tapered::{
    cylinder_half_space, tapered_capsule_half_space, Cylinder, RoundMass, TaperedCapsule,
};
pub use triangle_mesh::{PlacedMesh, TriangleMesh};

/// Compiles the examples in the guide.
#[cfg(doctest)]
#[doc = include_str!("../../docs/collision.md")]
struct GuideExamples;
