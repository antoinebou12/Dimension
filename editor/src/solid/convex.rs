//! Convex parts, as lists of corners. A cut body collides as many of them.

use super::store::hull;
use crate::viewport::math::{Vec3, scale};
use collision::polyhedron::MassProperties;
use collision::{HalfSpace, Polyhedron};

/// More parts than this make a body slow to collide.
pub const MOST: usize = 96;

/// All points with `normal · p <= offset`.
#[derive(Clone, Copy, Debug)]
pub struct Half {
    pub normal: Vec3,
    pub offset: f32,
}

impl Half {
    pub fn below(normal: Vec3, offset: f32) -> Self {
        Self { normal, offset }
    }

    pub fn above(normal: Vec3, offset: f32) -> Self {
        Self {
            normal: scale(normal, -1.0),
            offset: -offset,
        }
    }

    pub fn other_side(self) -> Self {
        Self::above(self.normal, self.offset)
    }

    fn plane(self) -> HalfSpace {
        HalfSpace::new(self.normal, self.offset)
    }
}

fn solid(part: &[Vec3]) -> Option<Polyhedron> {
    Polyhedron::from_points(part, 0.0, 64)
}

/// What of a convex part lies in the half space. Slivers are left out.
pub fn clip(part: &[Vec3], half: Half) -> Option<Vec<Vec3>> {
    inside(part, &[half])
}

/// What lies in all half spaces.
pub fn inside(part: &[Vec3], halves: &[Half]) -> Option<Vec<Vec3>> {
    let mut halves = halves.iter();
    let left = halves.try_fold(solid(part)?, |solid, half| solid.cut(&half.plane()))?;
    Some(left.vertices().to_vec())
}

/// What is left of a convex part without the convex region where all half spaces overlap.
pub fn without(part: &[Vec3], region: &[Half]) -> Vec<Vec<Vec3>> {
    if inside(part, region).is_none() {
        return vec![part.to_vec()];
    }
    let mut left = Vec::new();
    let mut rest = solid(part);
    for half in region {
        let Some(whole) = rest else {
            break;
        };
        let away = whole.cut(&half.other_side().plane());
        left.extend(away.map(|s| s.vertices().to_vec()));
        rest = whole.cut(&half.plane());
    }
    left
}

/// The faces of the convex hull, with the inside below.
pub fn faces(part: &[Vec3]) -> Vec<Half> {
    let Some(solid) = solid(part) else {
        return Vec::new();
    };
    solid
        .faces()
        .map(|f| Half::below(f.plane.normal, f.plane.offset))
        .collect()
}

/// Center of a convex part.
pub fn center(part: &[Vec3]) -> Vec3 {
    let sum = part
        .iter()
        .fold([0.0; 3], |s, p| [0, 1, 2].map(|k| s[k] + p[k]));
    scale(sum, 1.0 / part.len().max(1) as f32)
}

pub fn mass(points: &[Vec3], triangles: &[[u32; 3]]) -> MassProperties {
    MassProperties::of_triangles(triangles.iter().map(|t| t.map(|i| points[i as usize])))
}

/// The hull as a single part if the shape fills it, so that it was convex all along.
pub fn if_convex(points: &[Vec3], volume: f32) -> Option<Vec<Vec3>> {
    let (corners, triangles) = hull(points)?;
    let filled = mass(&corners, &triangles).volume;
    // The hull has 64 corners at most, so a fine ball is a little larger than its hull.
    (volume > 0.98 * filled).then_some(corners)
}
