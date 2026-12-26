//! Boolean operations on solids without any rounding error.
//!
//! Cutting meshes fails when a rounded number puts a point on the wrong side of a plane: the next
//! decision then contradicts the first one, and the surface gets a hole. The kernel in this module
//! never computes the position of a new corner. It keeps the planes of the input, with whole
//! numbers, and describes every corner as the place where three of them cross. All decisions are
//! signs of sums that fit into 256 bits, so they are always right. Faces in the same plane need no
//! special treatment, and a corner after a hundred cuts needs no more bits than after the first,
//! because cutting never makes a new plane.
//!
//! The parts, from the bottom up: [`Int256`] is the integer, [`Plane`] and [`Point`] ask on which
//! side of a plane a point is, `cut` divides the faces and finds out which parts belong to the
//! result, and `export` turns the result into triangles. Only this last step rounds.
//!
//! The idea to store planes instead of corners is from Sugihara and Iri (1989), and Bernstein and
//! Fussell (2009) used it for boolean operations. Fixed sizes for the integers, cutting only where
//! the surfaces cross, and winding numbers are described by Trettner, Nehring-Wirxel and Kobbelt:
//! EMBER: Exact Mesh Booleans via Efficient and Robust Local Arrangements (SIGGRAPH 2022).

mod cut;
mod export;
mod int256;
mod plane;

pub use int256::Int256;
pub use plane::{bits_needed, side_of_line, Plane, Point, LARGEST};

use crate::hash::FastMap;
use crate::{CsgOp, GeometryError, TriMesh};

/// Combines two closed meshes without rounding errors in between. Input and output are rounded: the
/// corners of the meshes go to the next point of a grid with 2²⁷ steps along the longest side.
///
/// For more than one operation, use [`ExactSolid`], which rounds only at the start and at the end.
///
/// # Examples
///
/// ```
/// use geometry::{exact::exact_boolean, CsgOp, TriMesh};
/// let block = TriMesh::cuboid([1.0; 3]);
/// // The tool ends exactly at three sides of the block.
/// let tool = TriMesh::cuboid([0.5; 3]).map_positions(|p| p.map(|v| v + 0.5));
/// let rest = exact_boolean(&block, &tool, CsgOp::Difference)?;
/// assert!(rest.is_closed());
/// assert_eq!(rest.volume(), 7.0);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
///
/// # Errors
/// The same as for [`ExactGrid::around`] and [`ExactSolid::new`].
pub fn exact_boolean(a: &TriMesh, b: &TriMesh, op: CsgOp) -> Result<TriMesh, GeometryError> {
    let grid = ExactGrid::around(&[a, b])?;
    let [a, b] = [ExactSolid::new(a, &grid)?, ExactSolid::new(b, &grid)?];
    Ok(a.combine(&b, op)?.to_mesh())
}

/// The grid that holds the corners of all input meshes: a cube with 2²⁷ steps along each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExactGrid {
    middle: [f64; 3],
    step: f64,
}

impl ExactGrid {
    /// A grid from `middle - radius` to `middle + radius` along all three axes.
    ///
    /// The step is a power of two, so corners with short binary fractions are not rounded at all.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if a number is not finite or if `radius` is not
    /// above zero.
    pub fn new(middle: [f32; 3], radius: f32) -> Result<Self, GeometryError> {
        if !(radius > 0.0 && radius.is_finite() && middle.iter().all(|v| v.is_finite())) {
            return Err(GeometryError::InvalidParameter(
                "a grid needs a finite middle and a radius above zero".to_string(),
            ));
        }
        let (middle, radius) = (middle.map(f64::from), f64::from(radius));
        let mut step = (radius / f64::from(LARGEST)).log2().floor().exp2();
        loop {
            // The middle goes to a multiple of the step, which takes up to half a step of room.
            let rounded = middle.map(|v| (v / step).round() * step);
            let moved = (0..3).map(|k| (middle[k] - rounded[k]).abs());
            if moved.fold(0.0, f64::max) + radius <= f64::from(LARGEST) * step {
                return Ok(Self {
                    middle: rounded,
                    step,
                });
            }
            step *= 2.0;
        }
    }

    /// The smallest grid that has room for all these meshes.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` if there is no vertex, and
    /// `GeometryError::InvalidParameter` if a position is not finite or all are the same.
    pub fn around(meshes: &[&TriMesh]) -> Result<Self, GeometryError> {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut finite = true;
        for p in meshes.iter().flat_map(|mesh| &mesh.positions) {
            for k in 0..3 {
                finite &= p[k].is_finite();
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        if !finite {
            return Err(GeometryError::InvalidParameter(
                "a position is not finite".to_string(),
            ));
        }
        if low[0] > high[0] {
            return Err(GeometryError::EmptyInput);
        }
        let middle = [0, 1, 2].map(|k| 0.5 * low[k] + 0.5 * high[k]);
        let radius = (0..3)
            .map(|k| (high[k] - middle[k]).max(middle[k] - low[k]))
            .fold(0.0, f32::max);
        Self::new(middle, radius)
    }

    /// The distance between two points of the grid that are next to each other.
    #[must_use]
    pub fn step(&self) -> f64 {
        self.step
    }

    /// The closest point of the grid, or `None` if the position is outside.
    #[must_use]
    pub fn snap(&self, position: [f32; 3]) -> Option<[i32; 3]> {
        let at = [0, 1, 2].map(|k| ((f64::from(position[k]) - self.middle[k]) / self.step).round());
        at.iter()
            .all(|v| v.abs() <= f64::from(LARGEST))
            .then(|| at.map(|v| v as i32))
    }

    fn position(&self, near: [f64; 3]) -> [f32; 3] {
        [0, 1, 2].map(|k| (self.middle[k] + near[k] * self.step) as f32)
    }
}

/// A solid with flat, convex faces. Its planes have whole numbers, and its corners are exact.
///
/// # Examples
///
/// Cutting a piece off and glueing it back gives exactly the same solid. The two solids differ
/// nowhere, so nothing is left if one is taken away from the other.
///
/// ```
/// use geometry::exact::{ExactGrid, ExactSolid};
/// use geometry::{CsgOp, TriMesh};
/// let grid = ExactGrid::new([0.0; 3], 2.0)?;
/// let ball = ExactSolid::new(&TriMesh::icosphere(1.0, 2), &grid)?;
/// let tool = ExactSolid::new(&TriMesh::torus(1.0, 0.4, 24, 12), &grid)?;
/// let rest = ball.combine(&tool, CsgOp::Difference)?;
/// let piece = ball.combine(&tool, CsgOp::Intersection)?;
/// let glued = rest.combine(&piece, CsgOp::Union)?;
/// assert!(glued.combine(&ball, CsgOp::Difference)?.is_empty());
/// assert!(ball.combine(&glued, CsgOp::Difference)?.is_empty());
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Debug)]
pub struct ExactSolid {
    grid: ExactGrid,
    planes: Vec<Plane>,
    points: Vec<Point>,
    faces: Vec<Face>,
    /// The corners of all faces, one face after the other.
    corners: Vec<Corner>,
}

/// A convex polygon. Seen from the front of its plane, its corners run counter-clockwise.
#[derive(Clone, Copy, Debug)]
struct Face {
    plane: u32,
    /// Its corners are this one and the next `count - 1`.
    first: u32,
    count: u32,
}

/// A corner of a face, and the side from there to the next corner.
#[derive(Clone, Copy, Debug)]
struct Corner {
    point: u32,
    /// A plane through the side. The face is in front of it.
    side: u32,
}

impl ExactSolid {
    /// Puts the corners of a closed mesh on the grid. A mesh that is inside out is turned.
    ///
    /// The surface must not cross itself. That is not checked, and the results are wrong around
    /// such a place.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` for a mesh without triangles,
    /// `GeometryError::InvalidTopology` if a triangle has a vertex that does not exist,
    /// `GeometryError::InvalidParameter` if a corner is outside of the grid, and
    /// `GeometryError::NonManifold` if the mesh is not closed.
    pub fn new(mesh: &TriMesh, grid: &ExactGrid) -> Result<Self, GeometryError> {
        if mesh.indices.is_empty() {
            return Err(GeometryError::EmptyInput);
        }
        let mut spots: Vec<[i32; 3]> = Vec::new();
        let mut index: FastMap<[i32; 3], u32> = FastMap::default();
        let mut triangles = Vec::with_capacity(mesh.indices.len());
        for t in &mesh.indices {
            let mut corners = [0; 3];
            for (corner, &v) in corners.iter_mut().zip(t) {
                let position = *mesh.positions.get(v as usize).ok_or_else(|| {
                    GeometryError::InvalidTopology(format!("there is no vertex {v}"))
                })?;
                let spot = grid.snap(position).ok_or_else(|| {
                    GeometryError::InvalidParameter("a corner is outside of the grid".to_string())
                })?;
                *corner = *index.entry(spot).or_insert_with(|| {
                    spots.push(spot);
                    spots.len() as u32 - 1
                });
            }
            triangles.push(corners);
        }
        let open = open_sides(triangles.iter().map(|t| t.as_slice()));
        if open > 0 {
            return Err(GeometryError::NonManifold(format!(
                "the mesh is not closed, it has {open} open edges"
            )));
        }
        if volume6(&spots, &triangles) < 0 {
            triangles.iter_mut().for_each(|t| t.swap(1, 2));
        }

        let mut solid = Self::empty(*grid);
        solid.points = spots.iter().map(|&p| Point::on_grid(p)).collect();
        for t in triangles {
            let at = t.map(|v| spots[v as usize]);
            // A triangle without an area has no part in the surface. Its sides then meet others in
            // the middle, which the export takes care of.
            let Some(plane) = Plane::through(at) else {
                continue;
            };
            solid.planes.push(plane);
            let plane_index = solid.planes.len() as u32 - 1;
            let first = solid.corners.len() as u32;
            for k in 0..3 {
                let side = plane.beside_edge(at[k], at[(k + 1) % 3]);
                solid.planes.push(side);
                solid.corners.push(Corner {
                    point: t[k],
                    side: solid.planes.len() as u32 - 1,
                });
            }
            solid.faces.push(Face {
                plane: plane_index,
                first,
                count: 3,
            });
        }
        Ok(solid)
    }

    fn empty(grid: ExactGrid) -> Self {
        Self {
            grid,
            planes: Vec::new(),
            points: Vec::new(),
            faces: Vec::new(),
            corners: Vec::new(),
        }
    }

    /// `true` if there is nothing left.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    /// Number of convex faces.
    #[must_use]
    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    /// The exact corners of every face, counter-clockwise seen from outside.
    pub fn faces(&self) -> impl Iterator<Item = Vec<&Point>> + '_ {
        self.faces.iter().map(|&face| {
            self.corners_of(face)
                .iter()
                .map(|c| &self.points[c.point as usize])
                .collect()
        })
    }

    /// The volume. The corners are rounded to `f64` for it.
    #[must_use]
    pub fn volume(&self) -> f64 {
        let mut six = 0.0;
        for &face in &self.faces {
            let corners = self.corners_of(face);
            let at = |k: usize| self.points[corners[k].point as usize].near();
            let [ax, ay, az] = at(0);
            for k in 1..corners.len() - 1 {
                let ([bx, by, bz], [cx, cy, cz]) = (at(k), at(k + 1));
                six +=
                    ax * (by * cz - bz * cy) + ay * (bz * cx - bx * cz) + az * (bx * cy - by * cx);
            }
        }
        six / 6.0 * self.grid.step.powi(3)
    }

    fn corners_of(&self, face: Face) -> &[Corner] {
        &self.corners[face.first as usize..(face.first + face.count) as usize]
    }
}

/// Number of sides without a partner that runs the other way.
fn open_sides<'a>(polygons: impl Iterator<Item = &'a [u32]>) -> usize {
    let mut balance: FastMap<[u32; 2], i32> = FastMap::default();
    for polygon in polygons {
        for (k, &p) in polygon.iter().enumerate() {
            let q = polygon[(k + 1) % polygon.len()];
            *balance.entry([p.min(q), p.max(q)]).or_default() += if p < q { 1 } else { -1 };
        }
    }
    // A side from a corner to itself has no direction and does not count.
    balance
        .iter()
        .filter(|([p, q], _)| p != q)
        .map(|(_, n)| n.unsigned_abs() as usize)
        .sum()
}

/// Six times the volume, in steps of the grid. Each triangle adds less than 2⁸¹, so 2⁴⁶ of them fit.
fn volume6(spots: &[[i32; 3]], triangles: &[[u32; 3]]) -> i128 {
    triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| spots[v as usize].map(i128::from));
            a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum()
}
