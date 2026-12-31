//! Tools that change the mesh of an object.

use super::Solid;
use super::build::Place;
use super::convex::{self, Half};
use super::cut::{Surgery, check_rigid, dress, loose, parts_of, reshape, share_parts};
use super::document::{Kind, Motion, Node, UvMethod};
use super::shape::{Shape, Surface};
use super::store::How;
use crate::viewport::math::{Vec3, add, length, scale, sub, unit};
use algorithms::shapes::decimation::{TriSurface, simplify_qem};
use geometry::{
    TriMesh, break_points, csg_difference, csg_intersection, csg_union, remesh_isotropic, shatter,
    smooth_cotangent,
};
use parse::json::{FromJson, Value, json};
use std::collections::HashMap;

/// Meshes above this get too slow to edit.
const MOST_TRIANGLES: usize = 400_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeshTool {
    Smooth,
    Subdivide,
    Decimate,
    Remesh,
}

fn amount(name: &str, given: Option<f32>, usual: f32, low: f32, high: f32) -> Result<f32, String> {
    let value = given.unwrap_or(usual);
    let good = (low..=high).contains(&value);
    good.then_some(value)
        .ok_or_else(|| format!("{name}: {value} is not between {low} and {high}"))
}

impl Solid {
    /// The mesh of an object with its size.
    fn mesh_of(&self, id: u32) -> Result<Surface, String> {
        self.solid_of(self.doc.get(id)?)
    }

    pub(super) fn solid_of(&self, node: &Node) -> Result<Surface, String> {
        check_rigid(node)?;
        let form = self
            .form_of(node)
            .ok_or_else(|| format!("{} has no mesh", node.name))?;
        Ok(self.baked(node, &form))
    }

    pub(super) fn change_mesh(
        &mut self,
        id: u32,
        tool: MeshTool,
        given: Option<f32>,
    ) -> Result<Value, String> {
        let surface = self.mesh_of(id)?;
        let before = surface.triangles.len();
        let old = Shape::new(surface.clone());
        let text = |e: geometry::GeometryError| e.to_string();
        let changed = match tool {
            MeshTool::Smooth => {
                let share = amount("amount", given, 0.5, 0.0, 1.0)?;
                let mut mesh = surface.to_mesh();
                smooth_cotangent(&mut mesh, 1 + (9.0 * share) as usize, 0.5).map_err(text)?;
                // The points stay in their order, so everything else still fits.
                if mesh.positions.len() == surface.points.len() && mesh.indices == surface.triangles
                {
                    Surface {
                        points: mesh.positions,
                        normals: Vec::new(),
                        ..surface
                    }
                } else {
                    dress_near(&mesh, &old)
                }
            }
            MeshTool::Subdivide => {
                let rounds = amount("amount", given, 1.0, 1.0, 4.0)?.round() as u32;
                if before * 4_usize.pow(rounds) > MOST_TRIANGLES {
                    return Err(format!(
                        "More than {MOST_TRIANGLES} triangles would come out"
                    ));
                }
                (0..rounds).fold(surface, |s, _| subdivide(&s))
            }
            MeshTool::Decimate => {
                let share = amount("amount", given, 0.5, 0.01, 1.0)?;
                let goal = ((before as f32 * share) as usize).max(4);
                dress_near(&decimated(&surface.to_mesh(), goal), &old)
            }
            MeshTool::Remesh => {
                let size = length(sub(old.bounds[1], old.bounds[0]));
                let side = amount("amount", given, 0.05, 0.01, 0.5)? * size;
                let mesh = remesh_isotropic(&surface.to_mesh(), side, 6).map_err(text)?;
                if mesh.indices.len() > MOST_TRIANGLES {
                    return Err(format!(
                        "More than {MOST_TRIANGLES} triangles would come out"
                    ));
                }
                dress_near(&mesh, &old)
            }
        };
        changed.check()?;
        let after = changed.triangles.len();
        let node = self.doc.node_mut(id).ok_or("The object is gone")?;
        reshape(node, changed);
        self.rebuild(&super::live::Carry::default(), true);
        Ok(json!({
            "ids": [id],
            "triangles": after,
            "message": format!("{before} triangles became {after}"),
        }))
    }

    pub(super) fn soften(&mut self, id: u32, given: Option<f32>) -> Result<Value, String> {
        let node = self.doc.get(id)?;
        if !node.kind.is_body() {
            return Err(format!("{} has no mesh of its own", node.name));
        }
        let detail = amount("amount", given, node.soft.detail as f32, 2.0, 16.0)?.round() as u32;
        let form = self
            .form_of(node)
            .ok_or_else(|| format!("{} has no mesh", node.name))?;
        let size = node.transform.scale;
        let tets = self.store.borrow_mut().inside(&form, size, detail);
        let count = tets
            .map_err(|e| format!("{}: {e}", node.name))?
            .data
            .tets
            .len();
        if let Some(node) = self.doc.node_mut(id) {
            node.physics.motion = Motion::Soft;
            node.soft.detail = detail;
        }
        self.rebuild(&super::live::Carry::default(), true);
        let message = format!("{count} tetrahedra");
        Ok(json!({ "ids": [id], "tetrahedra": count, "message": message }))
    }

    pub(super) fn lay_flat(&mut self, id: u32, method: &str) -> Result<Value, String> {
        let node = self.doc.get(id)?;
        let form = self
            .form_of(node)
            .ok_or_else(|| format!("{} has no mesh of its own", node.name))?;
        let mut uv = node.uv;
        uv.method = UvMethod::from_json(json!(method)).map_err(|_| {
            format!("method: \"{method}\" is not one of own, charts, box, planar, cylinder, sphere")
        })?;
        super::look::map_uvs(&form.surface, &uv).map_err(|e| format!("{}: {e}", node.name))?;
        if let Some(node) = self.doc.node_mut(id) {
            node.uv = uv;
        }
        Ok(json!({ "ids": [id] }))
    }

    pub(super) fn combine(&mut self, a: u32, b: u32, op: &str) -> Result<Value, String> {
        if a == b {
            return Err("Two different objects are needed".into());
        }
        let first = self.mesh_of(a)?;
        let mut second = self.mesh_of(b)?;
        let [here, there] = [a, b].map(|id| self.place(id).unwrap_or(Place::HOME));
        let way = here.back().after(&there);
        second.map(|p| way.apply(p));
        for n in second.normals.iter_mut().flatten() {
            *n = crate::viewport::math::turn(way.q, *n);
        }
        let [name, other] = [self.doc.get(a)?.name.clone(), self.doc.get(b)?.name.clone()];
        let (one, two) = (Shape::new(first), Shape::new(second));
        for (shape, name) in [(&one, &name), (&two, &other)] {
            if !shape.is_closed() {
                return Err(format!("{name} is open, so it has no inside"));
            }
        }
        let [p, q] = [&one, &two].map(|s| s.surface.to_mesh());
        let [mine, its] = [&one, &two].map(|s| parts_of(&s.surface));
        let known = !mine.is_empty() && !its.is_empty();
        let (mesh, parts) = match op {
            "union" => (csg_union(&p, &q), [mine, its].concat()),
            "subtract" | "difference" => {
                let regions: Vec<Vec<Half>> = its.iter().map(|part| convex::faces(part)).collect();
                let left = regions.iter().fold(mine, |parts, region| {
                    if parts.len() > convex::MOST {
                        return parts;
                    }
                    parts
                        .iter()
                        .flat_map(|part| convex::without(part, region))
                        .collect()
                });
                (csg_difference(&p, &q), left)
            }
            "intersect" | "intersection" => {
                let both = mine.iter().flat_map(|part| {
                    its.iter()
                        .filter_map(|other| convex::inside(part, &convex::faces(other)))
                });
                (csg_intersection(&p, &q), both.collect())
            }
            _ => {
                return Err(format!(
                    "op: \"{op}\" is not one of union, subtract, intersect"
                ));
            }
        };
        let parts = if known { parts } else { Vec::new() };
        let mesh = mesh.map_err(|e| e.to_string())?;
        let before = one.surface.volume();
        let meshes = if op == "union" {
            vec![mesh]
        } else {
            loose(&mesh, 1e-6 * before)
        };
        if meshes.is_empty() || meshes[0].indices.is_empty() {
            return Err("Nothing would be left".into());
        }
        let after: f32 = meshes.iter().map(TriMesh::volume).sum();
        let shares = share_parts(&meshes, &parts);
        let dressed = meshes
            .iter()
            .zip(shares)
            .map(|(mesh, parts)| dress(mesh, &[&one, &two], parts));
        let pieces: Vec<Surface> = dressed.collect();

        let mut work = Surgery::new(&self.doc);
        let gone = work.doc.family(b);
        work.doc.nodes.retain(|n| {
            let held = |end: Option<u32>| end.is_some_and(|e| gone.contains(&e));
            let joint = matches!(n.kind, Kind::Joint { a, b, .. } if held(a) || held(b));
            !gone.contains(&n.id) && !joint
        });
        if let Some(node) = work.doc.node_mut(a) {
            node.physics.mass = (node.physics.mass * after / before).clamp(0.001, 100_000.0);
        }
        let count = pieces.len();
        work.replace(a, pieces)?;
        self.doc = work.doc;
        self.rebuild(&work.carry, true);
        let message = format!(
            "{name} and {other} became {count} object{}",
            if count == 1 { "" } else { "s" }
        );
        Ok(json!({ "ids": work.ids, "message": message }))
    }

    /// Breaks an object along the borders between random points.
    pub(super) fn fracture(&mut self, id: u32, count: u32, seed: u32) -> Result<Value, String> {
        if !(2..=64).contains(&count) {
            return Err(format!("pieces: {count} is not between 2 and 64"));
        }
        let surface = self.mesh_of(id)?;
        let name = self.doc.get(id)?.name.clone();
        let pieces = shards(surface, count, seed, None).map_err(|e| format!("{name} {e}"))?;
        let made = pieces.len();
        let mut work = Surgery::new(&self.doc);
        work.replace(id, pieces)?;
        self.doc = work.doc;
        self.rebuild(&work.carry, true);
        Ok(json!({
            "ids": work.ids,
            "pieces": made,
            "message": format!("{name} broke into {made} pieces"),
        }))
    }

    /// In words, what an object collides as.
    pub(super) fn collides_as(how: How) -> String {
        match how {
            How::Exact => "its exact shape".into(),
            How::Hull => "its convex hull".into(),
            How::Parts(count) => format!("{count} convex parts"),
            How::Open => "the hull of an open mesh".into(),
        }
    }
}

/// The pieces of a solid that breaks, with smaller ones around the place of a hit. An error goes on
/// after the name of the object.
pub fn shards(
    surface: Surface,
    count: u32,
    seed: u32,
    hit: Option<Vec3>,
) -> Result<Vec<Surface>, String> {
    let old = Shape::new(surface);
    if !old.is_closed() {
        return Err("is open, so it has no inside to break".into());
    }
    let mesh = old.surface.to_mesh();
    let points = break_points(&mesh, count as usize, seed, hit);
    let cells = shatter(&mesh, &points).map_err(|e| format!("does not break: {e}"))?;
    let parts = parts_of(&old.surface);
    let least = 2e-5 * old.surface.volume();
    let mut pieces = Vec::new();
    for cell in cells {
        let planes = cell.planes.iter();
        let halves: Vec<_> = planes.map(|(n, offset)| Half::below(*n, *offset)).collect();
        let meshes = loose(&cell.mesh, least);
        let own: Vec<_> = parts
            .iter()
            .filter_map(|p| convex::inside(p, &halves))
            .collect();
        let shares = share_parts(&meshes, &own);
        let dressed = meshes.iter().zip(shares);
        pieces.extend(dressed.map(|(m, parts)| dress(m, &[&old], parts)));
    }
    if pieces.len() < 2 {
        return Err("does not break".into());
    }
    Ok(pieces)
}

pub fn decimated(mesh: &TriMesh, goal: usize) -> TriMesh {
    let surface = TriSurface {
        vertices: mesh.positions.iter().map(|p| p.map(f64::from)).collect(),
        triangles: mesh.indices.iter().map(|t| t.map(|i| i as usize)).collect(),
    };
    let small = simplify_qem(&surface, goal).mesh;
    TriMesh {
        positions: small.vertices.iter().map(|p| p.map(|v| v as f32)).collect(),
        indices: small
            .triangles
            .iter()
            .map(|t| t.map(|i| i as u32))
            .collect(),
        normals: None,
    }
}

/// Texture coordinates and marks from the nearest places of the old surface.
fn dress_near(mesh: &TriMesh, old: &Shape) -> Surface {
    use super::draw::shares_of;
    use super::shape::{blend_uv, box_uvs};
    let mut surface = Surface::from_mesh(mesh);
    surface.weld(0.0);
    let size = length(sub(old.bounds[1], old.bounds[0]));
    for t in 0..surface.triangles.len() {
        let corners = surface.corners(t);
        let middle = scale(add(add(corners[0], corners[1]), corners[2]), 1.0 / 3.0);
        let found = [0.01, 0.1, 1.0]
            .into_iter()
            .find_map(|r| old.nearest(middle, r * size));
        let found = found
            .map(|f| f.0 as usize)
            .filter(|t| *t < old.surface.uvs.len());
        let uv = found.map(|t| {
            let source = old.surface.corners(t);
            corners.map(|p| blend_uv(old.surface.uvs[t], shares_of(p, source)))
        });
        let uv = uv.filter(|uv| uv.iter().flatten().all(|v| v.abs() < 1e4));
        surface.uvs.push(uv.unwrap_or_else(|| box_uvs(corners)));
        let cut = found.is_some_and(|t| old.surface.cut.get(t) == Some(&true));
        surface.cut.push(cut);
    }
    if !surface.cut.contains(&true) {
        surface.cut.clear();
    }
    surface.parts.clone_from(&old.surface.parts);
    surface
}

/// Four triangles from each one, with the same shape.
fn subdivide(surface: &Surface) -> Surface {
    let mut points = surface.points.clone();
    let mut middles: HashMap<[u32; 2], u32> = HashMap::with_capacity(2 * surface.triangles.len());
    let mut middle = |a: u32, b: u32| {
        *middles.entry([a.min(b), a.max(b)]).or_insert_with(|| {
            points.push(scale(add(points[a as usize], points[b as usize]), 0.5));
            points.len() as u32 - 1
        })
    };
    let mut triangles = Vec::with_capacity(4 * surface.triangles.len());
    for [a, b, c] in &surface.triangles {
        let [ab, bc, ca] = [middle(*a, *b), middle(*b, *c), middle(*c, *a)];
        triangles.extend([[*a, ab, ca], [ab, *b, bc], [ca, bc, *c], [ab, bc, ca]]);
    }
    let uvs = surface.uvs.iter().flat_map(|[a, b, c]| {
        let half = |p: &[f32; 2], q: &[f32; 2]| [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])];
        let [ab, bc, ca] = [half(a, b), half(b, c), half(c, a)];
        [[*a, ab, ca], [ab, *b, bc], [ca, bc, *c], [ab, bc, ca]]
    });
    let normals = surface.normals.iter().flat_map(|[a, b, c]| {
        let half = |p: &Vec3, q: &Vec3| unit(add(*p, *q)).unwrap_or(*p);
        let [ab, bc, ca] = [half(a, b), half(b, c), half(c, a)];
        [[*a, ab, ca], [ab, *b, bc], [ca, bc, *c], [ab, bc, ca]]
    });
    Surface {
        uvs: uvs.collect(),
        normals: normals.collect(),
        cut: surface.cut.iter().flat_map(|c| [*c; 4]).collect(),
        parts: surface.parts.clone(),
        points,
        triangles,
        ..Surface::default()
    }
}
