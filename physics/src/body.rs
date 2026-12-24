//! Rigid body: position, quaternion orientation, velocity, inertia, collision shape.
//!
//! Unlike particle-based shape-matching, [`RigidBody`] tracks orientation as a
//! quaternion and angular velocity explicitly.

use crate::math_util::{
    add, cross, mat_vec, mul_add, rotate, rotate_inv, rotate_tensor, scale, sub, turn,
};
use collision::{Aabb, Capsule, HalfSpace, MassProperties, Obb, PlacedPolyhedron, Polyhedron};
use collision::{Sdf, Sphere};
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
    /// Convex solid with flat faces. Copies of the body share it.
    ///
    /// Its origin must be the center of mass. [`RigidBody::from_mesh`] takes care of that.
    Polyhedron(Arc<Polyhedron>),
    /// Everything below the body's local XZ plane: an infinite floor. Meant for fixed bodies.
    HalfSpace,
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
            Self::Polyhedron(solid) => solid.radius(),
            Self::HalfSpace => f32::INFINITY,
        }
    }

    /// Volume of the shape (zero for the infinite [`CollisionShape::HalfSpace`]).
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
            Self::Polyhedron(solid) => solid.mass_properties().volume,
            Self::HalfSpace => 0.0,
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
    /// World-space half-space.
    HalfSpace(HalfSpace),
}

impl WorldShape {
    /// Places `shape` at position `x` with orientation `q`.
    #[must_use]
    pub fn new(shape: &CollisionShape, x: [f32; 3], q: &[f32; 4]) -> Self {
        match *shape {
            CollisionShape::Polyhedron(ref solid) => {
                Self::Polyhedron(PlacedPolyhedron::new(solid.clone(), x, *q))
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
            CollisionShape::HalfSpace => {
                let normal = rotate(q, [0.0, 1.0, 0.0]);
                Self::HalfSpace(HalfSpace::new(normal, collision::vec3::dot(normal, x)))
            }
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
            Self::HalfSpace(_) => None,
        }
    }

    /// Signed distance from `p` to the surface (negative inside) and the outward normal there.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        match self {
            Self::Sphere(s) => (s.distance(p), s.normal(p)),
            Self::Box(b) => (b.distance(p), b.normal(p)),
            Self::Capsule(c) => (c.distance(p), c.normal(p)),
            Self::Polyhedron(solid) => solid.closest(p),
            Self::HalfSpace(h) => (h.distance(p), h.normal),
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

    // ── Metadata ────────────────────────────────────────────────
    /// Phase for collision grouping.
    pub phase: u32,
    /// Whether this body is currently sleeping. Call [`RigidBody::wake`] after moving it by hand.
    pub sleeping: bool,
    /// Seconds this body has been almost still. Its island sleeps once every body has rested.
    pub rest_time: f32,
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
        piece.x = self.to_world(piece.x);
        piece.q = self.q;
        piece.v = self.velocity_at(piece.x);
        piece.omega = self.omega;
        piece.friction = self.friction;
        piece.restitution = self.restitution;
        piece.phase = self.phase;
        Some(piece)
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
fn inverse(tensor: &[f32; 9]) -> Option<[f32; 9]> {
    // Scale first: the determinant of a heavy body's tensor is too small for a direct test.
    let size = tensor[0] + tensor[4] + tensor[8];
    if size.is_nan() || size <= 0.0 {
        return None;
    }
    let unit = tensor.map(|c| c / size);
    mathlib::math3d::mat3_inverse(&unit).map(|m| m.map(|c| c / size))
}

/// Compute the inverse inertia tensor for a shape given its mass.
fn compute_inv_inertia(shape: &CollisionShape, mass: f32) -> [f32; 9] {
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
        CollisionShape::Polyhedron(ref solid) => {
            let p = solid.mass_properties();
            return inverse(&p.inertia.map(|i| i * mass / p.volume)).unwrap_or([0.0; 9]);
        }
        CollisionShape::HalfSpace => return [0.0; 9],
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
