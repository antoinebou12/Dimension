//! What takes time to compute and does not change: shapes, colliders, tetrahedra, vertices, maps.

use super::document::{Kind, Material, SkyPart, Uv};
use super::draw::Worn;
use super::liquid::Flowing;
use super::shape::{Form, Key, Shape, Surface, TetData, Tets, Uvs, blend, bounds_of};
use super::sky::Painted;
use super::{land, look, primitives};
use crate::space::Image;
use crate::viewport::math::{Quat, Vec3, add, cross, dot, mix, scale, sub, turn};
use geometry::decal::DecalMesh;
use geometry::{InsideTest, TetMesh};
use physics::{CollisionShape, Compound, RigidBody};
use render::studio::MeshData;
use std::collections::{BTreeSet, HashMap};
use std::f32::consts::PI;
use std::hash::Hash;
use std::sync::Arc;

/// Pixels along the side of a baked texture.
const TEXTURE: u32 = 512;
/// How many things of each kind stay.
const MOST: usize = 600;

#[derive(Default)]
pub struct Store {
    forms: HashMap<u64, Shape>,
    colliders: HashMap<u64, Option<Collider>>,
    insides: HashMap<u64, Result<Tets, String>>,
    looks: HashMap<u64, Look>,
    images: HashMap<u64, [Image; 3]>,
    pub decals: HashMap<u64, Option<Arc<MeshData>>>,
    pub soft_decals: HashMap<u64, Option<Arc<DecalMesh>>>,
    pub worn: HashMap<u32, Worn>,
    pub coil: Option<Arc<MeshData>>,
    /// What robots know of the walls around them.
    pub maps: HashMap<u64, Arc<MeshData>>,
    pub liquids: HashMap<u32, Flowing>,
    sky: Option<Painted>,
    /// Terrains are large, so only the last few stay.
    lands: Vec<(u64, Shape)>,
    /// Their heights before anybody dug in them.
    bare: Vec<(u64, Arc<Vec<f32>>)>,
}

/// Vertices to draw, and the texture coordinates of each triangle.
#[derive(Clone)]
pub struct Look {
    pub key: u64,
    form: u64,
    pub mesh: Arc<MeshData>,
    pub uvs: Arc<Vec<Uvs>>,
}

/// What a body collides as.
#[derive(Clone, Debug)]
pub struct Collider {
    shape: CollisionShape,
    pub volume: f32,
    /// Center of mass in the coordinates of the object.
    pub center: Vec3,
    /// For a density of 1 kg/m³.
    inv_inertia: [f32; 9],
    pub how: How,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Exact,
    Hull,
    Parts(usize),
    /// The hull of an open mesh, or a box around a flat one.
    Open,
}

pub fn limit<K: Eq + Hash + Copy, V>(map: &mut HashMap<K, V>) {
    if map.len() > MOST {
        map.clear();
    }
}

fn kind_key(kind: &Kind) -> u64 {
    let mut key = Key::new();
    key.look(kind);
    key.done()
}

fn sized_key(form: &Shape, size: Vec3) -> Key {
    let mut key = Key::new();
    key.add(form.key);
    size.iter().for_each(|v| key.number(*v));
    key
}

impl Store {
    /// The surface of a kind that has one of its own.
    pub fn form(&mut self, kind: &Kind) -> Option<Shape> {
        let key = kind_key(kind);
        if let Kind::Terrain { .. } = kind {
            return self.land(key, kind);
        }
        if let Some(form) = self.forms.get(&key) {
            return Some(form.clone());
        }
        let form = Shape::new(match kind {
            Kind::Ground { size } => ground(*size),
            _ => primitives::surface(kind)?,
        });
        limit(&mut self.forms);
        self.forms.insert(key, form.clone());
        Some(form)
    }

    fn land(&mut self, key: u64, kind: &Kind) -> Option<Shape> {
        const LAST: usize = 6;
        if let Some((_, form)) = self.lands.iter().find(|l| l.0 == key) {
            return Some(form.clone());
        }
        let noise = land::bare_key(kind);
        let known = self.bare.iter().find(|b| b.0 == noise);
        let bare = known.map_or_else(|| Arc::new(land::bare(kind)), |b| b.1.clone());
        self.bare.retain(|b| b.0 != noise);
        self.bare.push((noise, bare.clone()));
        if self.bare.len() > LAST {
            self.bare.remove(0);
        }
        let form = Shape::new(land::surface(kind, &bare)?);
        self.lands.push((key, form.clone()));
        if self.lands.len() > LAST {
            let old = self.lands.remove(0).1.key;
            self.looks.retain(|_, look| look.form != old);
        }
        Some(form)
    }

    pub fn collider(&mut self, kind: &Kind, form: &Shape, size: Vec3) -> Option<Collider> {
        let mut key = sized_key(form, size);
        key.text(kind.words()[0]);
        limit(&mut self.colliders);
        let make = || collider(kind, form, size);
        self.colliders
            .entry(key.done())
            .or_insert_with(make)
            .clone()
    }

    /// Fills a closed shape with tetrahedra, `detail` of them along its longest side.
    pub fn inside(&mut self, form: &Shape, size: Vec3, detail: u32) -> Result<Tets, String> {
        let mut key = sized_key(form, size);
        key.add(u64::from(detail));
        limit(&mut self.insides);
        let make = || fill(form, size, detail);
        self.insides.entry(key.done()).or_insert_with(make).clone()
    }

    pub fn look(&mut self, form: &Shape, uv: &Uv) -> Look {
        let key = look::look_key(form, uv);
        limit(&mut self.looks);
        let make = || {
            let uvs = look::uvs(&form.surface, uv);
            Look {
                key,
                form: form.key,
                mesh: Arc::new(look::build(&form.surface, uv, &uvs)),
                uvs: Arc::new(uvs),
            }
        };
        self.looks.entry(key).or_insert_with(make).clone()
    }

    /// Color, normals and roughness of a material that has a texture.
    pub fn images(&mut self, material: &Material) -> Option<[Image; 3]> {
        let recipe = material.texture.as_ref()?;
        let mut key = Key::new();
        key.look(recipe);
        let key = key.done();
        if self.images.len() > 40 {
            self.images.clear();
        }
        let make = || {
            let maps = recipe.bake(TEXTURE);
            let image = |part: u64, texture| Image {
                key: key ^ part,
                texture: Arc::new(texture),
            };
            [
                image(1, maps.base),
                image(2, maps.normal),
                image(3, maps.orm),
            ]
        };
        Some(self.images.entry(key).or_insert_with(make).clone())
    }

    pub fn sky(&mut self, part: &SkyPart) -> &Painted {
        if !self.sky.as_ref().is_some_and(|s| s.is_of(part)) {
            self.sky = None;
        }
        self.sky.get_or_insert_with(|| Painted::new(part))
    }

    pub fn polish_sky(&mut self, ms: f64) {
        if let Some(sky) = &mut self.sky {
            sky.polish(ms);
        }
    }
}

fn ground(size: f32) -> Surface {
    let h = 0.5 * size;
    let mut surface = Surface {
        points: vec![[-h, 0.0, h], [h, 0.0, h], [h, 0.0, -h], [-h, 0.0, -h]],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        ..Surface::default()
    };
    surface.fill_uvs();
    surface
}

fn exact(kind: &Kind, size: Vec3) -> Option<Collider> {
    let even = size[0] == size[1] && size[1] == size[2];
    let (shape, volume) = match *kind {
        Kind::Box { size: edges } => {
            let half_extents = [0, 1, 2].map(|k| 0.5 * edges[k] * size[k]);
            let [x, y, z] = half_extents;
            (CollisionShape::Box { half_extents }, 8.0 * x * y * z)
        }
        Kind::Sphere { radius } if even => {
            let radius = radius * size[0];
            (
                CollisionShape::Sphere { radius },
                4.0 / 3.0 * PI * radius.powi(3),
            )
        }
        Kind::Capsule { radius, height } if even => {
            let (radius, half_height) = (radius * size[0], 0.5 * height * size[0]);
            let volume = PI * radius * radius * (4.0 / 3.0 * radius + 2.0 * half_height);
            let shape = CollisionShape::Capsule {
                radius,
                half_height,
            };
            (shape, volume)
        }
        _ => return None,
    };
    Some(Collider {
        inv_inertia: RigidBody::new([0.0; 3], volume, shape.clone()).inv_inertia,
        shape,
        volume,
        center: [0.0; 3],
        how: How::Exact,
    })
}

fn collider(kind: &Kind, form: &Shape, size: Vec3) -> Option<Collider> {
    if let Some(found) = exact(kind, size) {
        return Some(found);
    }
    let of_body = |body: RigidBody, how| Collider {
        volume: 1.0 / body.inv_mass,
        center: body.x,
        inv_inertia: body.inv_inertia,
        shape: body.shape,
        how,
    };
    let stretch = |p: &Vec3| [p[0] * size[0], p[1] * size[1], p[2] * size[2]];
    let points: Vec<Vec3> = form.surface.points.iter().map(stretch).collect();
    let mesh = RigidBody::from_mesh(&points, &form.surface.triangles, 1.0);
    if let Some(mut body) = mesh.filter(|_| form.is_closed()) {
        let shift = |p: &Vec3| sub(stretch(p), body.x);
        let local = |part: &Vec<Vec3>| part.iter().map(shift).collect();
        let parts: Vec<Vec<Vec3>> = form.surface.parts.iter().map(local).collect();
        let mut how = How::Hull;
        if let Some(parts) = Compound::from_corners(&parts) {
            how = How::Parts(parts.parts.len());
            body.shape = CollisionShape::Compound(Arc::new(parts));
        }
        return Some(of_body(body, how));
    }

    // An open mesh has no volume, so it is as heavy as its hull. A flat one becomes a thin box.
    let (points, triangles) = hull(&points).unwrap_or_else(|| {
        let [low, high] = bounds_of(&points);
        let center = scale(add(low, high), 0.5);
        let mut slab = primitives::cuboid([0, 1, 2].map(|k| (high[k] - low[k]).max(0.01)));
        slab.map(|p| add(p, center));
        (slab.points, slab.triangles)
    });
    RigidBody::from_mesh(&points, &triangles, 1.0).map(|body| of_body(body, How::Open))
}

/// Convex hull as a mesh.
pub fn hull(points: &[Vec3]) -> Option<(Vec<Vec3>, Vec<[u32; 3]>)> {
    let solid = collision::Polyhedron::from_points(points, 0.0, 64)?;
    let mut triangles = Vec::new();
    for face in solid.faces() {
        let c = face.corners;
        triangles.extend((1..c.len() - 1).map(|k| [c[0], c[k], c[k + 1]]));
    }
    Some((solid.vertices().to_vec(), triangles))
}

impl Collider {
    /// A body whose object has this pose. No mass makes it one that nothing can move.
    pub fn body(&self, position: Vec3, q: Quat, mass: f32) -> RigidBody {
        let at = add(position, turn(q, self.center));
        let mut body = RigidBody::new(at, 0.0, self.shape.clone()).with_orientation(q);
        if mass > 0.0 {
            body.inv_mass = 1.0 / mass;
            body.inv_inertia = self.inv_inertia.map(|v| v * self.volume / mass);
        }
        body
    }
}

fn six_volumes(points: &[Vec3], tet: [u32; 4]) -> f32 {
    let [a, b, c, d] = tet.map(|i| points[i as usize]);
    dot(cross(sub(b, a), sub(c, a)), sub(d, a))
}

fn fill(form: &Shape, size: Vec3, detail: u32) -> Result<Tets, String> {
    if !form.is_closed() {
        return Err("The mesh is open, so it has no inside".into());
    }
    let mut surface = form.surface.clone();
    surface.stretch(size);
    let [low, high] = bounds_of(&surface.points);
    let extent = sub(high, low);
    let cell = extent.iter().fold(0.0_f32, |a, b| a.max(*b)) / detail.max(1) as f32;
    let counts = extent.map(|e| ((e / cell).round() as usize).max(1));
    let inside = InsideTest::new(&surface.to_mesh());
    // Thin parts can slip between the first cells.
    let filled = [1, 2, 3]
        .into_iter()
        .map(|finer| cubes(&inside, [low, extent], counts.map(|n| n * finer)))
        .find(|data| !data.tets.is_empty());
    let mut data = filled.ok_or("The shape is too thin for tetrahedra of this size")?;
    round_off(&mut data, &Shape::new(surface), cell);
    Ok(Tets::new(data))
}

/// Whole cubes of six tetrahedra, which end where the shape does along each axis. So the sides of a
/// block stay flat.
fn cubes(inside: &InsideTest, [low, extent]: [Vec3; 2], counts: [usize; 3]) -> TetData {
    let step = [0, 1, 2].map(|k| extent[k] / counts[k] as f32);
    let [x, y, z] = counts;
    let (corners, grid) = TetMesh::tetrahedralize_grid(x, y, z, 1.0, false);
    let place = |p: Vec3| [0, 1, 2].map(|k| low[k] + p[k] * step[k]);
    let mut numbers = vec![u32::MAX; corners.len()];
    let mut data = TetData::default();
    for (i, cube) in grid.tets.chunks(6).enumerate() {
        let cell = [i % x, i / x % y, i / (x * y)].map(|v| v as f32 + 0.5);
        if !inside.contains(place(cell)) {
            continue;
        }
        for tet in cube {
            let tet = tet.map(|old| {
                if numbers[old] == u32::MAX {
                    numbers[old] = data.points.len() as u32;
                    data.points.push(place(corners[old]));
                }
                numbers[old]
            });
            data.tets.push(tet);
        }
    }
    data
}

/// Moves the corners of the steps onto the surface, as far as the tetrahedra keep some volume.
fn round_off(data: &mut TetData, form: &Form, cell: f32) {
    let before = data.points.clone();
    let mut is_outer = vec![false; before.len()];
    for i in data.outer_points().into_iter().map(|i| i as usize) {
        is_outer[i] = true;
        if let Some((t, shares)) = form.nearest(before[i], cell) {
            data.points[i] = blend(form.surface.corners(t as usize), shares);
        }
    }
    settle(data, &is_outer);
    let keeps = |points: &[Vec3], tet: &[u32; 4], share: f32| {
        six_volumes(points, *tet) >= share * six_volumes(&before, *tet)
    };
    // Flat ones on the skin hide nothing: their other sides lie on the surface too.
    let is_skin = |tet: &[u32; 4]| tet.iter().all(|i| is_outer[*i as usize]);
    let whole = data.tets.clone();
    data.tets
        .retain(|tet| !is_skin(tet) || keeps(&data.points, tet, 0.2));
    if data.tets.len() * 2 < whole.len() {
        data.tets = whole;
    }
    for round in 0..8 {
        let is_thin = |tet: &&[u32; 4]| !keeps(&data.points, tet, 0.1);
        let thin: Vec<[u32; 4]> = data.tets.iter().filter(is_thin).copied().collect();
        if thin.is_empty() {
            break;
        }
        let back = if round < 6 { 0.3 } else { 1.0 };
        for i in thin.into_iter().flatten().map(|i| i as usize) {
            data.points[i] = mix(data.points[i], before[i], back);
        }
    }
    if !data.tets.iter().all(|tet| keeps(&data.points, tet, 0.05)) {
        data.points = before;
    }
    data.drop_unused();
}

/// The points inside go to the middle of their neighbors, so that the outer tetrahedra do not take
/// the whole change alone.
fn settle(data: &mut TetData, is_outer: &[bool]) {
    const EDGES: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];
    let edges: BTreeSet<[u32; 2]> = data
        .tets
        .iter()
        .flat_map(|tet| EDGES.map(|[a, b]| [tet[a].min(tet[b]), tet[a].max(tet[b])]))
        .collect();
    for _ in 0..12 {
        let mut sums = vec![([0.0; 3], 0.0_f32); data.points.len()];
        for [a, b] in edges.iter().map(|e| e.map(|i| i as usize)) {
            for (to, from) in [(a, b), (b, a)] {
                sums[to] = (add(sums[to].0, data.points[from]), sums[to].1 + 1.0);
            }
        }
        for (i, (sum, count)) in sums.into_iter().enumerate() {
            if !is_outer[i] && count > 0.0 {
                data.points[i] = scale(sum, 1.0 / count);
            }
        }
    }
}
