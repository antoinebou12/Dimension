//! Real-time physics: rigid bodies, soft bodies and particles that collide with each other.
//!
//! Start with [`PhysicsWorld`]. It owns the bodies, finds the contacts and steps everything:
//!
//! ```
//! use physics::PhysicsWorld;
//!
//! let mut world = PhysicsWorld::new();
//! world.add_ground(0.0);
//! let crate_box = world.add_box([0.0, 2.0, 0.0], [0.5; 3], 1.0);
//! for _ in 0..120 {
//!     world.step(1.0 / 60.0);
//! }
//! assert!((world.state.rigid_bodies[crate_box].x[1] - 0.5).abs() < 0.01);
//! ```
//!
//! | Kind | Solver | Module |
//! |------|--------|--------|
//! | Rigid bodies | soft-step impulses, XPBD or AVBD ([`SolverKind`]) | [`solver`] |
//! | Soft bodies | VBD, XPBD or a neural optimizer ([`SoftSolverKind`]) | [`soft_step`] |
//! | Fluids | Position Based Fluids | [`fluid`] |
//! | Particles | position-based dynamics with a [`Constraint`] trait | [`constraint`] |
//!
//! To manage constraints and contacts yourself, use [`XpbdIntegrator`] with a [`PhysicsState`].

pub mod body;
pub mod body_constraint;
pub mod buoyancy;
pub mod character;
pub mod constraint;
pub mod contact;
pub mod events;
pub mod flat;
pub mod fluid;
pub mod gpu;
pub mod hair;
pub mod hooks;
pub mod inspect;
pub mod integration;
pub mod islands;
pub mod joint;
mod joint_system;
mod math_util;
pub mod nedo;
pub mod neohookean;
pub mod particle;
mod particle_solver;
pub mod path;
pub mod pipeline;
mod position_solver;
pub mod query;
pub mod ragdoll;
mod rescue;
pub mod rigid;
mod rigid_solver;
mod schur_cg;
pub mod shapes;
mod skin;
mod sleep;
pub mod snapshot;
pub mod soft_contact;
pub mod soft_cut;
pub mod soft_step;
pub mod softbody;
pub mod solver;
pub mod spatial;
pub mod state;
pub mod tet;
pub mod vbd;
pub mod vehicle;
pub mod world;

#[cfg(feature = "serde")]
pub mod serialization;
#[cfg(feature = "wasm")]
pub mod wasm;

// Re-exports
pub use body::{CollisionShape, Compound, RigidBody, WorldShape};
pub use body_constraint::{
    PositionalConstraint, RevoluteConstraint, RigidContactConstraint, RigidMotorConstraint,
    RigidSpringConstraint,
};
pub use buoyancy::{Water, Wave, WetPatch};
pub use character::{BodyCharacter, Bump, Character, Footing};
pub use constraint::{Constraint, DistanceConstraint, PinConstraint, PlaneConstraint};
pub use contact::ContactConstraint;
pub use events::{Events, Hit};
pub use fluid::{Flow, Fluid, Heat, LIQUIDS, Liquid};
pub use hair::{Followers, Hair, HairConfig, HairStyle, Hold, scalp};
pub use hooks::SubstepHooks;
pub use integration::{
    ExplicitEulerIntegrator, Integrator, PbdIntegrator, VbdIntegrator, XpbdIntegrator,
};
pub use joint::{Axis, Drive, Frame, Freedom, Joint, JointKind, PoseDrive, Rail, Spring};
pub use neohookean::TetSolveResult;
pub use particle::Particle;
pub use particle_solver::ParticleContact;
pub use path::Path;
pub use pipeline::{CollisionPipeline, collide};
pub use query::{Filter, QueryHit, SoftHit};
pub use ragdoll::{Bone, Pose, Ragdoll, Skeleton, SkeletonMap};
pub use rescue::Rescued;
pub use rigid::ShapeMatchingConstraint;
pub use shapes::{Group, Part};
pub use snapshot::Snapshot;
pub use soft_contact::SoftContact;
pub use soft_cut::{Blade, CutVertex, SoftCut, SoftCutError, TetPiece, Wound};
pub use soft_step::SoftStep;
pub use softbody::SoftBody;
pub use state::{PhysicsConfig, PhysicsState, RigidBilateralSolver, SoftSolverKind, SolverKind};
pub use tet::TetMesh;
pub use vehicle::{Axle, Controls, Engine, Steering, Vehicle, Wheel};
pub use world::{PhysicsWorld, RayHit};

/// Compiles the examples in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

/// Compiles the examples in the guide.
#[cfg(doctest)]
#[doc = include_str!("../../docs/physics.md")]
struct GuideExamples;
