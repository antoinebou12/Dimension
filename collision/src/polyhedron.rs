//! Convex solids with flat faces, made from any points.
//!
//! [`Polyhedron::from_points`] builds the convex hull with Quickhull: it starts with a tetrahedron
//! and always adds the point that is farthest outside. That order makes it possible to stop early,
//! so that a model with thousands of points becomes a solid with a few dozen corners. Triangles in
//! one plane are then joined to a single face.
//!
//! Contacts work like those of boxes. The face that separates the solids best gives the normal,
//! and the opposite face is clipped against it, for up to four contact points. Where an edge or a
//! corner is closer than any face, GJK and EPA find the single point.

use crate::gjk::{convex_contact, gjk_distance};
use crate::vec3::{add, col, cross, dot, len, mul_add, neg, normalize_or, scale, sub, V3};
use crate::{Aabb, Capsule, HalfSpace, Manifold, Obb, Sphere, Support};
use std::collections::HashMap;
use std::sync::Arc;

type P3 = [f64; 3];

/// Convex solid with flat faces, in its own coordinates. See the [module](self) for how it works.
///
/// # Examples
///
/// ```
/// use collision::Polyhedron;
/// let mut points = vec![[0.0, 0.0, 0.0]]; // Inside, so it does not matter.
/// for i in 0..8 {
///     points.push([0, 1, 2].map(|k| if i >> k & 1 == 1 { 1.0 } else { -1.0 }));
/// }
/// let cube = Polyhedron::from_points(&points, 0.0, 64).unwrap();
/// assert_eq!(cube.vertices().len(), 8);
/// assert_eq!(cube.faces().count(), 6);
/// assert!((cube.mass_properties().volume - 8.0).abs() < 1e-5);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Polyhedron {
    vertices: Vec<V3>,
    planes: Vec<HalfSpace>,
    /// Corners of all faces, one after the other, counter-clockwise from outside.
    corners: Vec<u32>,
    /// Where the corners of each face end.
    ends: Vec<u32>,
}

/// One face of a [`Polyhedron`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face<'a> {
    /// The plane of the face. All of the solid is behind it.
    pub plane: HalfSpace,
    /// Vertices around the face, counter-clockwise from outside.
    pub corners: &'a [u32],
}

/// Volume, center and inertia of a solid with a density of one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassProperties {
    /// Volume, which is also the mass.
    pub volume: f32,
    /// Center of mass.
    pub center: [f32; 3],
    /// Inertia tensor about the center of mass (symmetric 3×3).
    pub inertia: [f32; 9],
}

impl MassProperties {
    /// Works for any closed surface with outward faces, given as triangles. It adds up the
    /// tetrahedra between each triangle and one fixed point.
    ///
    /// # Examples
    ///
    /// ```
    /// use collision::MassProperties;
    /// // A tetrahedron with three right angles at the origin.
    /// let [o, x, y, z] = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    /// let p = MassProperties::of_triangles([[o, y, x], [o, z, y], [o, x, z], [x, y, z]]);
    /// assert!((p.volume - 1.0 / 6.0).abs() < 1e-6);
    /// assert!((p.center[0] - 0.25).abs() < 1e-6);
    /// ```
    #[must_use]
    pub fn of_triangles(triangles: impl IntoIterator<Item = [[f32; 3]; 3]>) -> Self {
        let mut origin = None;
        let (mut six, mut first) = (0.0, [0.0; 3]);
        // Integrals of x·x, x·y and so on.
        let mut second = [[0.0; 3]; 3];
        for t in triangles {
            let t = t.map(|p| p.map(f64::from));
            // Close to the solid, so that nothing large cancels out.
            let o = *origin.get_or_insert(t[0]);
            let [a, b, c] = t.map(|p| minus(p, o));
            let d = dot64(a, cross64(b, c));
            six += d;
            let sum = [0, 1, 2].map(|k| a[k] + b[k] + c[k]);
            for i in 0..3 {
                first[i] += d * sum[i];
                for j in 0..3 {
                    second[i][j] +=
                        d * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + sum[i] * sum[j]) / 120.0;
                }
            }
        }
        let volume = six / 6.0;
        if volume.abs() < 1e-300 {
            return Self {
                volume: 0.0,
                center: origin.unwrap_or_default().map(|v| v as f32),
                inertia: [0.0; 9],
            };
        }
        let middle = first.map(|v| v / (4.0 * six));
        let about = |i: usize, j: usize| second[i][j] - volume * middle[i] * middle[j];
        let trace = about(0, 0) + about(1, 1) + about(2, 2);
        let o = origin.unwrap_or_default();
        Self {
            volume: volume as f32,
            center: [0, 1, 2].map(|k| (o[k] + middle[k]) as f32),
            inertia: std::array::from_fn(|n| {
                let (i, j) = (n / 3, n % 3);
                (if i == j { trace } else { 0.0 } - about(i, j)) as f32
            }),
        }
    }
}

impl Polyhedron {
    /// Builds the convex hull of `points`.
    ///
    /// It stops as soon as no point is more than `tolerance` outside, or when it has `most`
    /// vertices. All vertices are points of the input, so the solid never gets larger than the
    /// exact hull. Returns `None` if the points are all (almost) in one plane.
    #[must_use]
    pub fn from_points(points: &[[f32; 3]], tolerance: f32, most: usize) -> Option<Self> {
        let hull = Quickhull::run(points, f64::from(tolerance), most.max(4))?;
        Some(hull.into_solid(points))
    }

    /// A box around the origin with the given half-extents.
    #[must_use]
    pub fn cuboid(half: [f32; 3]) -> Self {
        let vertices = (0..8)
            .map(|i| std::array::from_fn(|k| if i >> k & 1 == 1 { half[k] } else { -half[k] }))
            .collect();
        let mut solid = Self {
            vertices,
            planes: Vec::with_capacity(6),
            corners: Vec::with_capacity(24),
            ends: Vec::with_capacity(6),
        };
        for k in 0..3 {
            // Bits of the two other axes, so that u × v points along +k.
            let (u, v) = (1 << ((k + 1) % 3), 1 << ((k + 2) % 3));
            for (sign, base, ring) in [(1.0, 1 << k, [0, u, u | v, v]), (-1.0, 0, [0, v, u | v, u])]
            {
                let mut normal = [0.0; 3];
                normal[k] = sign;
                solid.push_face(HalfSpace::new(normal, half[k]), ring.map(|r| base | r));
            }
        }
        solid
    }

    fn push_face(&mut self, plane: HalfSpace, corners: impl IntoIterator<Item = u32>) {
        self.planes.push(plane);
        self.corners.extend(corners);
        self.ends.push(self.corners.len() as u32);
    }

    /// The corners of the solid.
    #[must_use]
    pub fn vertices(&self) -> &[[f32; 3]] {
        &self.vertices
    }

    /// All faces.
    pub fn faces(&self) -> impl ExactSizeIterator<Item = Face<'_>> {
        (0..self.planes.len()).map(|i| self.face(i))
    }

    fn face(&self, i: usize) -> Face<'_> {
        let start = if i == 0 { 0 } else { self.ends[i - 1] };
        Face {
            plane: self.planes[i],
            corners: &self.corners[start as usize..self.ends[i] as usize],
        }
    }

    /// Distance of the farthest vertex from the origin.
    #[must_use]
    pub fn radius(&self) -> f32 {
        self.vertices.iter().map(|v| len(*v)).fold(0.0, f32::max)
    }

    /// Volume, center of mass and inertia.
    #[must_use]
    pub fn mass_properties(&self) -> MassProperties {
        let at = |v: u32| self.vertices[v as usize];
        MassProperties::of_triangles(self.faces().flat_map(|f| {
            let c = f.corners;
            (1..c.len() - 1).map(move |k| [at(c[0]), at(c[k]), at(c[k + 1])])
        }))
    }

    /// Farthest vertex along `dir`.
    fn farthest(&self, dir: V3) -> V3 {
        let mut best = (f32::NEG_INFINITY, [0.0; 3]);
        for &v in &self.vertices {
            let d = dot(v, dir);
            if d > best.0 {
                best = (d, v);
            }
        }
        best.1
    }
}

/// A [`Polyhedron`] at a place in the world. Copies share the solid itself.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedPolyhedron {
    /// The solid in its own coordinates.
    pub solid: Arc<Polyhedron>,
    /// Where its origin is.
    pub center: [f32; 3],
    /// Rotation matrix, column by column.
    pub rotation: [f32; 9],
}

impl PlacedPolyhedron {
    /// Places a solid with a rotation quaternion `[w, x, y, z]`.
    #[must_use]
    pub fn new(solid: Arc<Polyhedron>, center: [f32; 3], q: [f32; 4]) -> Self {
        Self {
            solid,
            center,
            rotation: Obb::from_quat(center, [0.0; 3], q).rotation,
        }
    }

    /// The same shape as a box.
    #[must_use]
    pub fn from_obb(b: &Obb) -> Self {
        Self {
            solid: Arc::new(Polyhedron::cuboid(b.half_extents)),
            center: b.center,
            rotation: b.rotation,
        }
    }

    fn turn(&self, v: V3) -> V3 {
        let [x, y, z] = [0, 1, 2].map(|i| scale(col(&self.rotation, i), v[i]));
        add(add(x, y), z)
    }

    fn turn_back(&self, v: V3) -> V3 {
        std::array::from_fn(|i| dot(col(&self.rotation, i), v))
    }

    /// Transforms a point of the solid into the world.
    #[must_use]
    pub fn to_world(&self, p: [f32; 3]) -> [f32; 3] {
        add(self.center, self.turn(p))
    }

    /// Transforms a point of the world into the coordinates of the solid.
    #[must_use]
    pub fn to_local(&self, p: [f32; 3]) -> [f32; 3] {
        self.turn_back(sub(p, self.center))
    }

    fn plane(&self, i: usize) -> HalfSpace {
        let local = self.solid.planes[i];
        let normal = self.turn(local.normal);
        HalfSpace::new(normal, local.offset + dot(normal, self.center))
    }

    /// Smallest axis-aligned box around the solid.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let mut b = Aabb::new([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in &self.solid.vertices {
            let p = self.to_world(*v);
            for (k, p) in p.into_iter().enumerate() {
                b.min[k] = b.min[k].min(p);
                b.max[k] = b.max[k].max(p);
            }
        }
        b
    }

    /// Distance from `p` to the surface, negative inside, and the outward normal there.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        let local = self.to_local(p);
        let (face, depth) = deepest_plane(&self.solid.planes, |n| dot(n, local));
        let normal = self.turn(self.solid.planes[face].normal);
        if depth <= 0.0 {
            return (depth, normal);
        }
        let near = gjk_distance(self, &Sphere::new(p, 0.0));
        let away = normalize_or(sub(p, near.on_a), normal);
        (near.distance, away)
    }

    /// Distance along `dir` at which a ray enters the solid.
    #[must_use]
    pub fn ray_intersect(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Option<f32> {
        let (origin, dir) = (self.to_local(*origin), self.turn_back(*dir));
        let (mut enter, mut leave) = (0.0_f32, f32::INFINITY);
        for plane in &self.solid.planes {
            let gap = plane.signed_distance(origin);
            let speed = dot(plane.normal, dir);
            if speed == 0.0 {
                if gap > 0.0 {
                    return None;
                }
            } else if speed < 0.0 {
                enter = enter.max(-gap / speed);
            } else {
                leave = leave.min(-gap / speed);
            }
        }
        (enter <= leave).then_some(enter)
    }
}

impl Support for PlacedPolyhedron {
    fn support(&self, dir: V3) -> V3 {
        self.to_world(self.solid.farthest(self.turn_back(dir)))
    }
}

/// The plane that is farthest from something behind it. `lowest` gives the lowest point of that
/// thing along a normal.
fn deepest_plane(planes: &[HalfSpace], lowest: impl Fn(V3) -> f32) -> (usize, f32) {
    let mut best = (0, f32::NEG_INFINITY);
    for (i, plane) in planes.iter().enumerate() {
        let gap = lowest(plane.normal) - plane.offset;
        if gap > best.1 {
            best = (i, gap);
        }
    }
    best
}

/// Contact between two solids with up to four points, or `None` if they are over `margin` apart.
///
/// The normal points from A toward B.
///
/// # Examples
///
/// ```
/// use collision::{polyhedron_polyhedron, PlacedPolyhedron, Polyhedron};
/// use std::sync::Arc;
/// let cube = Arc::new(Polyhedron::cuboid([0.5; 3]));
/// let none = [1.0, 0.0, 0.0, 0.0];
/// let below = PlacedPolyhedron::new(cube.clone(), [0.0; 3], none);
/// let above = PlacedPolyhedron::new(cube, [0.2, 0.99, 0.0], none);
/// let m = polyhedron_polyhedron(&below, &above, 0.0).unwrap();
/// assert_eq!(m.points().len(), 4);
/// assert!((m.depth() - 0.01).abs() < 1e-5);
/// ```
#[must_use]
pub fn polyhedron_polyhedron(
    a: &PlacedPolyhedron,
    b: &PlacedPolyhedron,
    margin: f32,
) -> Option<Manifold> {
    let gap = |own: &PlacedPolyhedron, other: &PlacedPolyhedron| {
        deepest_plane(&own.solid.planes, |n| {
            let world = own.turn(n);
            let p = other.support(neg(world));
            dot(n, own.to_local(p))
        })
    };
    let face_a = gap(a, b);
    if face_a.1 > margin {
        return None;
    }
    let face_b = gap(b, a);
    if face_b.1 > margin {
        return None;
    }
    // Near-ties would flip between frames and make a pile jitter, so face A wins them.
    let slop = 5e-3 * a.solid.radius().min(b.solid.radius());
    let use_b = face_b.1 > face_a.1 + slop;
    let best = if use_b { face_b.1 } else { face_a.1 };
    let single = convex_contact(a, b, margin);
    if let Some(single) = single {
        // Its separation is exact, so it is larger where an edge or a corner is closest.
        if -single.depth() > best + slop {
            return Some(single);
        }
    }
    let patch = if use_b {
        clip_faces(b, face_b.0, a, margin).map(Manifold::flipped)
    } else {
        clip_faces(a, face_a.0, b, margin)
    };
    patch.or(single)
}

/// Clips the face of `other` that looks at face `i` of `own` against that face.
fn clip_faces(
    own: &PlacedPolyhedron,
    i: usize,
    other: &PlacedPolyhedron,
    margin: f32,
) -> Option<Manifold> {
    let plane = own.plane(i);
    let looking = other.turn_back(plane.normal);
    let facing = |p: &HalfSpace| dot(p.normal, looking);
    let planes = &other.solid.planes;
    let incident = (0..planes.len())
        .min_by(|&i, &j| facing(&planes[i]).total_cmp(&facing(&planes[j])))
        .expect("a solid has faces");
    let world = |s: &PlacedPolyhedron, v: u32| s.to_world(s.solid.vertices[v as usize]);
    let mut polygon: Vec<V3> = other
        .solid
        .face(incident)
        .corners
        .iter()
        .map(|&v| world(other, v))
        .collect();
    clip_to_face(own, i, plane.normal, &mut polygon);
    let hits: Vec<(V3, f32)> = polygon
        .into_iter()
        .map(|p| (p, plane.signed_distance(p)))
        .filter(|(_, gap)| *gap <= margin)
        // The point on the face itself.
        .map(|(p, gap)| (mul_add(p, plane.normal, -gap), gap))
        .collect();
    Manifold::reduce(plane.normal, &hits)
}

/// Cuts off everything beyond the sides of a face (Sutherland–Hodgman).
fn clip_to_face(own: &PlacedPolyhedron, face: usize, normal: V3, polygon: &mut Vec<V3>) {
    let corners = own.solid.face(face).corners;
    let at = |k: usize| own.to_world(own.solid.vertices[corners[k % corners.len()] as usize]);
    let mut out = Vec::with_capacity(polygon.len() + corners.len());
    for k in 0..corners.len() {
        let (from, to) = (at(k), at(k + 1));
        let outward = cross(sub(to, from), normal);
        let beyond = |p: V3| dot(sub(p, from), outward);
        out.clear();
        for i in 0..polygon.len() {
            let (p, q) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            let (dp, dq) = (beyond(p), beyond(q));
            if dp <= 0.0 {
                out.push(p);
            }
            if dp * dq < 0.0 {
                out.push(mul_add(p, sub(q, p), dp / (dp - dq)));
            }
        }
        std::mem::swap(polygon, &mut out);
    }
}

/// Contact between a ball and a solid.
#[must_use]
pub fn sphere_polyhedron(a: &Sphere, b: &PlacedPolyhedron, margin: f32) -> Option<Manifold> {
    convex_contact(a, b, margin)
}

/// Contact between a capsule and a solid: two points where the capsule lies on a face.
#[must_use]
pub fn capsule_polyhedron(a: &Capsule, b: &PlacedPolyhedron, margin: f32) -> Option<Manifold> {
    let single = convex_contact(a, b, margin)?;
    let toward_a = neg(single.normal);
    let axis = normalize_or(sub(a.b, a.a), toward_a);
    let local = b.turn_back(toward_a);
    let face = (0..b.solid.planes.len()).find(|&i| dot(b.solid.planes[i].normal, local) > 0.999);
    let (Some(face), true) = (face, dot(axis, toward_a).abs() < 0.1) else {
        return Some(single);
    };
    let plane = b.plane(face);
    let mut ends = vec![a.a, a.b];
    clip_to_face(b, face, plane.normal, &mut ends);
    // A line clipped like a polygon goes there and back, so keep only its two ends.
    ends.sort_by(|p, q| dot(*p, axis).total_cmp(&dot(*q, axis)));
    if ends.len() > 2 {
        ends = vec![ends[0], ends[ends.len() - 1]];
    }
    let normal = neg(plane.normal);
    let hits: Vec<(V3, f32)> = ends
        .into_iter()
        .map(|p| {
            (
                mul_add(p, normal, a.radius),
                plane.signed_distance(p) - a.radius,
            )
        })
        .filter(|(_, gap)| *gap <= margin)
        .collect();
    if hits.len() < 2 {
        return Some(single);
    }
    Manifold::reduce(normal, &hits)
}

/// Contact between a solid and everything behind a plane.
#[must_use]
pub fn polyhedron_half_space(a: &PlacedPolyhedron, b: &HalfSpace, margin: f32) -> Option<Manifold> {
    let hits: Vec<(V3, f32)> = a
        .solid
        .vertices
        .iter()
        .map(|v| a.to_world(*v))
        .map(|p| (p, b.signed_distance(p)))
        .filter(|(_, gap)| *gap <= margin)
        .collect();
    Manifold::reduce(neg(b.normal), &hits)
}

fn minus(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross64(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot64(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A triangle of the growing hull.
struct Side {
    corners: [usize; 3],
    normal: P3,
    offset: f64,
    /// Points outside of this triangle, and how far.
    outside: Vec<(usize, f64)>,
    alive: bool,
}

struct Quickhull {
    at: Vec<P3>,
    sides: Vec<Side>,
    /// The triangle to the left of each directed edge.
    beside: HashMap<[usize; 2], usize>,
    /// Points closer than this to a plane count as in it.
    flat: f64,
    tolerance: f64,
}

impl Quickhull {
    fn run(points: &[V3], tolerance: f64, most: usize) -> Option<Self> {
        let at: Vec<P3> = points.iter().map(|p| p.map(f64::from)).collect();
        let farthest = |score: &dyn Fn(P3) -> f64| {
            (0..at.len()).max_by(|&i, &j| score(at[i]).total_cmp(&score(at[j])))
        };
        // The first tetrahedron: a long line, the point farthest from it, and from that plane.
        let start = *at.first()?;
        let a = farthest(&|p| dot64(minus(p, start), minus(p, start)))?;
        let b = farthest(&|p| dot64(minus(p, at[a]), minus(p, at[a])))?;
        let along = minus(at[b], at[a]);
        let size = dot64(along, along).sqrt();
        let from_line = |p: P3| {
            let c = cross64(along, minus(p, at[a]));
            dot64(c, c)
        };
        let c = farthest(&from_line)?;
        let flat = 1e-6 * size;
        if from_line(at[c]).sqrt() <= 10.0 * flat * size || size <= 0.0 {
            return None;
        }
        let normal = cross64(along, minus(at[c], at[a]));
        let height = |p: P3| dot64(normal, minus(p, at[a]));
        let d = farthest(&|p| height(p).abs())?;
        if height(at[d]).abs() <= 10.0 * flat * dot64(normal, normal).sqrt() {
            return None;
        }
        let (b, c) = if height(at[d]) > 0.0 { (c, b) } else { (b, c) };

        let mut hull = Self {
            at,
            sides: Vec::new(),
            beside: HashMap::new(),
            flat,
            tolerance: tolerance.max(10.0 * flat),
        };
        let mut all: Vec<usize> = (0..hull.at.len()).collect();
        let first = [[a, b, c], [a, d, b], [b, d, c], [c, d, a]].map(|t| hull.add_side(t));
        hull.hand_out(&mut all, &first);
        let mut used = 4;
        while used < most && hull.add_farthest() {
            used += 1;
        }
        Some(hull)
    }

    fn add_side(&mut self, corners: [usize; 3]) -> usize {
        let [a, b, c] = corners.map(|i| self.at[i]);
        let n = cross64(minus(b, a), minus(c, a));
        let normal = n.map(|v| v / dot64(n, n).sqrt().max(1e-300));
        let id = self.sides.len();
        for k in 0..3 {
            self.beside.insert([corners[k], corners[(k + 1) % 3]], id);
        }
        self.sides.push(Side {
            corners,
            normal,
            offset: dot64(normal, a),
            outside: Vec::new(),
            alive: true,
        });
        id
    }

    fn above(&self, side: usize, point: usize) -> f64 {
        let s = &self.sides[side];
        dot64(s.normal, self.at[point]) - s.offset
    }

    /// Gives each point to the side that it is farthest outside of. The others are inside.
    fn hand_out(&mut self, points: &mut Vec<usize>, sides: &[usize]) {
        for p in points.drain(..) {
            let best = sides
                .iter()
                .map(|&s| (s, self.above(s, p)))
                .max_by(|x, y| x.1.total_cmp(&y.1));
            if let Some((s, gap)) = best.filter(|(_, gap)| *gap > self.flat) {
                self.sides[s].outside.push((p, gap));
            }
        }
    }

    /// Adds the point that is farthest outside. `false` if all of them are close enough.
    fn add_farthest(&mut self) -> bool {
        let candidates = self.sides.iter().enumerate().filter(|(_, s)| s.alive);
        let Some((start, (point, gap))) = candidates
            .flat_map(|(i, s)| s.outside.iter().map(move |o| (i, *o)))
            .max_by(|x, y| x.1 .1.total_cmp(&y.1 .1))
        else {
            return false;
        };
        if gap <= self.tolerance {
            return false;
        }
        // Everything that the point can see goes away. Sides in one plane with it do as well,
        // because a new side next to them could have no area.
        self.sides[start].alive = false;
        let (mut open, mut seen) = (vec![start], vec![start]);
        let mut rim = Vec::new();
        while let Some(s) = open.pop() {
            let corners = self.sides[s].corners;
            for k in 0..3 {
                let (p, q) = (corners[k], corners[(k + 1) % 3]);
                let next = self.beside[&[q, p]];
                if !self.sides[next].alive {
                    continue;
                }
                if self.above(next, point) > -self.flat {
                    self.sides[next].alive = false;
                    open.push(next);
                    seen.push(next);
                } else {
                    rim.push([p, q]);
                }
            }
        }
        // A side that was seen later is no rim any more.
        rim.retain(|[p, q]| self.sides[self.beside[&[*q, *p]]].alive);
        let mut points: Vec<usize> = seen
            .iter()
            .flat_map(|&s| std::mem::take(&mut self.sides[s].outside))
            .map(|(p, _)| p)
            .filter(|&p| p != point)
            .collect();
        let new: Vec<usize> = rim
            .into_iter()
            .map(|[p, q]| self.add_side([p, q, point]))
            .collect();
        self.hand_out(&mut points, &new);
        true
    }

    /// Joins triangles in one plane to faces, and keeps only the corners in use.
    fn into_solid(self, points: &[V3]) -> Polyhedron {
        let mut alive: Vec<usize> = (0..self.sides.len())
            .filter(|&s| self.sides[s].alive)
            .collect();
        let area = |s: usize| {
            let [a, b, c] = self.sides[s].corners.map(|i| self.at[i]);
            let n = cross64(minus(b, a), minus(c, a));
            dot64(n, n)
        };
        alive.sort_by(|&s, &t| area(t).total_cmp(&area(s)));
        let mut face_of: HashMap<usize, usize> = HashMap::new();
        let mut faces: Vec<Vec<usize>> = Vec::new();
        // Largest first, because its plane is the most exact one.
        for &seed in &alive {
            if face_of.contains_key(&seed) {
                continue;
            }
            let id = faces.len();
            face_of.insert(seed, id);
            let mut group = vec![seed];
            let mut next = 0;
            while next < group.len() {
                let corners = self.sides[group[next]].corners;
                next += 1;
                for k in 0..3 {
                    let other = self.beside[&[corners[(k + 1) % 3], corners[k]]];
                    let same = dot64(self.sides[other].normal, self.sides[seed].normal) > 0.99
                        && self.sides[other]
                            .corners
                            .iter()
                            .all(|&p| self.above(seed, p).abs() <= 0.5 * self.tolerance);
                    if same && !face_of.contains_key(&other) {
                        face_of.insert(other, id);
                        group.push(other);
                    }
                }
            }
            faces.push(group);
        }

        let mut solid = Polyhedron {
            vertices: Vec::new(),
            planes: Vec::with_capacity(faces.len()),
            corners: Vec::new(),
            ends: Vec::with_capacity(faces.len()),
        };
        let mut new_index: HashMap<usize, u32> = HashMap::new();
        for s in &alive {
            for p in self.sides[*s].corners {
                new_index.entry(p).or_insert_with(|| {
                    solid.vertices.push(points[p]);
                    solid.vertices.len() as u32 - 1
                });
            }
        }
        for (id, group) in faces.iter().enumerate() {
            // Sides without a partner in the same face lead around it.
            let mut after: HashMap<usize, usize> = HashMap::new();
            let mut count = 0;
            for &s in group {
                let corners = self.sides[s].corners;
                for k in 0..3 {
                    let (p, q) = (corners[k], corners[(k + 1) % 3]);
                    if face_of[&self.beside[&[q, p]]] != id {
                        after.insert(p, q);
                        count += 1;
                    }
                }
            }
            let start = self.sides[group[0]].corners;
            let first = *start
                .iter()
                .find(|p| after.contains_key(p))
                .unwrap_or(&start[0]);
            let mut ring = vec![first];
            while let Some(&next) = after.get(&ring[ring.len() - 1]) {
                if next == first || ring.len() > count {
                    break;
                }
                ring.push(next);
            }
            if ring.len() == count {
                solid.push_outer_face(
                    self.sides[group[0]].normal,
                    ring.iter().map(|p| new_index[p]),
                );
            } else {
                // Not a simple ring, so keep the triangles.
                for &s in group {
                    let side = &self.sides[s];
                    solid.push_outer_face(side.normal, side.corners.iter().map(|p| new_index[p]));
                }
            }
        }
        solid
    }
}

impl Polyhedron {
    /// Adds a face whose plane has the whole solid behind it.
    fn push_outer_face(&mut self, normal: P3, corners: impl Iterator<Item = u32>) {
        let normal = normal.map(|v| v as f32);
        let offset = dot(normal, self.farthest(normal));
        self.push_face(HalfSpace::new(normal, offset), corners);
    }
}
