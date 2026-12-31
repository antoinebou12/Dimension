//! Physics of the plane, with algorithms of its own and nothing of the 3D solver.
//!
//! A body has one angle instead of a quaternion and one number for its inertia. Polygons are exact
//! and may be concave, contacts have at most two points, and a blade can cut everything along a
//! line, also only a part of the way.
//!
//! ```
//! use physics::flat::{Blade, BodyDef, Kind, Shape, World, vec2};
//!
//! let mut world = World::default();
//! world.add(BodyDef {
//!     kind: Kind::Static,
//!     shapes: vec![Shape::rectangle(vec2(10.0, 0.5))],
//!     ..BodyDef::default()
//! })?;
//! let bar = world.add(BodyDef {
//!     position: vec2(0.0, 2.0),
//!     shapes: vec![Shape::rectangle(vec2(1.0, 0.2))],
//!     ..BodyDef::default()
//! })?;
//! let cut = world.cut(&Blade::through(vec2(0.0, 3.0), vec2(0.0, 1.0)), None)?;
//! assert_eq!(cut.bodies[0].pieces.len(), 2);
//! for _ in 0..120 {
//!     world.step(1.0 / 60.0);
//! }
//! assert!((world.bodies[bar].position.y - 0.7).abs() < 0.01);
//! # Ok::<(), physics::flat::FlatError>(())
//! ```
//!
//! | Part | Algorithm |
//! |------|-----------|
//! | Pairs | Sweep and prune along the axis on which the bodies are spread more |
//! | Contacts | Separating axes, clipping of the incident edge, first touch of fast bodies |
//! | Solver | Soft contacts with substeps and a relaxing pass, as in Box2D v3 |
//! | Concave shapes | Ear clipping, then joining of convex parts |
//! | Holes | A bridge from each hole to the border around it |
//! | Cuts | Subtraction of a slab from the outline and its holes |
//! | Water | Position based fluid |
//! | Soft bodies | XPBD springs and areas |

mod body;
mod cut;
mod fluid;
mod grains;
mod joint;
mod manifold;
mod math;
mod pairs;
mod polygon;
mod region;
mod shape;
mod soft;
mod solver;
mod world;

pub use body::{Body, BodyDef, Geometry, Kind};
pub use cut::{Blade, BodyCut, Cut, SoftCut, Targets};
pub use fluid::Water;
pub use grains::Grains;
pub use joint::{Joint, JointDef, Link, Motor, Spring};
pub use manifold::{Axis, Manifold, Touch, Trace, collide, collide_with};
pub use math::{Bounds, Place, Rot, Vec2, sin_cos, turning, vec2};
pub use polygon::{Moments, convex_parts, is_convex, moments, outline};
pub use region::region_parts;
pub use shape::{Part, ROUND_CORNERS, Shape};
pub use soft::{SoftBody, SoftDef};
pub use solver::{Contact, ContactPoint};
pub use world::{Settings, World};

use std::fmt;

/// What can be wrong with a shape, a body, a joint or a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatError {
    /// A number is infinite or not a number.
    NotFinite(&'static str),
    /// The shape has no area.
    Empty,
    /// The outline crosses itself.
    CrossesItself,
    /// A hole crosses another border, or lies outside of the outline.
    BadHole,
    /// The density is not positive.
    BadDensity,
    /// There is no body with this number.
    NoBody(usize),
    /// A joint needs two different bodies.
    SameBody,
    /// The two points of the blade are the same, or its depth is not between 0 and 1.
    BadBlade,
}

impl fmt::Display for FlatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite(what) => write!(f, "the {what} has a number that is not finite"),
            Self::Empty => f.write_str("the shape has no area"),
            Self::CrossesItself => f.write_str("the outline crosses itself"),
            Self::BadHole => {
                f.write_str("a hole must lie inside of the outline, apart from others")
            }
            Self::BadDensity => f.write_str("the density must be positive"),
            Self::NoBody(i) => write!(f, "there is no body {i}"),
            Self::SameBody => f.write_str("a joint needs two different bodies"),
            Self::BadBlade => {
                f.write_str("a blade needs two different points and a depth from 0 to 1")
            }
        }
    }
}

impl std::error::Error for FlatError {}
