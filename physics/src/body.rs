//! Rigid body: position, quaternion orientation, velocity, inertia, collision shape.
//!
//! Unlike particle-based shape-matching, [`RigidBody`] tracks orientation as a
//! quaternion and angular velocity explicitly.

use crate::math_util::{
    V3, add, cross, len, mat_vec, mul_add, rotate, rotate_inv, rotate_tensor, scale, sub, turn,
};
use crate::shapes::{Group, upright_capsule, upright_cylinder};
use collision::{
    Aabb, Capsule, Cylinder, HalfSpace, HeightField, MassProperties, Obb, PlacedHeightField,
    PlacedMesh, PlacedPolyhedron, Polyhedron, Sdf, Sphere, TaperedCapsule, TriangleMesh,
};
use mathlib::math3d::{QUAT_IDENTITY, quat_normalize};
use std::sync::Arc;

/// Most corners of the convex solid that stands for a mesh. More make contacts slower.
const MOST_CORNERS: usize = 48;
/// How far a mesh may stick out of its convex solid, as a part of its size.
const SOLID_TOLERANCE: f32 = 4e-3;

/// Collision shape in body-local coordinates.
///
/// Wraps shape parameters; actual intersection tests use the collision crate.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CollisionShape {
    /// Sphere centered at body origin with the given radius.
    Sphere { radius: f32 },
    /// Axis-aligned box (half-extents along each axis).
    Box { half_extents: [f32; 3] },
    /// Capsule along the Y axis (radius + half-height).
    Capsule { radius: f32, half_height: f32 },
    /// Cylinder along the Y axis. With two different radii it is a cut cone.
    ///
    /// The origin is the center of mass, which is closer to the wider end.
    Cylinder {
        half_height: f32,
        bottom: f32,
        top: f32,
    },
    /// Hull of two balls along the Y axis, whose centers are `2 · half_height` apart.
    ///
    /// The origin is the center of mass, which is closer to the larger ball.
    TaperedCapsule {
        half_height: f32,
        bottom: f32,
        top: f32,
    },
    /// Convex solid with flat faces. Copies of the body share it.
    ///
    /// Its origin must be the center of mass. [`RigidBody::from_mesh`] takes care of that.
    Polyhedron(Arc<Polyhedron>),
    /// Several convex solids that move as one, for shapes with dents, holes and slits.
    Compound(Arc<Compound>),
    /// Shapes of any kind that move as one. [`RigidBody::from_parts`] places them.
    Group(Arc<Group>),
    /// Triangles with an outside, for ground and buildings. Meant for fixed bodies.
    Mesh(Arc<TriangleMesh>),
    /// Everything below the body's local XZ plane: an infinite floor. Meant for fixed bodies.
    HalfSpace,
    /// A terrain with everything below it. Meant for fixed bodies.
    HeightField(Arc<HeightField>),
}

/// The convex parts of a [`CollisionShape::Compound`].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Compound {
    /// Each solid has its origin at its own center of mass, and a place relative to the body.
    pub parts: Vec<(Arc<Polyhedron>, [f32; 3])>,
    /// Radius around the origin of the body that holds all parts.
    pub radius: f32,
}

impl Compound {
    /// Builds the parts from the corners of each one. Flat and tiny parts are left out.
    ///
    /// Returns `None` if nothing is left.
    #[must_use]
    pub fn from_corners(parts: &[Vec<[f32; 3]>]) -> Option<Self> {
        let mut solids = Vec::with_capacity(parts.len());
        let mut radius = 0.0_f32;
        for points in parts {
            let Some(rough) = Polyhedron::from_points(points, 0.0, MOST_CORNERS) else {
                continue;
            };
            let center = rough.mass_properties().center;
            let local: Vec<V3> = rough.vertices().iter().map(|p| sub(*p, center)).collect();
            let size = local.iter().map(|p| len(*p)).fold(0.0, f32::max);
            let Some(solid) = Polyhedron::from_points(&local, 1e-4 * size, MOST_CORNERS) else {
                continue;
            };
            radius = local
                .iter()
                .map(|p| len(add(*p, center)))
                .fold(radius, f32::max);
            solids.push((Arc::new(solid), center));
        }
        (!solids.is_empty()).then_some(Self {
            parts: solids,
            radius,
        })
    }
}

impl CollisionShape {
    /// Radius of the smallest sphere around the body origin that contains the shape.
    ///
    /// Infinite for [`CollisionShape::HalfSpace`].
    #[must_use]
    pub fn bounding_radius(&self) -> f32 {
        match self {
            Self::Sphere { radius } => *radius,
            Self::Box { half_extents } => {
                let [hx, hy, hz] = *half_extents;
                (hx * hx + hy * hy + hz * hz).sqrt()
            }
            Self::Capsule {
                radius,
                half_height,
            } => radius + half_height,
            Self::Cylinder {
                half_height,
                bottom,
                top,
            } => {
                let c = upright_cylinder(*half_height, *bottom, *top).0;
                c.a[1].hypot(*bottom).max(c.b[1].hypot(*top))
            }
            Self::TaperedCapsule {
                half_height,
                bottom,
                top,
            } => {
                let c = upright_capsule(*half_height, *bottom, *top).0;
                (c.a[1].abs() + c.radius_a).max(c.b[1].abs() + c.radius_b)
            }
            Self::Polyhedron(solid) => solid.radius(),
            Self::Compound(all) => all.radius,
            Self::Group(all) => all.radius,
            Self::Mesh(mesh) => mesh.radius(),
            Self::HalfSpace => f32::INFINITY,
            Self::HeightField(field) => field.radius(),
        }
    }

    /// Volume of the shape (zero for a floor and a terrain, which have no end).
    #[must_use]
    pub fn volume(&self) -> f32 {
        use std::f32::consts::PI;
        match self {
            Self::Sphere { radius } => 4.0 / 3.0 * PI * radius.powi(3),
            Self::Box { half_extents: h } => 8.0 * h[0] * h[1] * h[2],
            Self::Capsule {
                radius: r,
                half_height,
            } => PI * r * r * (2.0 * half_height + 4.0 / 3.0 * r),
            Self::Cylinder {
                half_height,
                bottom,
                top,
            } => upright_cylinder(*half_height, *bottom, *top).1.volume,
            Self::TaperedCapsule {
                half_height,
                bottom,
                top,
            } => upright_capsule(*half_height, *bottom, *top).1.volume,
            Self::Group(all) => all.parts.iter().map(|p| p.shape.volume()).sum(),
            Self::Mesh(mesh) => mesh_mass(mesh).volume.max(0.0),
            Self::Polyhedron(solid) => solid.mass_properties().volume,
            Self::Compound(all) => {
                let parts = all.parts.iter();
                parts.map(|(solid, _)| solid.mass_properties().volume).sum()
            }
            Self::HalfSpace | Self::HeightField(_) => 0.0,
        }
    }
}

/// A [`CollisionShape`] placed in the world, ready for the collision crate.
#[derive(Clone, Debug, PartialEq)]
pub enum WorldShape {
    /// World-space sphere.
    Sphere(Sphere),
    /// World-space oriented box.
    Box(Obb),
    /// World-space capsule.
    Capsule(Capsule),
    /// World-space convex solid.
    Polyhedron(PlacedPolyhedron),
    /// World-space convex solids of one body.
    Compound(Vec<PlacedPolyhedron>),
    /// World-space cylinder.
    Cylinder(Cylinder),
    /// World-space tapered capsule.
    TaperedCapsule(TaperedCapsule),
    /// World-space shapes of one body.
    Group(Vec<WorldShape>),
    /// World-space triangles.
    Mesh(PlacedMesh),
    /// World-space half-space.
    HalfSpace(HalfSpace),
    /// World-space terrain.
    HeightField(PlacedHeightField),
}

impl WorldShape {
    /// Places `shape` at position `x` with orientation `q`.
    #[must_use]
    pub fn new(shape: &CollisionShape, x: [f32; 3], q: &[f32; 4]) -> Self {
        match *shape {
            CollisionShape::Polyhedron(ref solid) => {
                Self::Polyhedron(PlacedPolyhedron::new(solid.clone(), x, *q))
            }
            CollisionShape::Compound(ref all) => {
                let parts = all.parts.iter();
                let place = |(solid, at): &(Arc<Polyhedron>, V3)| {
                    PlacedPolyhedron::new(solid.clone(), add(x, rotate(q, *at)), *q)
                };
                Self::Compound(parts.map(place).collect())
            }
            CollisionShape::Sphere { radius } => Self::Sphere(Sphere::new(x, radius)),
            CollisionShape::Box { half_extents } => Self::Box(Obb::from_quat(x, half_extents, *q)),
            CollisionShape::Capsule {
                radius,
                half_height,
            } => {
                let half = rotate(q, [0.0, half_height, 0.0]);
                Self::Capsule(Capsule::new(sub(x, half), add(x, half), radius))
            }
            CollisionShape::Cylinder {
                half_height,
                bottom,
                top,
            } => {
                let mut c = upright_cylinder(half_height, bottom, top).0;
                [c.a, c.b] = [c.a, c.b].map(|p| add(x, rotate(q, p)));
                Self::Cylinder(c)
            }
            CollisionShape::TaperedCapsule {
                half_height,
                bottom,
                top,
            } => {
                let mut c = upright_capsule(half_height, bottom, top).0;
                [c.a, c.b] = [c.a, c.b].map(|p| add(x, rotate(q, p)));
                Self::TaperedCapsule(c)
            }
            CollisionShape::Group(ref all) => Self::Group(all.place(x, q)),
            CollisionShape::Mesh(ref mesh) => Self::Mesh(PlacedMesh::new(mesh.clone(), x, *q)),
            CollisionShape::HalfSpace => {
                let normal = rotate(q, [0.0, 1.0, 0.0]);
                Self::HalfSpace(HalfSpace::new(normal, collision::vec3::dot(normal, x)))
            }
            CollisionShape::HeightField(ref field) => Self::HeightField(PlacedHeightField {
                field: field.clone(),
                center: x,
                q: *q,
            }),
        }
    }

    /// Tight axis-aligned bounds, or `None` for an infinite half-space.
    #[must_use]
    pub fn aabb(&self) -> Option<Aabb> {
        match self {
            Self::Sphere(s) => Some(s.aabb()),
            Self::Box(b) => Some(b.aabb()),
            Self::Capsule(c) => Some(c.aabb()),
            Self::Polyhedron(p) => Some(p.aabb()),
            Self::Compound(parts) => parts.iter().map(PlacedPolyhedron::aabb).reduce(around_both),
            Self::Cylinder(c) => Some(c.aabb()),
            Self::TaperedCapsule(c) => Some(c.aabb()),
            Self::Group(parts) => parts.iter().filter_map(Self::aabb).reduce(around_both),
            Self::Mesh(mesh) => Some(mesh.aabb()),
            Self::HalfSpace(_) => None,
            Self::HeightField(field) => Some(field.aabb()),
        }
    }

    /// Signed distance from `p` to the surface (negative inside) and the outward normal there.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        match self {
            Self::Sphere(s) => s.closest(p),
            Self::Box(b) => b.closest(p),
            Self::Capsule(c) => c.closest(p),
            Self::Polyhedron(solid) => solid.closest(p),
            Self::Compound(parts) => parts
                .iter()
                .map(|part| part.closest(p))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((f32::INFINITY, [0.0, 1.0, 0.0])),
            Self::Group(parts) => parts
                .iter()
                .map(|part| part.closest(p))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((f32::INFINITY, [0.0, 1.0, 0.0])),
            Self::Cylinder(c) => c.closest(p),
            Self::TaperedCapsule(c) => c.closest(p),
            Self::Mesh(mesh) => mesh.closest(p),
            Self::HalfSpace(h) => (h.distance(p), h.normal),
            Self::HeightField(field) => field.closest(p),
        }
    }

    /// Distance along `dir` at which a ray enters the shape.
    #[must_use]
    pub fn ray_intersect(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
        match self {
            Self::Sphere(s) => s.ray_intersect(&origin, &dir),
            Self::Box(b) => b.ray_intersect(&origin, &dir),
            Self::Capsule(c) => c.ray_intersect(&origin, &dir),
            Self::Polyhedron(p) => p.ray_intersect(&origin, &dir),
            Self::Compound(parts) => parts
                .iter()
                .filter_map(|p| p.ray_intersect(&origin, &dir))
                .min_by(f32::total_cmp),
            Self::Group(parts) => parts
                .iter()
                .filter_map(|p| p.ray_intersect(origin, dir))
                .min_by(f32::total_cmp),
            Self::Cylinder(c) => c.ray_intersect(&origin, &dir),
            Self::TaperedCapsule(c) => c.ray_intersect(&origin, &dir),
            Self::Mesh(mesh) => mesh.ray_intersect(&origin, &dir).map(|hit| hit.0),
            Self::HeightField(field) => field.ray_intersect(&origin, &dir),
            Self::HalfSpace(h) => {
                let gap = h.signed_distance(origin);
                let speed = collision::vec3::dot(h.normal, dir);
                if gap <= 0.0 {
                    Some(0.0)
                } else {
                    (speed < 0.0).then_some(-gap / speed)
                }
            }
        }
    }
}

fn around_both(a: Aabb, b: Aabb) -> Aabb {
    Aabb::new(
        [0, 1, 2].map(|k| a.min[k].min(b.min[k])),
        [0, 1, 2].map(|k| a.max[k].max(b.max[k])),
    )
}

fn mesh_mass(mesh: &TriangleMesh) -> MassProperties {
    let corner = |v: u32| mesh.positions()[v as usize];
    MassProperties::of_triangles(mesh.triangles().iter().map(|t| t.map(corner)))
}

/// Rigid body with position, orientation, velocity, and inertia.
///
/// # Quaternion convention
///
/// Orientation quaternion is stored as `[w, x, y, z]` (scalar-first).
///
/// # Inertia tensor
///
/// `inv_inertia` is the **body-frame** inverse inertia tensor, stored as a
/// row-major 3×3 matrix. For axis-aligned shapes, this is diagonal.
/// The world-frame inverse inertia is computed at runtime: `I⁻¹_world = R · I⁻¹_body · Rᵀ`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RigidBody {
    // ── Linear state ────────────────────────────────────────────
    /// Center of mass position.
    pub x: [f32; 3],
    /// Linear velocity.
    pub v: [f32; 3],
    /// Inverse mass (0 = kinematic / fixed).
    pub inv_mass: f32,

    // ── Angular state ───────────────────────────────────────────
    /// Orientation quaternion `[w, x, y, z]`.
    pub q: [f32; 4],
    /// Angular velocity (world frame).
    pub omega: [f32; 3],
    /// Inverse inertia tensor in **body frame** (row-major 3×3).
    pub inv_inertia: [f32; 9],

    // ── Collision ───────────────────────────────────────────────
    /// Collision shape in body-local coordinates.
    pub shape: CollisionShape,

    /// Friction multiplier. A pair uses `config.contact_friction · √(a · b)`.
    pub friction: f32,
    /// Bounciness from 0 to 1. A pair uses the largest of both bodies and
    /// `config.contact_restitution`.
    pub restitution: f32,
    /// Rolling friction multiplier. A pair uses `config.contact_rolling_friction · √(a · b)`.
    #[cfg_attr(feature = "serde", serde(default = "one"))]
    pub rolling_friction: f32,
    /// How strongly gravity pulls: 1 is normal, 0 floats, negative rises.
    #[cfg_attr(feature = "serde", serde(default = "one"))]
    pub gravity_scale: f32,
    /// Fraction of the linear and of the angular velocity lost per second, on top of
    /// `config.damping`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub damping: [f32; 2],
    /// Bits of the groups that the body belongs to.
    #[cfg_attr(feature = "serde", serde(default = "every_group"))]
    pub groups: u32,
    /// Bits of the groups that the body collides with. Two bodies collide if each of them has a
    /// group that the other one collides with.
    #[cfg_attr(feature = "serde", serde(default = "every_group"))]
    pub collides_with: u32,
    /// A sensor notices what is inside it and lets everything through. See
    /// [`Events`](crate::Events).
    #[cfg_attr(feature = "serde", serde(default))]
    pub sensor: bool,

    /// Force on the center of mass during the next step (N). The step clears it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub force: [f32; 3],
    /// Torque during the next step (N·m). The step clears it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub torque: [f32; 3],

    // ── Metadata ────────────────────────────────────────────────
    /// Phase for collision grouping.
    pub phase: u32,
    /// Whether this body is currently sleeping. Call [`RigidBody::wake`] after moving it by hand.
    pub sleeping: bool,
    /// Seconds this body has been almost still. Its island sleeps once every body has rested.
    pub rest_time: f32,
}

#[cfg(feature = "serde")]
fn one() -> f32 {
    1.0
}

#[cfg(feature = "serde")]
fn every_group() -> u32 {
    u32::MAX
}

impl RigidBody {
    /// Creates a dynamic rigid body at the given position with the given mass and shape.
    ///
    /// The orientation is identity (no rotation), and angular velocity is zero.
    /// The inertia tensor is computed from the shape and mass.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics::body::{RigidBody, CollisionShape};
    /// let rb = RigidBody::new([0.0, 5.0, 0.0], 1.0, CollisionShape::Sphere { radius: 0.5 });
    /// assert!(!rb.is_kinematic());
    /// ```
    #[must_use]
    pub fn new(position: [f32; 3], mass: f32, shape: CollisionShape) -> Self {
        let inv_mass = if mass > 0.0 { 1.0 / mass } else { 0.0 };
        let inv_inertia = compute_inv_inertia(&shape, mass);
        Self {
            x: position,
            v: [0.0; 3],
            inv_mass,
            q: QUAT_IDENTITY,
            omega: [0.0; 3],
            inv_inertia,
            shape,
            friction: 1.0,
            restitution: 0.0,
            rolling_friction: 1.0,
            gravity_scale: 1.0,
            damping: [0.0; 2],
            groups: u32::MAX,
            collides_with: u32::MAX,
            sensor: false,
            force: [0.0; 3],
            torque: [0.0; 3],
            phase: 0,
            sleeping: false,
            rest_time: 0.0,
        }
    }

    /// Creates a kinematic body: contacts and gravity never move it.
    ///
    /// It stays fixed while `v` and `omega` are zero. Give it a velocity to build a moving
    /// platform or a conveyor.
    #[must_use]
    pub fn kinematic(position: [f32; 3], shape: CollisionShape) -> Self {
        Self::new(position, 0.0, shape)
    }

    /// Creates a body from a closed mesh with outward faces and a density in kg/m³.
    ///
    /// Mass, center of mass and inertia are those of the mesh itself, also if it has holes or
    /// dents. It collides as its convex hull with at most 48 corners. The body is where the mesh
    /// is: `x` is the center of mass, and [`RigidBody::to_local`] gives the vertices relative to
    /// it.
    ///
    /// Returns `None` if the mesh is flat, inside out or empty, or if an index has no vertex.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics::RigidBody;
    /// // A tetrahedron with three right angles.
    /// let corners = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    /// let sides = [[0, 2, 1], [0, 3, 2], [0, 1, 3], [1, 2, 3]];
    /// let body = RigidBody::from_mesh(&corners, &sides, 600.0).unwrap();
    /// assert!((1.0 / body.inv_mass - 100.0).abs() < 1e-3);
    /// assert!((body.x[0] - 0.25).abs() < 1e-6);
    /// ```
    #[must_use]
    pub fn from_mesh(positions: &[[f32; 3]], triangles: &[[u32; 3]], density: f32) -> Option<Self> {
        if triangles
            .iter()
            .flatten()
            .any(|&v| v as usize >= positions.len())
        {
            return None;
        }
        let corners = |t: &[u32; 3]| t.map(|v| positions[v as usize]);
        let of_mesh = MassProperties::of_triangles(triangles.iter().map(corners));
        let mass = of_mesh.volume * density;
        // The comparison is also false for a volume that is not a number.
        if !(mass > 0.0 && mass.is_finite()) {
            return None;
        }
        let local: Vec<[f32; 3]> = triangles
            .iter()
            .flat_map(corners)
            .map(|p| sub(p, of_mesh.center))
            .collect();
        let size = local
            .iter()
            .map(|p| collision::vec3::len(*p))
            .fold(0.0, f32::max);
        let solid = Polyhedron::from_points(&local, SOLID_TOLERANCE * size, MOST_CORNERS)?;
        let inv_inertia = inverse(&of_mesh.inertia.map(|i| i * density))?;
        let mut body = Self::new(
            of_mesh.center,
            0.0,
            CollisionShape::Polyhedron(Arc::new(solid)),
        );
        body.inv_mass = 1.0 / mass;
        body.inv_inertia = inv_inertia;
        Some(body)
    }

    /// Creates a body from a piece that was cut out of this one.
    ///
    /// The mesh is given in the coordinates of this body, see [`RigidBody::to_local`]. The piece
    /// starts where it was and goes on as its material moved before, so all pieces together have
    /// the momentum of the whole. Orientation, friction, bounciness and phase stay the same.
    ///
    /// Returns `None` in the same cases as [`RigidBody::from_mesh`].
    #[must_use]
    pub fn piece(
        &self,
        positions: &[[f32; 3]],
        triangles: &[[u32; 3]],
        density: f32,
    ) -> Option<Self> {
        let mut piece = Self::from_mesh(positions, triangles, density)?;
        let x = self.to_world(piece.x);
        piece = Self {
            x,
            v: self.velocity_at(x),
            inv_mass: piece.inv_mass,
            inv_inertia: piece.inv_inertia,
            shape: piece.shape,
            rest_time: 0.0,
            sleeping: false,
            ..self.clone()
        };
        Some(piece)
    }

    /// Whether the groups of both bodies let them collide.
    #[must_use]
    pub fn may_touch(&self, other: &Self) -> bool {
        self.groups & other.collides_with != 0 && other.groups & self.collides_with != 0
    }

    /// Returns `true` if this body is kinematic (infinite mass).
    #[must_use]
    pub fn is_kinematic(&self) -> bool {
        self.inv_mass <= 0.0
    }

    /// Sets the phase identifier.
    #[must_use]
    pub fn with_phase(mut self, phase: u32) -> Self {
        self.phase = phase;
        self
    }

    /// Sets the orientation quaternion.
    #[must_use]
    pub fn with_orientation(mut self, q: [f32; 4]) -> Self {
        self.q = quat_normalize(&q);
        self
    }

    /// Turns the body into a sensor: it notices others and lets them through.
    #[must_use]
    pub fn as_sensor(mut self) -> Self {
        self.sensor = true;
        self
    }

    /// Sets the friction multiplier and the bounciness.
    #[must_use]
    pub fn with_material(mut self, friction: f32, restitution: f32) -> Self {
        self.friction = friction;
        self.restitution = restitution;
        self
    }

    /// Sets the linear and angular velocity.
    #[must_use]
    pub fn with_velocity(mut self, v: [f32; 3], omega: [f32; 3]) -> Self {
        self.v = v;
        self.omega = omega;
        self
    }

    /// Wakes the body so the solver moves it again.
    pub fn wake(&mut self) {
        self.sleeping = false;
        self.rest_time = 0.0;
    }

    /// Adds a force (N) at the world-space `point` for the next step, and wakes the body.
    ///
    /// It acts evenly in all substeps, so it can hold a body against gravity.
    pub fn apply_force(&mut self, force: [f32; 3], point: [f32; 3]) {
        if !self.is_kinematic() {
            self.wake();
            self.force = add(self.force, force);
            self.torque = add(self.torque, cross(sub(point, self.x), force));
        }
    }

    /// Applies `impulse` (N·s) at the world-space `point` and wakes the body.
    pub fn apply_impulse(&mut self, impulse: [f32; 3], point: [f32; 3]) {
        if self.is_kinematic() {
            return;
        }
        self.wake();
        self.v = mul_add(self.v, impulse, self.inv_mass);
        let twist = cross(sub(point, self.x), impulse);
        self.omega = add(self.omega, mat_vec(&self.inv_inertia_world(), twist));
    }

    /// World position of a point given in the body frame.
    #[must_use]
    pub fn to_world(&self, local: [f32; 3]) -> [f32; 3] {
        add(self.x, rotate(&self.q, local))
    }

    /// Body-frame coordinates of a world-space point.
    #[must_use]
    pub fn to_local(&self, world: [f32; 3]) -> [f32; 3] {
        rotate_inv(&self.q, sub(world, self.x))
    }

    /// Velocity of the material point at the world-space `point`.
    #[must_use]
    pub fn velocity_at(&self, point: [f32; 3]) -> [f32; 3] {
        add(self.v, cross(self.omega, sub(point, self.x)))
    }

    /// The collision shape at the body's current pose.
    #[must_use]
    pub fn world_shape(&self) -> WorldShape {
        WorldShape::new(&self.shape, self.x, &self.q)
    }

    /// Inertia tensor in the body frame, or zero for a kinematic body.
    #[must_use]
    pub fn inertia(&self) -> [f32; 9] {
        inverse(&self.inv_inertia).unwrap_or([0.0; 9])
    }

    /// Angular momentum about the center of mass.
    #[must_use]
    pub fn angular_momentum(&self) -> [f32; 3] {
        let spin = rotate_inv(&self.q, self.omega);
        rotate(&self.q, mat_vec(&self.inertia(), spin))
    }

    /// Kinetic energy: `½ m v² + ½ ω · I ω`.
    #[must_use]
    pub fn kinetic_energy(&self) -> f32 {
        if self.is_kinematic() {
            return 0.0;
        }
        let linear = collision::vec3::len_sq(self.v) / self.inv_mass;
        0.5 * (linear + collision::vec3::dot(self.omega, self.angular_momentum()))
    }

    /// Moves the pose along the current velocity for `dt` seconds.
    pub(crate) fn advance_pose(&mut self, dt: f32) {
        self.x = mul_add(self.x, self.v, dt);
        self.q = turn(&self.q, scale(self.omega, dt));
    }

    /// Compute world-frame inverse inertia: `R · I⁻¹_body · Rᵀ`.
    #[must_use]
    pub fn inv_inertia_world(&self) -> [f32; 9] {
        rotate_tensor(&self.inv_inertia, &self.q)
    }

    /// Tight world-space AABB min/max for the broad phase. Infinite for a half-space.
    #[must_use]
    pub fn aabb_min_max(&self) -> ([f32; 3], [f32; 3]) {
        match self.world_shape().aabb() {
            Some(b) => (b.min, b.max),
            None => ([f32::NEG_INFINITY; 3], [f32::INFINITY; 3]),
        }
    }
}

impl Default for RigidBody {
    fn default() -> Self {
        Self::new([0.0; 3], 1.0, CollisionShape::Sphere { radius: 0.5 })
    }
}

/// Inverse of an inertia tensor, or of an inverse one.
pub(crate) fn inverse(tensor: &[f32; 9]) -> Option<[f32; 9]> {
    // Scale first: the determinant of a heavy body's tensor is too small for a direct test.
    let size = tensor[0] + tensor[4] + tensor[8];
    if size.is_nan() || size <= 0.0 {
        return None;
    }
    let unit = tensor.map(|c| c / size);
    mathlib::math3d::mat3_inverse(&unit).map(|m| m.map(|c| c / size))
}

/// Compute the inverse inertia tensor for a shape given its mass.
pub(crate) fn compute_inv_inertia(shape: &CollisionShape, mass: f32) -> [f32; 9] {
    if mass <= 0.0 {
        return [0.0; 9];
    }
    let diagonal = match *shape {
        CollisionShape::Sphere { radius } => [0.4 * mass * radius * radius; 3],
        CollisionShape::Box { half_extents } => {
            let [x, y, z] = half_extents.map(|h| h * h);
            [y + z, x + z, x + y].map(|s| mass / 3.0 * s)
        }
        CollisionShape::Capsule {
            radius: r,
            half_height: h,
        } => {
            // A cylinder plus two half-balls; the mass is shared by volume.
            let ball_share = 4.0 * r / (4.0 * r + 6.0 * h);
            let (ball, cylinder) = (mass * ball_share, mass * (1.0 - ball_share));
            let along = r * r * (0.5 * cylinder + 0.4 * ball);
            let across = cylinder * (0.25 * r * r + h * h / 3.0)
                + ball * (0.4 * r * r + h * h + 0.75 * h * r);
            [across, along, across]
        }
        CollisionShape::Cylinder {
            half_height,
            bottom,
            top,
        } => {
            let m = upright_cylinder(half_height, bottom, top).1;
            [m.across, m.along, m.across].map(|i| i * mass / m.volume)
        }
        CollisionShape::TaperedCapsule {
            half_height,
            bottom,
            top,
        } => {
            let m = upright_capsule(half_height, bottom, top).1;
            [m.across, m.along, m.across].map(|i| i * mass / m.volume)
        }
        CollisionShape::Group(ref all) => {
            let (volume, _, inertia) = all.mass();
            return inverse(&inertia.map(|i| i * mass / volume)).unwrap_or([0.0; 9]);
        }
        CollisionShape::Mesh(ref mesh) => {
            let p = mesh_mass(mesh);
            return inverse(&p.inertia.map(|i| i * mass / p.volume)).unwrap_or([0.0; 9]);
        }
        CollisionShape::Polyhedron(ref solid) => {
            let p = solid.mass_properties();
            return inverse(&p.inertia.map(|i| i * mass / p.volume)).unwrap_or([0.0; 9]);
        }
        CollisionShape::Compound(ref all) => {
            let triangles = all.parts.iter().flat_map(|(solid, at)| {
                let corner = |v: u32| add(solid.vertices()[v as usize], *at);
                solid.faces().flat_map(move |f| {
                    let c = f.corners;
                    (1..c.len() - 1).map(move |k| [corner(c[0]), corner(c[k]), corner(c[k + 1])])
                })
            });
            let p = MassProperties::of_triangles(triangles);
            return inverse(&p.inertia.map(|i| i * mass / p.volume)).unwrap_or([0.0; 9]);
        }
        CollisionShape::HalfSpace | CollisionShape::HeightField(_) => return [0.0; 9],
    };
    let [x, y, z] = diagonal.map(|i| if i > 0.0 { 1.0 / i } else { 0.0 });
    [x, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capsule_inertia_matches_its_limits() {
        // With no cylinder a capsule is a ball.
        let ball = compute_inv_inertia(&CollisionShape::Sphere { radius: 0.3 }, 2.0);
        let short = CollisionShape::Capsule {
            radius: 0.3,
            half_height: 0.0,
        };
        for (a, b) in ball.iter().zip(compute_inv_inertia(&short, 2.0)) {
            assert!((a - b).abs() < 1e-3 * ball[0], "{a} vs {b}");
        }
        // A thin one is a rod: I = m L² / 12.
        let rod = CollisionShape::Capsule {
            radius: 1e-3,
            half_height: 1.0,
        };
        let inertia = 1.0 / compute_inv_inertia(&rod, 3.0)[0];
        assert!((inertia - 1.0).abs() < 0.01, "{inertia}");
    }

    #[test]
    fn an_impulse_through_the_center_does_not_spin() {
        let mut b = RigidBody::new([1.0, 0.0, 0.0], 2.0, CollisionShape::Sphere { radius: 0.5 });
        b.apply_impulse([0.0, 4.0, 0.0], [1.0, -0.5, 0.0]);
        assert_eq!((b.v, b.omega), ([0.0, 2.0, 0.0], [0.0; 3]));
    }
}
