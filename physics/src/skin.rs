//! Shapes as triangles, for water and for pictures.

use crate::body::CollisionShape;
use crate::math_util::{V3, add, rotate};
use crate::shapes::{upright_capsule, upright_cylinder};
use collision::Polyhedron;
use std::f32::consts::TAU;

impl CollisionShape {
    /// The surface as triangles that run counter-clockwise when seen from outside, relative to the
    /// body. Round shapes get `sides` corners around. A half-space has none.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics::CollisionShape;
    /// let shape = CollisionShape::Box { half_extents: [1.0, 2.0, 3.0] };
    /// assert_eq!(shape.triangles(16).len(), 12);
    /// ```
    #[must_use]
    pub fn triangles(&self, sides: usize) -> Vec<[[f32; 3]; 3]> {
        let sides = sides.max(3);
        match self {
            Self::HalfSpace => Vec::new(),
            Self::Sphere { radius } => lathe(&caps([0.0; 2], [*radius; 2], sides), sides),
            Self::Capsule {
                radius,
                half_height,
            } => {
                let profile = caps([-half_height, *half_height], [*radius; 2], sides);
                lathe(&profile, sides)
            }
            Self::TaperedCapsule {
                half_height,
                bottom,
                top,
            } => {
                let c = upright_capsule(*half_height, *bottom, *top).0;
                let profile = caps([c.a[1], c.b[1]], [c.radius_a, c.radius_b], sides);
                lathe(&profile, sides)
            }
            Self::Cylinder {
                half_height,
                bottom,
                top,
            } => {
                let c = upright_cylinder(*half_height, *bottom, *top).0;
                let [low, high] = [c.a[1], c.b[1]];
                lathe(
                    &[[0.0, low], [*bottom, low], [*top, high], [0.0, high]],
                    sides,
                )
            }
            Self::Box { half_extents: h } => {
                let corner =
                    |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 1 { h[k] } else { -h[k] });
                let faces = [
                    [0, 2, 3, 1],
                    [4, 5, 7, 6],
                    [0, 1, 5, 4],
                    [2, 6, 7, 3],
                    [0, 4, 6, 2],
                    [1, 3, 7, 5],
                ];
                let split = |f: [usize; 4]| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]];
                let all = faces.into_iter().flat_map(split);
                all.map(|t| t.map(corner)).collect()
            }
            Self::Polyhedron(solid) => fans(solid).collect(),
            Self::Compound(all) => {
                let parts = all.parts.iter();
                let moved =
                    parts.flat_map(|(solid, at)| fans(solid).map(move |t| t.map(|p| add(p, *at))));
                moved.collect()
            }
            Self::Group(all) => {
                let moved = all.parts.iter().flat_map(|part| {
                    let own = part.shape.triangles(sides).into_iter();
                    own.map(|t| t.map(|p| add(part.at, rotate(&part.q, p))))
                });
                moved.collect()
            }
            Self::Mesh(mesh) => {
                let corner = |v: u32| mesh.positions()[v as usize];
                mesh.triangles().iter().map(|t| t.map(corner)).collect()
            }
            Self::HeightField(field) => {
                let wide = field.count()[0];
                let corner = |v: usize| field.corner(v % wide, v / wide);
                field.triangles().map(|t| t.map(corner)).collect()
            }
        }
    }
}

fn fans(solid: &Polyhedron) -> impl Iterator<Item = [V3; 3]> + '_ {
    let at = |v: u32| solid.vertices()[v as usize];
    solid.faces().flat_map(move |f| {
        let c = f.corners;
        (1..c.len() - 1).map(move |k| [at(c[0]), at(c[k]), at(c[k + 1])])
    })
}

/// Outline of two balls on the y axis and the cone around them, from below to above: `[r, y]`.
fn caps([low, high]: [f32; 2], [a, b]: [f32; 2], sides: usize) -> Vec<[f32; 2]> {
    let quarter = (sides / 4).max(2);
    // The cone touches both balls at this angle above their middle.
    let edge = if high > low {
        ((a - b) / (high - low)).clamp(-1.0, 1.0).asin()
    } else {
        0.0
    };
    let half = 0.25 * TAU;
    let arc = |y: f32, r: f32, from: f32, to: f32| {
        (0..=quarter).map(move |i| {
            let (sin, cos) = (from + (to - from) * i as f32 / quarter as f32).sin_cos();
            [r * cos.max(0.0), y + r * sin]
        })
    };
    arc(low, a, -half, edge)
        .chain(arc(high, b, edge, half))
        .collect()
}

/// Turns an outline `[r, y]` around the y axis.
fn lathe(profile: &[[f32; 2]], sides: usize) -> Vec<[V3; 3]> {
    let around: Vec<(f32, f32)> = (0..=sides)
        .map(|i| (TAU * (i % sides) as f32 / sides as f32).sin_cos())
        .collect();
    let mut out = Vec::with_capacity(2 * sides * profile.len());
    for rings in profile.windows(2) {
        let [[r0, y0], [r1, y1]] = [rings[0], rings[1]];
        if r0 == r1 && y0 == y1 {
            continue;
        }
        for w in around.windows(2) {
            let at = |(s, c): (f32, f32), r: f32, y: f32| [r * c, y, r * s];
            let [a, b] = [at(w[0], r0, y0), at(w[1], r0, y0)];
            let [c, d] = [at(w[0], r1, y1), at(w[1], r1, y1)];
            if r0 > 1e-6 {
                out.push([a, c, b]);
            }
            if r1 > 1e-6 {
                out.push([b, c, d]);
            }
        }
    }
    out
}
