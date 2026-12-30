//! Convex parts, as lists of corners. A cut body collides as many of them.

use super::store::hull;
use crate::viewport::math::{Vec3, dot, mix, scale};
use collision::Polyhedron;
use collision::polyhedron::MassProperties;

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
}

/// What of a convex part lies in the half space. Slivers are left out.
pub fn clip(part: &[Vec3], half: Half) -> Option<Vec<Vec3>> {
    let height = |p: &Vec3| dot(half.normal, *p) - half.offset;
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for h in part.iter().map(height) {
        (low, high) = (low.min(h), high.max(h));
    }
    let hardly = 1e-4 * (high - low).max(1e-4);
    if low >= -hardly {
        return None;
    }
    if high <= hardly {
        return Some(part.to_vec());
    }
    let solid = Polyhedron::from_points(part, 0.0, 64)?;
    let points = solid.vertices();
    let mut kept: Vec<Vec3> = points
        .iter()
        .filter(|p| height(p) <= 0.0)
        .copied()
        .collect();
    for face in solid.faces() {
        for (k, a) in face.corners.iter().enumerate() {
            let b = face.corners[(k + 1) % face.corners.len()];
            if *a < b {
                let [p, q] = [*a, b].map(|i| points[i as usize]);
                let (from, to) = (height(&p), height(&q));
                if from * to < 0.0 {
                    kept.push(mix(p, q, from / (from - to)));
                }
            }
        }
    }
    (kept.len() >= 4).then_some(kept)
}

/// What lies in all half spaces.
pub fn inside(part: &[Vec3], halves: &[Half]) -> Option<Vec<Vec3>> {
    halves
        .iter()
        .try_fold(part.to_vec(), |part, half| clip(&part, *half))
}

/// What is left of a convex part without the convex region where all half spaces overlap.
pub fn without(part: &[Vec3], region: &[Half]) -> Vec<Vec<Vec3>> {
    if inside(part, region).is_none() {
        return vec![part.to_vec()];
    }
    let mut left = Vec::new();
    let mut rest = Some(part.to_vec());
    for half in region {
        let Some(whole) = rest else {
            break;
        };
        left.extend(clip(&whole, half.other_side()));
        rest = clip(&whole, *half);
    }
    left
}

/// The faces of the convex hull, with the inside below.
pub fn faces(part: &[Vec3]) -> Vec<Half> {
    let Some(solid) = Polyhedron::from_points(part, 0.0, 64) else {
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
