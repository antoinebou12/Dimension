//! Surfaces and tetrahedra that documents share.

use crate::viewport::math::{Vec3, add, cross, dot, scale, sub, unit};
use collision::{Aabb, BvhTree, ray_triangle};
use geometry::TriMesh;
use parse::json::{FromJson, JsonError, ToJson, Value};
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

pub type Uvs = [[f32; 2]; 3];

/// A closed or open surface. Points are shared by all triangles around them, and what differs
/// from triangle to triangle is stored per corner.
#[derive(Clone, Debug, Default, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Surface {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// One per triangle, or none at all.
    #[json(skip_if = Vec::is_empty)]
    pub uvs: Vec<Uvs>,
    /// One per triangle, or none at all. Then the angle between faces decides.
    #[json(skip_if = Vec::is_empty)]
    pub normals: Vec<[Vec3; 3]>,
    /// Color of the corners of each triangle, on top of that of the material, or empty.
    #[json(skip_if = Vec::is_empty)]
    pub tones: Vec<[Vec3; 3]>,
    /// Marks the faces that a cut made, or empty.
    #[json(skip_if = Vec::is_empty)]
    pub cut: Vec<bool>,
    /// Corners of the convex parts that the shape collides as. Empty for its convex hull.
    #[json(skip_if = Vec::is_empty)]
    pub parts: Vec<Vec<Vec3>>,
}

impl Surface {
    pub fn from_mesh(mesh: &TriMesh) -> Self {
        Self {
            points: mesh.positions.clone(),
            triangles: mesh.indices.clone(),
            ..Self::default()
        }
    }

    pub fn to_mesh(&self) -> TriMesh {
        TriMesh {
            positions: self.points.clone(),
            indices: self.triangles.clone(),
            normals: None,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let count = self.points.len();
        if self.triangles.is_empty() {
            return Err("The mesh has no triangles".into());
        }
        if !self
            .points
            .iter()
            .flatten()
            .all(|v| v.is_finite() && v.abs() < 1e7)
        {
            return Err("The mesh has a point without a place".into());
        }
        if let Some(t) = self
            .triangles
            .iter()
            .find(|t| t.iter().any(|i| *i as usize >= count))
        {
            return Err(format!(
                "A triangle of the mesh uses {t:?}, but it has {count} points"
            ));
        }
        let fits = |n: usize| n == 0 || n == self.triangles.len();
        let counts = [
            self.uvs.len(),
            self.normals.len(),
            self.cut.len(),
            self.tones.len(),
        ];
        if !counts.into_iter().all(fits) {
            return Err("The mesh has a value for some triangles only".into());
        }
        let finite = self.uvs.iter().flatten().flatten().all(|v| v.is_finite())
            && self
                .normals
                .iter()
                .flatten()
                .flatten()
                .all(|v| v.is_finite())
            && self.parts.iter().flatten().flatten().all(|v| v.is_finite());
        finite
            .then_some(())
            .ok_or_else(|| "The mesh has a value that is no number".into())
    }

    pub fn corners(&self, triangle: usize) -> [Vec3; 3] {
        self.triangles[triangle].map(|i| self.points[i as usize])
    }

    /// Joins points at the same place, and drops triangles without an area.
    pub fn weld(&mut self, distance: f32) {
        let step = distance.max(1e-7);
        let mut first: HashMap<[i64; 3], u32> = HashMap::with_capacity(self.points.len());
        let mut points = Vec::with_capacity(self.points.len());
        let number: Vec<u32> = self
            .points
            .iter()
            .map(|p| {
                let cell = p.map(|v| (f64::from(v) / f64::from(step)).round() as i64);
                *first.entry(cell).or_insert_with(|| {
                    points.push(*p);
                    points.len() as u32 - 1
                })
            })
            .collect();
        self.points = points;
        self.tones.clear();
        for t in &mut self.triangles {
            *t = t.map(|i| number[i as usize]);
        }
        let flat = |[a, b, c]: &[u32; 3]| a == b || b == c || c == a;
        if self.triangles.iter().any(flat) {
            let keep: Vec<bool> = self.triangles.iter().map(|t| !flat(t)).collect();
            retain(&mut self.triangles, &keep);
            retain(&mut self.uvs, &keep);
            retain(&mut self.normals, &keep);
            retain(&mut self.cut, &keep);
        }
    }

    /// Turns the mesh inside out if its volume is negative.
    pub fn face_outward(&mut self) {
        if self.volume() < 0.0 {
            self.triangles.iter_mut().for_each(|t| t.swap(1, 2));
            self.uvs.iter_mut().for_each(|t| t.swap(1, 2));
            for normals in &mut self.normals {
                normals.swap(1, 2);
            }
        }
    }

    pub fn volume(&self) -> f32 {
        let origin = self.points.first().copied().unwrap_or_default();
        let part = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| sub(self.points[i as usize], origin));
            f64::from(dot(a, cross(b, c))) / 6.0
        };
        self.triangles.iter().map(part).sum::<f64>() as f32
    }

    pub fn map(&mut self, change: impl Fn(Vec3) -> Vec3) {
        self.points.iter_mut().for_each(|p| *p = change(*p));
        self.parts
            .iter_mut()
            .flatten()
            .for_each(|p| *p = change(*p));
    }

    pub fn stretch(&mut self, by: Vec3) {
        self.map(|p| [p[0] * by[0], p[1] * by[1], p[2] * by[2]]);
        for n in self.normals.iter_mut().flatten() {
            *n = unit([n[0] / by[0], n[1] / by[1], n[2] / by[2]]).unwrap_or(*n);
        }
    }

    /// Texture coordinates in meters from the side that each triangle faces, where there are none.
    pub fn fill_uvs(&mut self) {
        if self.uvs.len() == self.triangles.len() {
            return;
        }
        self.uvs = (0..self.triangles.len())
            .map(|t| box_uvs(self.corners(t)))
            .collect();
    }
}

pub fn retain<T>(list: &mut Vec<T>, keep: &[bool]) {
    if list.len() == keep.len() {
        let mut flags = keep.iter();
        list.retain(|_| flags.next() == Some(&true));
    }
}

/// Texture coordinates of a triangle in meters, seen along the axis that it faces most.
pub fn box_uvs(corners: [Vec3; 3]) -> Uvs {
    let [a, b, c] = corners;
    let n = cross(sub(b, a), sub(c, a));
    let size = n.map(f32::abs);
    corners.map(|[x, y, z]| {
        if size[1] >= size[0] && size[1] >= size[2] {
            [x, z * n[1].signum()]
        } else if size[0] >= size[2] {
            [-z * n[0].signum(), -y]
        } else {
            [x * n[2].signum(), -y]
        }
    })
}

/// A surface with what is only computed once. Clones share it.
#[derive(Clone, Debug)]
pub struct Shape(Arc<Form>);

#[derive(Debug)]
pub struct Form {
    pub surface: Surface,
    /// Equal surfaces have equal keys, in every run.
    pub key: u64,
    /// Smallest and largest corner.
    pub bounds: [Vec3; 2],
    tree: OnceLock<BvhTree<u32>>,
    closed: OnceLock<bool>,
}

impl Deref for Shape {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.0
    }
}

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Shape {
    pub fn new(surface: Surface) -> Self {
        let mut key = Key::new();
        surface.points.iter().flatten().for_each(|v| key.number(*v));
        surface
            .triangles
            .iter()
            .flatten()
            .for_each(|i| key.add(u64::from(*i)));
        surface
            .uvs
            .iter()
            .flatten()
            .flatten()
            .for_each(|v| key.number(*v));
        surface
            .normals
            .iter()
            .flatten()
            .flatten()
            .for_each(|v| key.number(*v));
        surface
            .tones
            .iter()
            .flatten()
            .flatten()
            .for_each(|v| key.number(*v));
        surface.cut.iter().for_each(|c| key.add(u64::from(*c)));
        surface
            .parts
            .iter()
            .flatten()
            .flatten()
            .for_each(|v| key.number(*v));
        Self(Arc::new(Form {
            key: key.done(),
            bounds: bounds_of(&surface.points),
            surface,
            tree: OnceLock::new(),
            closed: OnceLock::new(),
        }))
    }
}

impl Form {
    pub fn is_closed(&self) -> bool {
        *self.closed.get_or_init(|| {
            let mut edges: HashMap<[u32; 2], i32> =
                HashMap::with_capacity(self.surface.triangles.len() * 2);
            for [a, b, c] in &self.surface.triangles {
                for [p, q] in [[a, b], [b, c], [c, a]] {
                    *edges.entry([*p.min(q), *p.max(q)]).or_default() += if p < q { 1 } else { -1 };
                }
            }
            edges.values().all(|n| *n == 0)
        })
    }

    pub fn tree(&self) -> &BvhTree<u32> {
        self.tree.get_or_init(|| {
            let boxes: Vec<(u32, Aabb)> = (0..self.surface.triangles.len())
                .map(|t| {
                    let [min, max] = bounds_of(&self.surface.corners(t));
                    (t as u32, Aabb::new(min, max))
                })
                .collect();
            BvhTree::build(&boxes)
        })
    }

    /// Distance and triangle of the first hit. `direction` need not be a unit vector.
    pub fn ray(&self, origin: Vec3, direction: Vec3) -> Option<(f32, u32)> {
        let hit = |t: u32| {
            let [a, b, c] = self.surface.corners(t as usize);
            ray_triangle(&origin, &direction, &a, &b, &c)
        };
        let found = self
            .tree()
            .closest_hit(&origin, &direction, f32::INFINITY, hit)?;
        Some((found.1, found.0))
    }

    /// The nearest triangle to a point within `reach`, with the shares of its corners.
    pub fn nearest(&self, p: Vec3, reach: f32) -> Option<(u32, Vec3)> {
        let mut best: Option<(f32, u32, Vec3)> = None;
        let around = Aabb::new(p.map(|v| v - reach), p.map(|v| v + reach));
        self.tree().for_each_overlap(&around, |t| {
            let (distance, shares) = closest(p, self.surface.corners(t as usize));
            if distance <= reach && best.is_none_or(|b| distance < b.0) {
                best = Some((distance, t, shares));
            }
        });
        best.map(|(_, t, shares)| (t, shares))
    }
}

/// Distance from a point to a triangle, and the shares of the corners at the nearest place.
pub fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> (f32, Vec3) {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    let (va, vb, vc) = (d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2);
    let shares = if d1 <= 0.0 && d2 <= 0.0 {
        [1.0, 0.0, 0.0]
    } else if d3 >= 0.0 && d4 <= d3 {
        [0.0, 1.0, 0.0]
    } else if d6 >= 0.0 && d5 <= d6 {
        [0.0, 0.0, 1.0]
    } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        [1.0 - t, t, 0.0]
    } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        [1.0 - t, 0.0, t]
    } else if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        [0.0, 1.0 - t, t]
    } else {
        let sum = va + vb + vc;
        if sum.abs() < 1e-20 {
            [1.0, 0.0, 0.0]
        } else {
            [va / sum, vb / sum, vc / sum]
        }
    };
    let at = blend([a, b, c], shares);
    let way = sub(p, at);
    (dot(way, way).sqrt(), shares)
}

pub fn blend(corners: [Vec3; 3], shares: Vec3) -> Vec3 {
    let [a, b, c] = corners;
    add(
        add(scale(a, shares[0]), scale(b, shares[1])),
        scale(c, shares[2]),
    )
}

pub fn blend_uv(uvs: Uvs, shares: Vec3) -> [f32; 2] {
    [0, 1].map(|k| uvs[0][k] * shares[0] + uvs[1][k] * shares[1] + uvs[2][k] * shares[2])
}

pub fn bounds_of(points: &[Vec3]) -> [Vec3; 2] {
    let Some(first) = points.first() else {
        return [[0.0; 3]; 2];
    };
    points.iter().fold([*first; 2], |[low, high], p| {
        [
            [0, 1, 2].map(|k| low[k].min(p[k])),
            [0, 1, 2].map(|k| high[k].max(p[k])),
        ]
    })
}

impl ToJson for Shape {
    fn to_json(&self) -> Value {
        self.surface.to_json()
    }
}

impl FromJson for Shape {
    fn from_json(value: Value) -> Result<Self, JsonError> {
        let surface = Surface::from_json(value)?;
        surface.check().map_err(JsonError::new)?;
        Ok(Self::new(surface))
    }
}

/// The inside of a soft body at rest, in the coordinates of its object.
#[derive(Clone, Debug)]
pub struct Tets(Arc<TetForm>);

#[derive(Debug)]
pub struct TetForm {
    pub data: TetData,
    pub key: u64,
}

#[derive(Clone, Debug, Default, ToJson, FromJson)]
#[json(default)]
pub struct TetData {
    pub points: Vec<Vec3>,
    pub tets: Vec<[u32; 4]>,
    /// Points that stay where they are, after a cut.
    #[json(skip_if = Vec::is_empty)]
    pub held: Vec<u32>,
    /// Radius of the balls around the points, after a cut. 0 to choose it.
    #[json(skip_if = is_zero)]
    pub radius: f32,
    #[json(skip_if = Vec::is_empty)]
    pub cut_faces: Vec<[u32; 3]>,
    /// The two sides of each cut that ends inside.
    #[json(skip_if = Vec::is_empty)]
    pub wounds: Vec<[Vec<[u32; 3]>; 2]>,
}

impl Deref for Tets {
    type Target = TetForm;
    fn deref(&self) -> &TetForm {
        &self.0
    }
}

impl PartialEq for Tets {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Tets {
    pub fn new(data: TetData) -> Self {
        let mut key = Key::new();
        data.points.iter().flatten().for_each(|v| key.number(*v));
        data.tets
            .iter()
            .flatten()
            .for_each(|i| key.add(u64::from(*i)));
        data.held.iter().for_each(|i| key.add(u64::from(*i)));
        data.cut_faces
            .iter()
            .flatten()
            .for_each(|i| key.add(u64::from(*i)));
        data.wounds
            .iter()
            .flatten()
            .flatten()
            .flatten()
            .for_each(|i| key.add(u64::from(*i)));
        Self(Arc::new(TetForm {
            data,
            key: key.done(),
        }))
    }
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl TetData {
    /// Leaves out the points that no tetrahedron uses. Only for a body without cuts.
    pub fn drop_unused(&mut self) {
        let mut numbers = vec![u32::MAX; self.points.len()];
        let mut points = Vec::with_capacity(self.points.len());
        for i in self.tets.iter_mut().flatten() {
            let number = &mut numbers[*i as usize];
            if *number == u32::MAX {
                *number = points.len() as u32;
                points.push(self.points[*i as usize]);
            }
            *i = *number;
        }
        self.points = points;
    }

    /// Points on the outside, in rising order.
    pub fn outer_points(&self) -> Vec<u32> {
        let mut faces: HashMap<[u32; 3], u32> = HashMap::new();
        for t in &self.tets {
            for skip in 0..4 {
                let mut face = [1, 2, 3].map(|k| t[(skip + k) % 4]);
                face.sort_unstable();
                *faces.entry(face).or_default() += 1;
            }
        }
        let single = faces.iter().filter(|(_, n)| **n == 1);
        let mut points: Vec<u32> = single.flat_map(|(face, _)| *face).collect();
        points.sort_unstable();
        points.dedup();
        points
    }

    pub fn check(&self) -> Result<(), String> {
        let count = self.points.len() as u32;
        let good = |i: &u32| *i < count;
        if self.tets.is_empty() || !self.points.iter().flatten().all(|v| v.is_finite()) {
            return Err("The soft body has no inside".into());
        }
        let faces = self
            .cut_faces
            .iter()
            .chain(self.wounds.iter().flatten().flatten());
        let points = self
            .tets
            .iter()
            .flatten()
            .chain(faces.flatten())
            .chain(&self.held);
        if !points.into_iter().all(good) {
            return Err(format!(
                "A tetrahedron uses a point past the {count} that there are"
            ));
        }
        if !(0.0..=100.0).contains(&self.radius) {
            return Err(format!(
                "The points of a soft body have a radius of {}",
                self.radius
            ));
        }
        Ok(())
    }
}

impl ToJson for Tets {
    fn to_json(&self) -> Value {
        self.data.to_json()
    }
}

impl FromJson for Tets {
    fn from_json(value: Value) -> Result<Self, JsonError> {
        let data = TetData::from_json(value)?;
        data.check().map_err(JsonError::new)?;
        Ok(Self::new(data))
    }
}

impl std::fmt::Write for Key {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        text.bytes().for_each(|b| self.add(u64::from(b)));
        Ok(())
    }
}

/// A hash that is the same on every machine.
#[derive(Clone, Copy, Debug)]
pub struct Key(u64);

impl Key {
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub fn add(&mut self, value: u64) {
        let mixed = (self.0 ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = mixed ^ (mixed >> 29);
    }

    pub fn number(&mut self, value: f32) {
        // Both zeros are the same number.
        self.add(u64::from((value + 0.0).to_bits()));
    }

    pub fn text(&mut self, text: &str) {
        text.bytes().for_each(|b| self.add(u64::from(b)));
        self.add(256);
    }

    /// Everything that can be seen of a value in its `Debug` output.
    pub fn look(&mut self, value: &impl std::fmt::Debug) {
        let _ = std::fmt::write(self, format_args!("{value:?}"));
        self.add(256);
    }

    pub fn done(self) -> u64 {
        self.0.max(1)
    }
}
