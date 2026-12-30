//! What a scanner sees of a mesh, and how far points are from it.

use crate::vec3::{add, closest_on_triangle, cross, distance, normalize, scale, sub, V3};
use crate::TriMesh;
use collision::{ray_triangle, Aabb, BvhTree};
use std::f32::consts::TAU;

/// The triangles of a mesh in a tree of boxes, to find the closest one or the first one on a ray.
///
/// # Examples
///
/// ```
/// use geometry::scan::MeshTree;
/// use geometry::TriMesh;
/// let tree = MeshTree::new(&TriMesh::cuboid([1.0; 3]));
/// assert_eq!(tree.closest([0.5, 3.0, 0.0], 1.0), [0.5, 1.0, 0.0]);
/// assert_eq!(tree.hit([0.5, 3.0, 0.2], [0.0, -1.0, 0.0]), Some(2.0));
/// assert_eq!(tree.hit([0.5, 3.0, 0.2], [0.0, 1.0, 0.0]), None);
/// ```
#[derive(Clone, Debug)]
pub struct MeshTree {
    triangles: Vec<[V3; 3]>,
    tree: BvhTree<u32>,
}

impl MeshTree {
    /// Sorts the triangles of a mesh into the tree.
    #[must_use]
    pub fn new(mesh: &TriMesh) -> Self {
        let corners = (0..mesh.num_triangles()).map(|i| mesh.triangle(i));
        Self::of_triangles(corners.collect())
    }

    pub(crate) fn of_triangles(triangles: Vec<[V3; 3]>) -> Self {
        let boxes: Vec<_> = (0..)
            .zip(&triangles)
            .map(|(i, t)| (i, crate::mesh::triangle_bounds(t)))
            .collect();
        Self {
            tree: BvhTree::build(&boxes),
            triangles,
        }
    }

    /// Point of the mesh that is closest to `p`. `guess` is about how far away it is, and a good
    /// one saves time.
    #[must_use]
    pub fn closest(&self, p: [f32; 3], guess: f32) -> [f32; 3] {
        let mut reach = guess.max(f32::MIN_POSITIVE);
        loop {
            let query = Aabb::new(p, p).expand(reach);
            let mut best = (f32::INFINITY, p);
            self.tree.for_each_overlap(&query, |i| {
                let q = closest_on_triangle(p, self.triangles[i as usize]);
                let d = distance(p, q);
                if d < best.0 {
                    best = (d, q);
                }
            });
            // A hit outside of the searched ball could hide a closer one.
            if best.0 <= reach {
                return best.1;
            }
            reach *= 2.0;
            if !reach.is_finite() {
                return p;
            }
        }
    }

    /// How far a ray goes until it hits the mesh, in lengths of `direction`.
    #[must_use]
    pub fn hit(&self, origin: [f32; 3], direction: [f32; 3]) -> Option<f32> {
        let exact = |i: u32| {
            let [a, b, c] = &self.triangles[i as usize];
            ray_triangle(&origin, &direction, a, b, c)
        };
        let first = self
            .tree
            .closest_hit(&origin, &direction, f32::INFINITY, exact);
        first.map(|(_, far)| far)
    }
}

/// The points that a scanner measures from a few places around a mesh.
///
/// From each of the `eyes`, it sends out rays that are spread evenly, and keeps where they hit
/// first. So the points are far apart where a ray only grazes the surface, and there are none
/// where something is in the way. Every measured distance is wrong by about `noise`, which is the
/// standard deviation of a normal distribution.
///
/// Together they are `count` points, or fewer if the rays hardly ever hit. The same input always
/// gives the same points.
///
/// # Examples
///
/// ```
/// use geometry::{scan_mesh, TriMesh};
/// let ball = TriMesh::icosphere(1.0, 4);
/// let points = scan_mesh(&ball, &[[0.0, 0.0, 5.0]], 200, 0.0);
/// // From one place, only this side of the ball is visible.
/// assert_eq!(points.len(), 200);
/// assert!(points.iter().all(|p| p[2] > 0.15));
/// ```
#[must_use]
pub fn scan_mesh(mesh: &TriMesh, eyes: &[[f32; 3]], count: usize, noise: f32) -> Vec<[f32; 3]> {
    let Some(bounds) = mesh.bounds() else {
        return Vec::new();
    };
    let middle = scale(add(bounds.min, bounds.max), 0.5);
    let radius = 0.5 * distance(bounds.min, bounds.max);
    let tree = MeshTree::new(mesh);
    let mut errors = NormalNumbers(1);
    let mut points = Vec::with_capacity(count);
    for (i, &eye) in eyes.iter().enumerate() {
        let wanted = count * (i + 1) / eyes.len();
        let forward = normalize(sub(middle, eye));
        let helper = if forward[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let right = normalize(cross(forward, helper));
        let up = cross(right, forward);
        for ray in 0..40 * count {
            if points.len() >= wanted {
                break;
            }
            // Steps by these two fractions fill a square evenly, for any number of rays (Roberts,
            // *The unreasonable effectiveness of quasirandom sequences*, 2018).
            let part = |step: f64| 2.0 * ((ray as f64 * step + 0.5).fract() as f32) - 1.0;
            let aside = scale(right, radius * part(0.754_877_666_246_692_8));
            let above = scale(up, radius * part(0.569_840_290_998_053_3));
            let direction = normalize(sub(add(middle, add(aside, above)), eye));
            if let Some(far) = tree.hit(eye, direction) {
                points.push(add(eye, scale(direction, far + noise * errors.next())));
            }
        }
    }
    points
}

/// Random numbers with the mean 0 and the standard deviation 1 (Box and Muller, 1958).
struct NormalNumbers(u32);

impl NormalNumbers {
    /// Between 0 and 1, without both ends.
    fn even(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.0 >> 9) as f32 + 0.5) / (1 << 23) as f32
    }

    fn next(&mut self) -> f32 {
        let size = (-2.0 * self.even().ln()).sqrt();
        size * (TAU * self.even()).cos()
    }
}

/// How far each point is from a mesh.
///
/// # Examples
///
/// ```
/// use geometry::{scan::distances_to_mesh, TriMesh};
/// let cube = TriMesh::cuboid([1.0; 3]);
/// assert_eq!(distances_to_mesh(&[[1.5, 0.0, 0.0], [0.0, 0.75, 0.0]], &cube), [0.5, 0.25]);
/// ```
#[must_use]
pub fn distances_to_mesh(points: &[[f32; 3]], mesh: &TriMesh) -> Vec<f32> {
    let tree = MeshTree::new(mesh);
    let size = mesh.bounds().map_or(1.0, |b| distance(b.max, b.min));
    points
        .iter()
        .map(|&p| distance(p, tree.closest(p, 0.01 * size)))
        .collect()
}
