//! Bindings of [`algorithms::rendering::decals`].

use crate::mesh::duck;
use crate::vector;
use algorithms::rendering::decals::{Decal, Fade, PICTURES, Patch, stretch, upright};
use algorithms::rendering::vector::{Vec3, vec3};
use geometry::TriMesh;
use geometry::geodesic::SurfacePoint;
use wasm_bindgen::prelude::*;

/// Where the floor and the two walls meet, and how far they go.
const CORNER: [f32; 3] = [-1.95, -0.62, -1.25];
const FAR: [f32; 3] = [2.05, 1.75, 1.75];

fn wide([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x.into(), y.into(), z.into())
}

fn narrow(points: &[Vec3]) -> Vec<f32> {
    points
        .iter()
        .flat_map(|p| [p.x as f32, p.y as f32, p.z as f32])
        .collect()
}

/// A fade between two angles in degrees. If they are the same, the decal ends hard everywhere.
fn fade(full: f64, gone: f64) -> Fade {
    let gone = gone.clamp(1.0, 90.0);
    Fade {
        full: full.clamp(0.0, gone).to_radians(),
        gone: gone.to_radians(),
        ends: if full >= gone { 0.0 } else { 0.3 },
    }
}

/// The pictures of the decals: `side` × `side` pixels in RGBA for each, one after the other. The
/// colors are multiplied by the opacity, and the rows start at the bottom.
#[wasm_bindgen(js_name = decalPictures)]
#[must_use]
pub fn decal_pictures(side: usize) -> Vec<u8> {
    let side = side.clamp(8, 512);
    PICTURES.iter().flat_map(|p| p.pixels(side)).collect()
}

/// One decal with its box.
#[wasm_bindgen]
pub struct DecalBox {
    decal: Decal,
}

#[wasm_bindgen]
impl DecalBox {
    /// Puts a decal on a point of a surface. `size` is the width, the height and the depth of its
    /// box. The angles `turn`, `full` and `gone` are in degrees.
    ///
    /// # Errors
    ///
    /// If a vector does not have three finite numbers or a size is not positive.
    #[wasm_bindgen(constructor)]
    pub fn new(
        point: &[f32],
        normal: &[f32],
        size: &[f32],
        turn: f64,
        full: f64,
        gone: f64,
    ) -> Result<DecalBox, JsError> {
        let point = wide(vector("point", point)?);
        let normal = wide(vector("normal", normal)?);
        let size = vector("size", size)?.map(f64::from);
        if normal.length() < 1e-6 || size.iter().any(|s| *s <= 0.0) {
            return Err(JsError::new("a decal needs a normal and a size above 0"));
        }
        let normal = normal.unit();
        let decal = Decal::new(point, normal, upright(normal), size, fade(full, gone));
        Ok(Self {
            decal: decal.turned(turn.to_radians()),
        })
    }

    /// What a shader needs for [`Decal::project`]: the center, the three axes divided by half of
    /// the size, half of the depth, the cosines of both angles of the fade, and the part of the
    /// depth that fades.
    #[must_use]
    pub fn numbers(&self) -> Vec<f32> {
        let Decal {
            center,
            axes,
            half,
            fade,
        } = self.decal;
        let mut all = narrow(&[center]);
        for (axis, half) in axes.iter().zip(half) {
            all.extend(narrow(&[*axis * (1.0 / half)]));
        }
        all.extend(
            [
                half[2],
                fade.full.cos(),
                fade.gone.cos().max(1e-9),
                fade.ends,
            ]
            .map(|v| v as f32),
        );
        all
    }

    /// The eight corners of the box. Bits 0, 1 and 2 tell the side along each axis.
    #[must_use]
    pub fn corners(&self) -> Vec<f32> {
        narrow(&self.decal.corners())
    }
}

/// The pieces of a surface below a decal.
#[wasm_bindgen]
pub struct DecalPatch {
    patch: Patch,
}

#[wasm_bindgen]
impl DecalPatch {
    /// Nine numbers for each corner: the point, the normal, and the place in the box.
    #[must_use]
    pub fn corners(&self) -> Vec<f32> {
        let Patch {
            points,
            normals,
            places,
            ..
        } = &self.patch;
        let mut all = Vec::with_capacity(9 * points.len());
        for ((point, normal), place) in points.iter().zip(normals).zip(places) {
            all.extend(narrow(&[*point, *normal]));
            all.extend(place.map(|v| v as f32));
        }
        all
    }

    /// Three corners for each triangle.
    #[must_use]
    pub fn triangles(&self) -> Vec<u32> {
        let flat = self.patch.triangles.iter().flatten();
        flat.map(|i| *i as u32).collect()
    }

    /// The triangles of the surface that are in the box at least in part.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn touched(&self) -> usize {
        self.patch.touched
    }

    /// The area of all pieces.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn area(&self) -> f64 {
        self.patch.area()
    }
}

/// A duck on the floor in the corner of a room.
#[wasm_bindgen]
pub struct DecalRoom {
    mesh: TriMesh,
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    triangles: Vec<[usize; 3]>,
    /// Vertices of the duck. The walls come after them.
    duck: usize,
}

#[wasm_bindgen]
impl DecalRoom {
    /// `cells` is the number of cells along the duck.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(cells: usize) -> Self {
        let mut mesh = duck(cells).mesh().clone();
        mesh.compute_normals();
        let mut normals = mesh.normals.take().unwrap_or_default();
        let count = mesh.positions.len();
        let ([x, y, z], [far_x, far_y, far_z]) = (CORNER, FAR);
        let walls = [
            // The floor, the wall behind the duck, and the one on its left.
            (
                [[x, y, far_z], [far_x, y, far_z], [far_x, y, z], [x, y, z]],
                [0.0, 1.0, 0.0],
            ),
            (
                [[x, y, z], [far_x, y, z], [far_x, far_y, z], [x, far_y, z]],
                [0.0, 0.0, 1.0],
            ),
            (
                [[x, y, far_z], [x, y, z], [x, far_y, z], [x, far_y, far_z]],
                [1.0, 0.0, 0.0],
            ),
        ];
        for (corners, normal) in walls {
            let first = mesh.positions.len() as u32;
            mesh.positions.extend(corners);
            normals.extend([normal; 4]);
            mesh.indices.push([first, first + 1, first + 2]);
            mesh.indices.push([first, first + 2, first + 3]);
        }
        Self {
            points: mesh.positions.iter().copied().map(wide).collect(),
            normals: normals.into_iter().map(|n| wide(n).unit()).collect(),
            triangles: mesh.indices.iter().map(|t| t.map(|i| i as usize)).collect(),
            mesh,
            duck: count,
        }
    }

    /// Six numbers for each vertex: the point and the normal.
    #[must_use]
    pub fn vertices(&self) -> Vec<f32> {
        let pairs = self.points.iter().zip(&self.normals);
        pairs.flat_map(|(p, n)| narrow(&[*p, *n])).collect()
    }

    /// Three vertices for each triangle.
    #[must_use]
    pub fn triangles(&self) -> Vec<u32> {
        self.mesh.indices.iter().flatten().copied().collect()
    }

    /// The number of vertices of the duck. The walls come after them.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn duck(&self) -> usize {
        self.duck
    }

    /// The point and the smooth normal where a ray first hits the front of something, or nothing.
    ///
    /// # Errors
    ///
    /// If a vector does not have three finite numbers.
    pub fn pick(&self, origin: &[f32], direction: &[f32]) -> Result<Vec<f32>, JsError> {
        let origin = vector("origin", origin)?.map(f64::from);
        let direction = vector("direction", direction)?.map(f64::from);
        let Some(hit) = SurfacePoint::under_ray(&self.mesh, origin, direction) else {
            return Ok(Vec::new());
        };
        let [x, y, z] = hit.position(&self.mesh);
        let corners = self.triangles[hit.triangle];
        let normal = (0..3).fold(Vec3::ZERO, |sum, i| {
            sum + self.normals[corners[i]] * hit.weights[i]
        });
        Ok(narrow(&[vec3(x, y, z), normal.unit()]))
    }

    /// Cuts the pieces below a decal out of the scene, and lifts them by `lift`.
    #[must_use]
    pub fn cut(&self, decal: &DecalBox, lift: f64) -> DecalPatch {
        DecalPatch {
            patch: decal
                .decal
                .patch(&self.points, &self.normals, &self.triangles, lift),
        }
    }
}

/// A flat cut through a decal and the ground below it.
///
/// `ground` has the corners of the ground from left to right, two numbers each. The decal is at the
/// part `at` of the way along the ground, and looks straight at it. The angles are in degrees.
///
/// Gives the center of the decal and its direction, two numbers each, and then six numbers for each
/// of `count` + 1 points along the ground: x, y, the way from the left end, the place in the
/// picture from 0 to 1, what is left after the fade, and how much the picture is stretched. Outside
/// of the box, the last three are −1, 0 and 0.
#[wasm_bindgen(js_name = decalSection)]
#[must_use]
pub fn decal_section(
    ground: &[f64],
    at: f64,
    size: &[f64],
    full: f64,
    gone: f64,
    count: usize,
) -> Vec<f64> {
    let (corners, _) = ground.as_chunks();
    let corners: Vec<Vec3> = corners.iter().map(|&[x, y]| vec3(x, y, 0.0)).collect();
    let (Some(line), [width, depth, ..]) = (Ground::new(&corners), size) else {
        return Vec::new();
    };
    let (center, normal) = line.at(at.clamp(0.0, 1.0) * line.length);
    // The picture lies in the plane of the cut, so its upper edge points into the page.
    let away = vec3(0.0, 0.0, -1.0);
    let size = [width.max(1e-3), 1.0, depth.max(1e-3)];
    let decal = Decal::new(center, normal, away, size, fade(full, gone));
    let mut all = vec![center.x, center.y, normal.x, normal.y];
    let count = count.clamp(1, 4000);
    for i in 0..=count {
        let way = line.length * i as f64 / count as f64;
        let (point, normal) = line.at(way);
        let place = decal.local(point);
        let inside = place.iter().all(|p| p.abs() <= 1.0);
        let print = decal.project(point, normal);
        all.extend([
            point.x,
            point.y,
            way,
            if inside { 0.5 + 0.5 * place[0] } else { -1.0 },
            print.map_or(0.0, |p| p.strength),
            if inside {
                stretch(normal, decal.axes[2]).min(1e6)
            } else {
                0.0
            },
        ]);
    }
    all
}

/// A line with corners, measured from its left end.
struct Ground<'a> {
    corners: &'a [Vec3],
    length: f64,
}

impl<'a> Ground<'a> {
    fn new(corners: &'a [Vec3]) -> Option<Self> {
        let length = corners.windows(2).map(|p| (p[1] - p[0]).length()).sum();
        (corners.len() >= 2 && length > 0.0).then_some(Self { corners, length })
    }

    /// The point after a way from the left end, and the direction straight up from the line there.
    fn at(&self, way: f64) -> (Vec3, Vec3) {
        let mut left = way;
        for (i, pair) in self.corners.windows(2).enumerate() {
            let step = pair[1] - pair[0];
            let long = step.length();
            if left <= long || i + 2 == self.corners.len() {
                let along = step * (1.0 / long);
                return (
                    pair[0] + along * left.min(long),
                    vec3(-along.y, along.x, 0.0),
                );
            }
            left -= long;
        }
        (self.corners[0], vec3(0.0, 1.0, 0.0))
    }
}
