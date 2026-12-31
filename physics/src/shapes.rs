//! Round solids along an axis, and bodies that are made of several shapes.

use crate::body::{CollisionShape, RigidBody, WorldShape, compute_inv_inertia, inverse};
use crate::math_util::{Quat, V3, add, dot, len, mul_add, rotate, rotate_tensor, scale, sub};
use collision::{CastHit, sweep, sweep_half_space};
use collision::{Cylinder, Motion, Patch, RoundMass, TaperedCapsule};
use mathlib::math3d::{QUAT_IDENTITY, quat_mul, quat_normalize};
use std::sync::Arc;

/// One shape of a [`Group`] and where it sits in the body.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Part {
    /// The shape in its own coordinates.
    pub shape: CollisionShape,
    /// Its origin in the coordinates of the body.
    pub at: [f32; 3],
    /// Its orientation in the body, `[w, x, y, z]`.
    pub q: [f32; 4],
}

impl Part {
    /// Places a shape in a body without turning it.
    #[must_use]
    pub fn new(shape: CollisionShape, at: [f32; 3]) -> Self {
        Self {
            shape,
            at,
            q: QUAT_IDENTITY,
        }
    }

    /// Turns the shape about its own origin.
    #[must_use]
    pub fn turned(mut self, q: [f32; 4]) -> Self {
        self.q = quat_normalize(&q);
        self
    }
}

/// Several shapes that move as one body. See [`RigidBody::from_parts`].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Group {
    /// The shapes, placed relative to the center of mass of the body.
    pub parts: Vec<Part>,
    /// Radius around the origin of the body that holds all shapes.
    pub radius: f32,
}

impl Group {
    /// Groups shapes whose places are relative to the center of mass of the body.
    #[must_use]
    pub fn new(parts: Vec<Part>) -> Self {
        let far = parts.iter().map(|p| len(p.at) + p.shape.bounding_radius());
        Self {
            radius: far.fold(0.0, f32::max),
            parts,
        }
    }

    pub(crate) fn place(&self, x: V3, q: &Quat) -> Vec<WorldShape> {
        let place =
            |p: &Part| WorldShape::new(&p.shape, add(x, rotate(q, p.at)), &quat_mul(q, &p.q));
        self.parts.iter().map(place).collect()
    }

    /// Volume, center and inertia about the center for density 1.
    pub(crate) fn mass(&self) -> (f32, V3, [f32; 9]) {
        let volumes: Vec<f32> = self.parts.iter().map(|p| p.shape.volume()).collect();
        let volume: f32 = volumes.iter().sum();
        let all = || self.parts.iter().zip(&volumes);
        let sum = all().fold([0.0; 3], |s, (p, v)| mul_add(s, p.at, *v));
        let center = scale(sum, 1.0 / volume.max(f32::MIN_POSITIVE));
        let mut inertia = [0.0; 9];
        for (p, v) in all().filter(|(_, v)| **v > 0.0) {
            let own = inverse(&compute_inv_inertia(&p.shape, *v)).unwrap_or([0.0; 9]);
            let own = rotate_tensor(&own, &p.q);
            let d = sub(p.at, center);
            for r in 0..3 {
                for c in 0..3 {
                    let far = if r == c { dot(d, d) } else { 0.0 };
                    inertia[3 * r + c] += own[3 * r + c] + v * (far - d[r] * d[c]);
                }
            }
        }
        (volume, center, inertia)
    }
}

/// The upright cylinder with its center of mass at the origin.
pub(crate) fn upright_cylinder(half_height: f32, bottom: f32, top: f32) -> (Cylinder, RoundMass) {
    let solid = Cylinder::new([0.0; 3], [0.0, 2.0 * half_height, 0.0], bottom, top);
    let mass = solid.mass();
    let at = |y: f32| [0.0, y - mass.center, 0.0];
    let solid = Cylinder::new(at(0.0), at(2.0 * half_height), bottom, top);
    (solid, mass)
}

/// The upright tapered capsule with its center of mass at the origin.
pub(crate) fn upright_capsule(
    half_height: f32,
    bottom: f32,
    top: f32,
) -> (TaperedCapsule, RoundMass) {
    let mut solid = TaperedCapsule::new([0.0; 3], [0.0, 2.0 * half_height, 0.0], bottom, top);
    let mass = solid.mass();
    // If one ball swallows the other one, both ends are the same point, maybe not the first one.
    let center = solid.a[1] + mass.center;
    solid.a[1] -= center;
    solid.b[1] -= center;
    (solid, mass)
}

impl RigidBody {
    /// Creates a body from several shapes with a density in kg/m³.
    ///
    /// The places are in world space. The body gets its position from the center of mass.
    /// Returns `None` if no shape has a volume.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics::{CollisionShape, Part, RigidBody};
    /// let handle = CollisionShape::Cylinder { half_height: 0.4, bottom: 0.03, top: 0.03 };
    /// let head = CollisionShape::Box { half_extents: [0.15, 0.06, 0.06] };
    /// let parts = vec![Part::new(handle, [0.0, 0.4, 0.0]), Part::new(head, [0.0, 0.86, 0.0])];
    /// let hammer = RigidBody::from_parts(parts, 1000.0).unwrap();
    /// assert!(hammer.x[1] > 0.6); // the head is heavier
    /// ```
    #[must_use]
    pub fn from_parts(mut parts: Vec<Part>, density: f32) -> Option<Self> {
        let (volume, center, inertia) = Group::new(parts.clone()).mass();
        let mass = volume * density;
        if !(mass > 0.0 && mass.is_finite()) {
            return None;
        }
        for p in &mut parts {
            p.at = sub(p.at, center);
        }
        let shape = CollisionShape::Group(Arc::new(Group::new(parts)));
        let mut body = Self::new(center, 0.0, shape);
        body.inv_mass = 1.0 / mass;
        body.inv_inertia = inverse(&inertia.map(|i| i * density))?;
        Some(body)
    }
}

impl WorldShape {
    /// The shape as one convex solid, unless it is infinite or has several parts.
    #[must_use]
    pub fn convex(&self) -> Option<&dyn Patch> {
        match self {
            Self::Sphere(s) => Some(s),
            Self::Box(b) => Some(b),
            Self::Capsule(c) => Some(c),
            Self::Polyhedron(p) => Some(p),
            Self::Cylinder(c) => Some(c),
            Self::TaperedCapsule(c) => Some(c),
            Self::Compound(_)
            | Self::Group(_)
            | Self::Mesh(_)
            | Self::HeightField(_)
            | Self::HalfSpace(_) => None,
        }
    }

    /// Moves this shape through `motion` and returns where it first touches `target`.
    ///
    /// Meshes, terrains and half-spaces can be hit, but do not move.
    #[must_use]
    pub fn sweep(&self, motion: &Motion, target: &Self) -> Option<CastHit> {
        let first = |hits: &mut dyn Iterator<Item = CastHit>| {
            hits.min_by(|a, b| {
                let key = |h: &CastHit| [h.fraction, -h.depth];
                key(a)
                    .partial_cmp(&key(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        };
        match (self, target) {
            (Self::Compound(parts), _) => first(
                &mut parts
                    .iter()
                    .filter_map(|p| Self::Polyhedron(p.clone()).sweep(motion, target)),
            ),
            (Self::Group(parts), _) => {
                first(&mut parts.iter().filter_map(|p| p.sweep(motion, target)))
            }
            (_, Self::Compound(parts)) => first(
                &mut parts
                    .iter()
                    .filter_map(|p| self.sweep(motion, &Self::Polyhedron(p.clone()))),
            ),
            (_, Self::Group(parts)) => {
                first(&mut parts.iter().filter_map(|p| self.sweep(motion, p)))
            }
            (_, Self::HalfSpace(plane)) => sweep_half_space(&self.convex()?, motion, plane),
            (_, Self::Mesh(mesh)) => mesh.sweep(&self.convex()?, &self.aabb()?, motion),
            (_, Self::HeightField(ground)) => ground.sweep(&self.convex()?, &self.aabb()?, motion),
            _ => sweep(&self.convex()?, motion, &target.convex()?),
        }
    }
}
