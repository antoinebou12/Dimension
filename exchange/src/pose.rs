//! Places of nodes in the world, also during the recording.

use crate::stage::{Camera, Mesh, Stage, Track};
use std::collections::HashMap;

pub type Vec3 = [f64; 3];
/// `[x, y, z, w]`
pub type Quat = [f64; 4];

pub fn wide(v: [f32; 3]) -> Vec3 {
    v.map(f64::from)
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The direction of a vector, or `other` if it has none.
pub fn direction(v: Vec3, other: Vec3) -> Vec3 {
    let length = dot(v, v).sqrt();
    if length > 1e-12 {
        v.map(|x| x / length)
    } else {
        other
    }
}

pub fn unit(q: [f32; 4]) -> Quat {
    let q = q.map(f64::from);
    let length = q.iter().map(|x| x * x).sum::<f64>().sqrt();
    q.map(|x| x / length)
}

pub fn quat_dot(a: Quat, b: Quat) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Three columns and a shift: `p ↦ x·p₀ + y·p₁ + z·p₂ + shift`.
#[derive(Clone, Copy, Debug)]
pub struct Affine {
    pub columns: [Vec3; 3],
    pub shift: Vec3,
}

impl Affine {
    pub fn new(translation: [f32; 3], rotation: [f32; 4], scale: [f32; 3]) -> Self {
        let [x, y, z, w] = unit(rotation);
        let columns = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + w * z),
                2.0 * (x * z - w * y),
            ],
            [
                2.0 * (x * y - w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + w * x),
            ],
            [
                2.0 * (x * z + w * y),
                2.0 * (y * z - w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let scale = wide(scale);
        Self {
            columns: [0, 1, 2].map(|i| columns[i].map(|c| c * scale[i])),
            shift: wide(translation),
        }
    }

    pub fn turn(&self, v: Vec3) -> Vec3 {
        [0, 1, 2].map(|k| (0..3).map(|i| self.columns[i][k] * v[i]).sum())
    }

    pub fn point(&self, p: Vec3) -> Vec3 {
        let p = self.turn(p);
        [0, 1, 2].map(|k| p[k] + self.shift[k])
    }

    pub fn then(&self, inner: &Self) -> Self {
        Self {
            columns: inner.columns.map(|column| self.turn(column)),
            shift: self.point(inner.shift),
        }
    }

    /// Whether it turns the inside out, as a mirror does.
    pub fn mirrors(&self) -> bool {
        let [x, y, z] = self.columns;
        dot(cross(x, y), z) < 0.0
    }

    /// Normals need the cofactors, or they are wrong for a stretched body.
    pub fn normal(&self, n: Vec3) -> Vec3 {
        let [x, y, z] = self.columns;
        let side = if self.mirrors() { -1.0 } else { 1.0 };
        let cofactors = [cross(y, z), cross(z, x), cross(x, y)];
        let sum = [0, 1, 2].map(|k| side * (0..3).map(|i| cofactors[i][k] * n[i]).sum::<f64>());
        direction(sum, [0.0, 1.0, 0.0])
    }

    /// The rotation without stretching and shearing.
    pub fn rotation(&self) -> Quat {
        let x = direction(self.columns[0], [1.0, 0.0, 0.0]);
        let across = dot(self.columns[1], x);
        let y = sub(self.columns[1], x.map(|c| c * across));
        quaternion([x, direction(y, any_side(x)), [0.0; 3]])
    }
}

/// A direction with a right angle to `x`.
fn any_side(x: Vec3) -> Vec3 {
    let other = if x[0].abs() < 0.7 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    direction(cross(x, other), [0.0, 1.0, 0.0])
}

/// The rotation with these axes. The third one follows from the others.
fn quaternion([x, y, _]: [Vec3; 3]) -> Quat {
    let z = cross(x, y);
    // Four ways to the same rotation. The one with the largest number is the most exact.
    let squares = [
        1.0 + x[0] - y[1] - z[2],
        1.0 - x[0] + y[1] - z[2],
        1.0 - x[0] - y[1] + z[2],
        1.0 + x[0] + y[1] + z[2],
    ];
    let largest = (0..4).max_by(|&a, &b| squares[a].total_cmp(&squares[b]));
    let q = match largest {
        Some(0) => [squares[0], x[1] + y[0], z[0] + x[2], y[2] - z[1]],
        Some(1) => [x[1] + y[0], squares[1], y[2] + z[1], z[0] - x[2]],
        Some(2) => [z[0] + x[2], y[2] + z[1], squares[2], x[1] - y[0]],
        _ => [y[2] - z[1], z[0] - x[2], x[1] - y[0], squares[3]],
    };
    let length = quat_dot(q, q).sqrt();
    q.map(|c| c / length)
}

/// The rotation of a camera, which looks along -Z with +Y up.
pub fn camera_rotation(camera: &Camera) -> Quat {
    let back = sub(wide(camera.position), wide(camera.target));
    let z = direction(back, [0.0, 0.0, 1.0]);
    let x = cross([0.0, 1.0, 0.0], z);
    let x = direction(x, [1.0, 0.0, 0.0]);
    quaternion([x, cross(z, x), z])
}

/// A stage with its recording, sorted by node.
pub struct Motion<'a> {
    pub stage: &'a Stage,
    tracks: Vec<Option<&'a Track>>,
}

impl<'a> Motion<'a> {
    pub fn new(stage: &'a Stage) -> Self {
        let mut tracks = vec![None; stage.nodes.len()];
        for track in stage.clip.iter().flat_map(|clip| &clip.tracks) {
            tracks[track.node] = Some(track);
        }
        Self { stage, tracks }
    }

    pub fn track(&self, node: usize) -> Option<&'a Track> {
        self.tracks[node]
    }

    /// The recorded times, starting at 0.
    pub fn times(&self) -> Vec<f32> {
        let times = self.stage.clip.as_ref().map_or(&[][..], |clip| &clip.times);
        let start = times.first().copied().unwrap_or(0.0);
        times.iter().map(|t| t - start).collect()
    }

    /// The matrix of a node in its parent, at a recorded time or as it is now.
    pub fn local(&self, node: usize, time: Option<usize>) -> Affine {
        let rest = &self.stage.nodes[node];
        let track = self.tracks[node].zip(time);
        let translation = track.and_then(|(track, k)| track.translations.get(k));
        let rotation = track.and_then(|(track, k)| track.rotations.get(k));
        Affine::new(
            *translation.unwrap_or(&rest.translation),
            *rotation.unwrap_or(&rest.rotation),
            rest.scale,
        )
    }

    /// The matrices of all nodes in the world.
    pub fn world(&self, time: Option<usize>) -> Vec<Affine> {
        let mut all: Vec<Affine> = Vec::with_capacity(self.stage.nodes.len());
        for (i, node) in self.stage.nodes.iter().enumerate() {
            let local = self.local(i, time);
            all.push(node.parent.map_or(local, |parent| all[parent].then(&local)));
        }
        all
    }

    /// Whether a node or something above it moves during the recording.
    pub fn moves(&self, node: usize) -> bool {
        let moved = |track: &Track| !track.translations.is_empty() || !track.rotations.is_empty();
        self.tracks[node].is_some_and(moved)
            || (self.stage.nodes[node].parent).is_some_and(|parent| self.moves(parent))
    }
}

/// Corners that share place and normal, for example at the seam of a texture. They have to keep one
/// normal when the mesh bends.
pub struct Smoothing {
    group: Vec<usize>,
    count: usize,
}

impl Smoothing {
    pub fn new(mesh: &Mesh) -> Self {
        let mut known = HashMap::new();
        let normals = mesh.normals.iter().map(Some).chain(std::iter::repeat(None));
        let group = mesh
            .positions
            .iter()
            .zip(normals)
            .map(|(position, normal)| {
                // Rounded, because two computations of one normal differ in the last bits.
                let normal = normal.map(|n| n.map(|x| (x * 1000.0).round() as i32));
                let next = known.len();
                *known
                    .entry((position.map(f32::to_bits), normal))
                    .or_insert(next)
            });
        let group = group.collect();
        Self {
            group,
            count: known.len(),
        }
    }

    /// Normals of a bent mesh. Large triangles count more.
    pub fn normals(&self, positions: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
        let mut sums = vec![[0.0; 3]; self.count];
        for triangle in triangles {
            let normal = triangle_normal(triangle.map(|i| wide(positions[i as usize])));
            for &corner in triangle {
                let sum = &mut sums[self.group[corner as usize]];
                *sum = [0, 1, 2].map(|k| sum[k] + normal[k]);
            }
        }
        let normal = |&group: &usize| direction(sums[group], [0.0, 1.0, 0.0]);
        self.group
            .iter()
            .map(|g| normal(g).map(|x| x as f32))
            .collect()
    }
}

/// Points out of the triangle, and is twice as long as the triangle is large.
pub fn triangle_normal([a, b, c]: [Vec3; 3]) -> Vec3 {
    cross(sub(b, a), sub(c, a))
}
