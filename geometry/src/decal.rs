//! Decals: a picture that a box throws onto a surface, as triangles of their own.
//!
//! Each triangle inside of the box is cut by its six sides, one after the other, and what is left
//! takes its texture coordinates from the box.
//!
//! - I. E. Sutherland, G. W. Hodgman, *Reentrant Polygon Clipping*, 1974.
//! - E. Lengyel, *Applying Decals to Arbitrary Surfaces*, Game Programming Gems 2, 2001.

use crate::hash::FastMap;
use crate::mesh::triangle_bounds;
use crate::vec3::{add, area_normal, cross, dot, length, lerp, normalize, scale, sub, V3};
use crate::{GeometryError, TriMesh};
use collision::{Aabb, BvhTree};

/// Below this number of triangles, looking at each of them is faster than walking down a tree.
const SMALL: usize = 256;

/// The box that throws the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projector {
    /// Middle of the box, on the surface.
    pub center: [f32; 3],
    /// Direction out of the surface. The picture is seen from there.
    pub normal: [f32; 3],
    /// Where the top of the picture points. Only its part across the normal counts.
    pub up: [f32; 3],
    /// Half of the width, the height and the depth.
    pub half: [f32; 3],
    /// Triangles that turn away from the normal by more than this get nothing, in radians.
    pub max_angle: f32,
}

/// The pieces of a surface inside of a [`Projector`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DecalMesh {
    /// Corners of the pieces, exactly on the surface. Draw them with a depth bias.
    pub positions: Vec<[f32; 3]>,
    /// Normals of the mesh, or of its triangles if it has none.
    pub normals: Vec<[f32; 3]>,
    /// Places in the picture, with (0, 0) at its top left.
    pub uvs: Vec<[f32; 2]>,
    /// Indices of all three.
    pub triangles: Vec<[u32; 3]>,
    /// The triangle of the mesh that each triangle is a piece of.
    pub source: Vec<u32>,
}

/// A corner of a piece: its place in the box from -1 to 1, its place in space and its normal.
#[derive(Clone, Copy)]
struct Corner {
    inside: V3,
    at: V3,
    normal: V3,
}

/// Throws one decal onto a mesh. It has no triangles if the box does not touch the surface.
///
/// This looks at every triangle once. For many decals on a large mesh, keep a [`DecalSurface`].
///
/// # Errors
/// [`GeometryError`] if the mesh is empty or the projector has no size or no direction.
///
/// # Examples
/// ```
/// use geometry::{decal::{project_decal, Projector}, TriMesh};
///
/// let sticker = Projector {
///     center: [0.0, 0.0, 1.0],
///     normal: [0.0, 0.0, 1.0],
///     up: [0.0, 1.0, 0.0],
///     half: [0.5, 0.25, 0.1],
///     max_angle: 1.0,
/// };
/// let decal = project_decal(&TriMesh::cuboid([1.0; 3]), &sticker)?;
/// let piece = TriMesh::from_positions_and_indices(decal.positions, decal.triangles)?;
/// assert!((piece.area() - 0.5).abs() < 1e-6);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
pub fn project_decal(mesh: &TriMesh, projector: &Projector) -> Result<DecalMesh, GeometryError> {
    let clip = Clip::new(mesh, projector)?;
    let near = (0..mesh.num_triangles() as u32)
        .filter(|t| triangle_bounds(&mesh.triangle(*t as usize)).intersects(&clip.bounds));
    Ok(clip.run(near))
}

/// A mesh with a tree of its triangles, for many decals.
#[derive(Clone, Debug)]
pub struct DecalSurface<'a> {
    mesh: &'a TriMesh,
    tree: Option<BvhTree<u32>>,
}

impl<'a> DecalSurface<'a> {
    /// Builds the tree, if the mesh is large enough for one.
    #[must_use]
    pub fn new(mesh: &'a TriMesh) -> Self {
        let tree = (mesh.num_triangles() > SMALL).then(|| {
            let boxes = (0..mesh.num_triangles())
                .map(|t| (t as u32, triangle_bounds(&mesh.triangle(t))))
                .collect::<Vec<_>>();
            BvhTree::build(&boxes)
        });
        Self { mesh, tree }
    }

    /// The same as [`project_decal`].
    ///
    /// # Errors
    /// As in [`project_decal`].
    pub fn project(&self, projector: &Projector) -> Result<DecalMesh, GeometryError> {
        let Some(tree) = &self.tree else {
            return project_decal(self.mesh, projector);
        };
        let clip = Clip::new(self.mesh, projector)?;
        let mut near = tree.intersect_aabb(&clip.bounds);
        near.sort_unstable();
        Ok(clip.run(near))
    }
}

struct Clip<'a> {
    mesh: &'a TriMesh,
    center: V3,
    /// Right, up and out, each divided by the half size.
    axes: [V3; 3],
    normal: V3,
    least: f32,
    bounds: Aabb,
}

impl<'a> Clip<'a> {
    fn new(mesh: &'a TriMesh, projector: &Projector) -> Result<Self, GeometryError> {
        if mesh.indices.is_empty() {
            return Err(GeometryError::EmptyInput);
        }
        let Projector {
            center,
            normal,
            up,
            half,
            max_angle,
        } = *projector;
        let wrong = |what: &str| Err(GeometryError::InvalidParameter(what.into()));
        let numbers = [center, normal, up, half];
        if !numbers.iter().flatten().all(|v| v.is_finite()) || !max_angle.is_finite() {
            return wrong("a number of the projector is not finite");
        }
        if half.iter().any(|h| *h <= 0.0) {
            return wrong("the box of the projector has no size");
        }
        let normal = normalize(normal);
        let right = cross(normalize(up), normal);
        if length(normal) == 0.0 || length(right) < 1e-4 {
            return wrong("the projector needs a normal and another direction for up");
        }
        let right = normalize(right);
        let sides = [right, cross(normal, right), normal];
        let reach = [0, 1, 2].map(|k| (0..3).map(|a| (sides[a][k] * half[a]).abs()).sum::<f32>());
        Ok(Self {
            mesh,
            center,
            axes: [0, 1, 2].map(|a| scale(sides[a], 1.0 / half[a])),
            normal,
            least: max_angle.clamp(0.0, std::f32::consts::PI).cos(),
            bounds: Aabb::new(sub(center, reach), add(center, reach)),
        })
    }

    fn run(&self, near: impl IntoIterator<Item = u32>) -> DecalMesh {
        let mut decal = DecalMesh::default();
        // Pieces share corners, unless the normals differ there.
        let mut known: FastMap<[u32; 6], u32> = FastMap::default();
        let mut index = |corner: &Corner, decal: &mut DecalMesh| {
            let (p, n) = (corner.at, corner.normal);
            let key = [p[0], p[1], p[2], n[0], n[1], n[2]].map(|v| (v + 0.0).to_bits());
            *known.entry(key).or_insert_with(|| {
                decal.positions.push(p);
                decal.normals.push(n);
                let [x, y, _] = corner.inside;
                decal.uvs.push([0.5 + 0.5 * x, 0.5 - 0.5 * y]);
                decal.positions.len() as u32 - 1
            })
        };
        for t in near {
            let corners = self.mesh.triangle(t as usize);
            let facing = normalize(area_normal(corners));
            if length(facing) == 0.0 || dot(facing, self.normal) < self.least {
                continue;
            }
            let vertices = self.mesh.indices[t as usize];
            let piece = self.clip([0, 1, 2].map(|k| {
                let away = sub(corners[k], self.center);
                let normals = self.mesh.normals.as_ref();
                Corner {
                    inside: self.axes.map(|axis| dot(axis, away)),
                    at: corners[k],
                    normal: normals.map_or(facing, |n| n[vertices[k] as usize]),
                }
            }));
            let piece: Vec<u32> = piece.iter().map(|c| index(c, &mut decal)).collect();
            for k in 2..piece.len() {
                let [a, b, c] = [piece[0], piece[k - 1], piece[k]];
                if a != b && b != c && c != a {
                    decal.triangles.push([a, b, c]);
                    decal.source.push(t);
                }
            }
        }
        decal
    }

    /// Cuts off what is outside of each of the six sides.
    fn clip(&self, triangle: [Corner; 3]) -> Vec<Corner> {
        let mut piece = triangle.to_vec();
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let out = |c: &Corner| side * c.inside[axis] - 1.0;
                let mut rest = Vec::with_capacity(piece.len() + 1);
                for (i, a) in piece.iter().enumerate() {
                    let b = &piece[(i + 1) % piece.len()];
                    if out(a) <= 0.0 {
                        rest.push(*a);
                    }
                    if (out(a) < 0.0 && out(b) > 0.0) || (out(a) > 0.0 && out(b) < 0.0) {
                        // Two neighbors run along their edge in opposite directions, and must still
                        // cut it at exactly the same place.
                        let (from, to) = if a.at < b.at { (a, b) } else { (b, a) };
                        let mut cut = Corner::between(from, to, out(from) / (out(from) - out(to)));
                        cut.inside[axis] = side;
                        rest.push(cut);
                    }
                }
                piece = rest;
            }
        }
        piece
    }
}

impl Corner {
    fn between(a: &Self, b: &Self, t: f32) -> Self {
        Self {
            inside: lerp(a.inside, b.inside, t),
            at: lerp(a.at, b.at, t),
            normal: normalize(lerp(a.normal, b.normal, t)),
        }
    }
}
