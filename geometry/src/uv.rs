//! Texture coordinates: which place of a flat picture belongs to which place of a surface.
//!
//! [`project`] throws the picture onto the mesh, which is quick but squeezes it where the surface
//! turns away. [`unwrap`] cuts the surface into charts, flattens each with a least squares conformal
//! map, and packs them, so that every triangle has its own part of the picture.
//!
//! Row 0 of a picture is its top, so v grows downward, as in glTF. From outside, the picture is
//! never mirrored.
//!
//! Lévy, Petitjean, Ray, Maillot: *Least Squares Conformal Maps for Automatic Texture Atlas
//! Generation*, 2002, also for the packing.

mod charts;
mod lscm;
mod pack;
mod project;

use crate::hash::FastMap;
use crate::{GeometryError, TriMesh};
use charts::{joined, neighbors, Chart, Surface, NONE};
use collision::{Aabb, BvhTree};
use lscm::Flattening;

pub use project::project;

type P2 = [f64; 2];
type P3 = [f64; 3];

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: P3) -> f64 {
    dot(a, a).sqrt()
}

fn square(a: P2) -> f64 {
    a[0] * a[0] + a[1] * a[1]
}

/// Twice the area of a flat triangle, positive if it is counterclockwise with v up.
fn double_area(a: P2, b: P2, c: P2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// How [`project`] throws a picture onto a mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Straight along this direction, like a slide projector that looks against it.
    Planar([f32; 3]),
    /// From the six sides of a box. Each triangle takes the side that it faces, and all sides show
    /// the same picture.
    Box,
    /// Around the Y axis, with flat ends on top and at the bottom.
    Cylinder,
    /// Like a map of the world, with the poles on the Y axis.
    Sphere,
}

/// Options of [`unwrap`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unwrap {
    /// A chart ends at bends sharper than this, and where it has turned away from its mean normal
    /// by more. In radians, up to a right angle.
    pub max_angle: f32,
    /// Free room between two charts, as a share of the side of the picture.
    pub padding: f32,
}

impl Default for Unwrap {
    fn default() -> Self {
        Self {
            max_angle: 1.0,
            padding: 0.01,
        }
    }
}

/// Texture coordinates of a mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UvMap {
    /// Places in the picture. (0, 0) is its top left corner and (1, 1) its bottom right one.
    pub uvs: Vec<[f32; 2]>,
    /// Indices into `uvs`, one entry for each triangle of the mesh.
    pub triangles: Vec<[u32; 3]>,
    /// The chart, or the side of the projection, that each triangle belongs to.
    pub charts: Vec<u32>,
}

/// A mesh with one texture coordinate per vertex, as graphics cards need it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplitMesh {
    /// Places in space.
    pub positions: Vec<[f32; 3]>,
    /// Places in the picture.
    pub uvs: Vec<[f32; 2]>,
    /// Indices of both, in the order of the triangles of the mesh.
    pub triangles: Vec<[u32; 3]>,
    /// Vertex of the mesh that each vertex is a copy of.
    pub source: Vec<u32>,
}

impl UvMap {
    /// Edges of the mesh along which the map is cut, as pairs of vertices. The open border of a mesh
    /// is not one of them.
    #[must_use]
    pub fn seams(&self, mesh: &TriMesh) -> Vec<[u32; 2]> {
        let (place, _) = joined(&mesh.positions);
        let corners: Vec<[u32; 3]> = mesh
            .indices
            .iter()
            .map(|t| t.map(|v| place[v as usize]))
            .collect();
        let uv = |t: usize, k: usize| self.uvs[self.triangles[t][k % 3] as usize];
        neighbors(&corners)
            .into_iter()
            .enumerate()
            .filter(|(side, other)| *other != NONE && *side < *other as usize)
            .filter_map(|(side, other)| {
                let ([t, k], [u, l]) = (
                    [side / 3, side % 3],
                    [other as usize / 3, other as usize % 3],
                );
                let same = uv(t, k) == uv(u, l + 1) && uv(t, k + 1) == uv(u, l);
                (!same).then(|| [mesh.indices[t][k], mesh.indices[t][(k + 1) % 3]])
            })
            .collect()
    }

    /// How much the map distorts each triangle: the longest stretch divided by the shortest one,
    /// which is 1 if all angles stay, and the area compared with the mean of all triangles.
    ///
    /// The first number is infinite for a triangle that the map squeezes to a line.
    #[must_use]
    pub fn stretch(&self, mesh: &TriMesh) -> Vec<[f32; 2]> {
        // Areas are twice their size here, which does not change their ratios.
        let measure = |(i, t): (usize, &[u32; 3])| {
            let [p, q, r] = mesh.triangle(i).map(|p| p.map(f64::from));
            let [a, b, c] = t.map(|v| self.uvs[v as usize].map(f64::from));
            let (pq, pr) = (sub(q, p), sub(r, p));
            let (area, flat) = (length(cross(pq, pr)), double_area(a, b, c).abs());
            if area == 0.0 {
                return (area, flat, 1.0);
            }
            // The gradient of u and v in the plane of the triangle.
            let base = length(pq);
            let (x, y) = (dot(pq, pr) / base, area / base);
            let along = [0, 1].map(|k| (b[k] - a[k]) / base);
            let across = [0, 1].map(|k| (c[k] - a[k] - x * along[k]) / y);
            let (sum, product) = (square(along) + square(across), 2.0 * flat / area);
            let long = (sum + product).sqrt() + (sum - product).max(0.0).sqrt();
            let short = (sum + product).sqrt() - (sum - product).max(0.0).sqrt();
            (area, flat, long / short.max(0.0))
        };
        let all: Vec<_> = self.triangles.iter().enumerate().map(measure).collect();
        let area: f64 = all.iter().map(|m| m.0).sum();
        let flat: f64 = all.iter().map(|m| m.1).sum();
        let relative = |(own, own_flat, angle): (f64, f64, f64)| {
            if own == 0.0 || flat == 0.0 {
                return [1.0, 1.0];
            }
            [angle as f32, (own_flat / own * area / flat) as f32]
        };
        all.into_iter().map(relative).collect()
    }

    /// Gives each side of a seam its own vertices.
    #[must_use]
    pub fn split(&self, mesh: &TriMesh) -> SplitMesh {
        let mut found: FastMap<(u32, u32), u32> = FastMap::default();
        let mut split = SplitMesh::default();
        for (vertices, uvs) in mesh.indices.iter().zip(&self.triangles) {
            split.triangles.push([0, 1, 2].map(|k| {
                *found.entry((vertices[k], uvs[k])).or_insert_with(|| {
                    split.positions.push(mesh.positions[vertices[k] as usize]);
                    split.uvs.push(self.uvs[uvs[k] as usize]);
                    split.source.push(vertices[k]);
                    split.source.len() as u32 - 1
                })
            }));
        }
        split
    }
}

/// Cuts a mesh into charts, flattens them and packs them into the unit square.
///
/// No two triangles overlap, and all charts have the same number of pixels per area on average.
/// Vertices at the same place count as one, so it does not matter whether the mesh is already split.
///
/// # Errors
/// [`GeometryError`] if the mesh is empty or has no area, if an option is out of range, or if the
/// padding leaves no room for the charts.
///
/// # Examples
/// ```
/// use geometry::{uv, TriMesh};
///
/// let cube = TriMesh::cuboid([1.0; 3]);
/// let map = uv::unwrap(&cube, &uv::Unwrap::default())?;
/// assert_eq!(map.charts.iter().max(), Some(&5));
/// assert_eq!(map.seams(&cube).len(), 12);
/// assert_eq!(map.split(&cube).positions.len(), 24);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
pub fn unwrap(mesh: &TriMesh, options: &Unwrap) -> Result<UvMap, GeometryError> {
    let range = |name: &str, value: f32, valid: bool| {
        let error = || GeometryError::InvalidParameter(format!("{name} is {value}"));
        valid.then_some(f64::from(value)).ok_or_else(error)
    };
    let Unwrap { max_angle, padding } = *options;
    let right = std::f32::consts::FRAC_PI_2;
    let max_angle = range(
        "the largest angle",
        max_angle,
        max_angle > 0.0 && max_angle <= right,
    )?;
    let padding = range("the padding", padding, (0.0..0.5).contains(&padding))?;

    let surface = Surface::new(mesh)?;
    let mut waiting = surface.charts(max_angle);
    waiting.reverse();
    let mut flat: Vec<(Chart, Vec<P2>)> = Vec::new();
    let mut boxes: Vec<P2> = Vec::new();
    while let Some(triangles) = waiting.pop() {
        let chart = surface.open(&triangles);
        let mut uvs = flatten(&chart);
        if triangles.len() > 1 && !lies_flat(&chart, &uvs) {
            waiting.extend(surface.halves(&triangles));
            continue;
        }
        let real: f64 = triangles.iter().map(|t| surface.areas[*t as usize]).sum();
        let now = 0.5 * areas(&chart, &uvs).map(f64::abs).sum::<f64>();
        if now > 0.0 {
            let scale = (real / now).sqrt();
            uvs.iter_mut().for_each(|p| *p = p.map(|v| v * scale));
        }
        boxes.push(pack::smallest_box(&mut uvs));
        flat.push((chart, uvs));
    }

    let (places, side) = pack::pack(&boxes, 0.5 * padding).ok_or_else(|| {
        let charts = boxes.len();
        GeometryError::InvalidParameter(format!("the padding leaves no room for {charts} charts"))
    })?;
    let mut map = UvMap {
        uvs: Vec::new(),
        triangles: vec![[NONE; 3]; mesh.num_triangles()],
        charts: vec![0; mesh.num_triangles()],
    };
    for (i, ((chart, uvs), place)) in flat.iter().zip(places).enumerate() {
        let start = map.uvs.len() as u32;
        for [x, y] in uvs {
            let [x, y] = if place.turned {
                [boxes[i][1] - y, *x]
            } else {
                [*x, *y]
            };
            let (u, v) = ((place.at[0] + x) / side, 1.0 - (place.at[1] + y) / side);
            map.uvs.push([u as f32, v as f32]);
        }
        for (t, corners) in chart.triangles.iter().zip(&chart.corners) {
            map.triangles[*t as usize] = corners.map(|c| c + start);
            map.charts[*t as usize] = i as u32;
        }
    }
    place_collapsed(&surface, mesh, &mut map);
    Ok(map)
}

/// Triangles with two corners at the same place get a single point next to a neighbor.
fn place_collapsed(surface: &Surface, mesh: &TriMesh, map: &mut UvMap) {
    if map.triangles.iter().all(|t| t[0] != NONE) {
        return;
    }
    let (place, _) = joined(&mesh.positions);
    let mut known: FastMap<u32, (u32, u32)> = FastMap::default();
    for (t, corners) in surface.corners.iter().enumerate() {
        for k in 0..3 {
            if corners[k] != NONE {
                known.insert(corners[k], (map.triangles[t][k], map.charts[t]));
            }
        }
    }
    for (t, vertices) in mesh.indices.iter().enumerate() {
        if map.triangles[t][0] == NONE {
            let next = vertices.iter().find_map(|v| known.get(&place[*v as usize]));
            let (uv, chart) = next.copied().unwrap_or((0, 0));
            (map.triangles[t], map.charts[t]) = ([uv; 3], chart);
        }
    }
}

/// Flattens an open surface with a least squares conformal map in up to `rounds` rounds, and also
/// returns the energy that is left. It is 0 if all angles are as in space.
///
/// [`unwrap`] does this with each chart. Zero rounds give the shadow of the surface on a plane, from
/// where the rounds start. The second coordinate points up here.
///
/// # Errors
/// [`GeometryError`] if the mesh is empty, or if a triangle has no area.
pub fn flatten_chart(mesh: &TriMesh, rounds: usize) -> Result<(Vec<[f32; 2]>, f64), GeometryError> {
    if mesh.indices.is_empty() {
        return Err(GeometryError::EmptyInput);
    }
    for i in 0..mesh.num_triangles() {
        let [p, q, r] = mesh.triangle(i).map(|p| p.map(f64::from));
        let double = length(cross(sub(q, p), sub(r, p)));
        if double.is_nan() || double <= 0.0 {
            return Err(GeometryError::DegenerateMesh(format!(
                "triangle {i} has no area"
            )));
        }
    }
    let points: Vec<P3> = mesh.positions.iter().map(|p| p.map(f64::from)).collect();
    let mut flat = Flattening::new(&points, &mesh.indices);
    for _ in 0..rounds {
        if !flat.round() {
            break;
        }
    }
    let uvs = flat.uvs.iter().map(|p| p.map(|v| v as f32)).collect();
    Ok((uvs, flat.energy()))
}

fn flatten(chart: &Chart) -> Vec<P2> {
    let mut flat = Flattening::new(&chart.points, &chart.corners);
    // In exact arithmetic, one round per unknown would be enough.
    for _ in 0..2 * chart.points.len() {
        if !flat.round() {
            break;
        }
    }
    flat.uvs
}

fn areas<'a>(chart: &'a Chart, uvs: &'a [P2]) -> impl Iterator<Item = f64> + 'a {
    let area = |c: &[u32; 3]| {
        let [a, b, c] = c.map(|v| uvs[v as usize]);
        double_area(a, b, c)
    };
    chart.corners.iter().map(area)
}

/// Whether no triangle is turned over and the border does not cross itself. Then no two triangles
/// overlap.
fn lies_flat(chart: &Chart, uvs: &[P2]) -> bool {
    let all: f64 = areas(chart, uvs).map(f64::abs).sum();
    if areas(chart, uvs).any(|area| area < -1e-7 * all) {
        return false;
    }
    let least = 1e-6 * all.sqrt();
    let boxes = (0..).zip(&chart.border).map(|(i, side): (u32, _)| {
        let [a, b] = side.map(|v| uvs[v as usize].map(|x| x as f32));
        let bounds = Aabb::new(
            [a[0].min(b[0]), a[1].min(b[1]), 0.0],
            [a[0].max(b[0]), a[1].max(b[1]), 0.0],
        );
        (i, bounds)
    });
    let mut crossed = false;
    BvhTree::build(&boxes.collect::<Vec<_>>()).for_each_pair(|i, j| {
        let [s, t] = [i, j].map(|i| chart.border[i as usize]);
        crossed |= !s.iter().any(|v| t.contains(v)) && {
            let [a, b] = s.map(|v| uvs[v as usize]);
            let [c, d] = t.map(|v| uvs[v as usize]);
            crosses(a, b, c, d, least) && crosses(c, d, a, b, least)
        };
    });
    !crossed
}

/// Whether `c` and `d` are on different sides of the line through `a` and `b`, both farther away
/// than `least`.
fn crosses(a: P2, b: P2, c: P2, d: P2, least: f64) -> bool {
    let base = square([b[0] - a[0], b[1] - a[1]]).sqrt();
    let [left, right] = [c, d].map(|p| double_area(a, b, p));
    left * right < 0.0 && left.abs().min(right.abs()) > least * base
}
