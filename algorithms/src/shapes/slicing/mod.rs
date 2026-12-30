//! From a mesh to the layers of a 3D printer.
//!
//! A printer builds a part from flat layers, so a program must know what the part looks like at
//! each height. It holds a plane at that height and cuts every triangle with it. A triangle with
//! corners on both sides gives one short line. The next triangle shares an edge with it, so its
//! line starts exactly where this one ends, and all lines join to closed loops: the [`outline`].
//!
//! What comes after that depends on the printer. A [`filament`] printer draws each layer with a
//! thread of molten plastic, so it needs a path. A [`resin`] printer lights up a whole layer at
//! once, so it needs a picture. Both work on [`regions`], the areas inside of loops.
//!
//! All lengths are in millimeters.

pub mod filament;
pub mod parts;
pub mod regions;
pub mod resin;

use regions::{Chain, Loop, chains};

/// Most layers of one part.
const MOST_LAYERS: f64 = 5000.0;

/// A closed surface of triangles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    /// Corners as `[x, y, z]`, where z points up.
    pub points: Vec<[f64; 3]>,
    /// Three corners each, counterclockwise when you look at the part from outside.
    pub triangles: Vec<[usize; 3]>,
}

/// An edge of a mesh, the smaller number first. Both triangles at the edge name it the same way.
pub type Edge = [usize; 2];

/// The line where a plane cuts a triangle. The part is on its left when you look from above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// Number of the triangle.
    pub triangle: usize,
    /// The edges that the plane crosses, where the line starts and where it ends.
    pub edges: [Edge; 2],
    /// The two crossing points.
    pub ends: [[f64; 2]; 2],
}

/// The border of the part at one height.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outline {
    /// Closed loops: counterclockwise around the part, clockwise around holes.
    pub closed: Vec<Loop>,
    /// Lines that end nowhere. There are none unless the surface of the mesh has a hole.
    pub open: Vec<Loop>,
}

impl Mesh {
    /// The smallest and the largest x, y and z. Zeros if there are no points.
    #[must_use]
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        let mut points = self.points.iter();
        let Some(&first) = points.next() else {
            return [[0.0; 3]; 2];
        };
        points.fold([first, first], |[low, high], p| {
            [
                [0, 1, 2].map(|k| low[k].min(p[k])),
                [0, 1, 2].map(|k| high[k].max(p[k])),
            ]
        })
    }

    /// Volume inside of the surface. Each triangle and the origin span a tetrahedron, and those
    /// that look toward the origin count as negative.
    #[must_use]
    pub fn volume(&self) -> f64 {
        let six_times = |&corners: &[usize; 3]| {
            let [a, b, c] = corners.map(|i| self.points[i]);
            a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        };
        self.triangles.iter().map(six_times).sum::<f64>() / 6.0
    }

    /// The part turned around the x axis. It stands on z = 0, with its middle above the origin.
    #[must_use]
    pub fn tilted(&self, degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut out = self.clone();
        for p in &mut out.points {
            *p = [p[0], cos * p[1] - sin * p[2], sin * p[1] + cos * p[2]];
        }
        let [low, high] = out.bounds();
        let away = [0.5 * (low[0] + high[0]), 0.5 * (low[1] + high[1]), low[2]];
        for p in &mut out.points {
            *p = [0, 1, 2].map(|k| p[k] - away[k]);
        }
        out
    }

    /// The part turned around the z axis.
    #[must_use]
    pub fn turned(&self, degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut out = self.clone();
        for p in &mut out.points {
            *p = [cos * p[0] - sin * p[1], sin * p[0] + cos * p[1], p[2]];
        }
        out
    }
}

/// Where the plane at height `z` crosses an edge.
///
/// The corners always go into the formula in the same order, so both triangles at the edge get
/// the same point, down to the last bit.
#[must_use]
pub fn crossing(mesh: &Mesh, [a, b]: Edge, z: f64) -> [f64; 2] {
    let (p, q) = (mesh.points[a], mesh.points[b]);
    let t = (z - p[2]) / (q[2] - p[2]);
    [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
}

/// Cuts one triangle with the plane at height `z`. `None` if all of it lies on one side.
///
/// Walk around the triangle, with the outside of the part in view. One edge leads down through
/// the plane and one leads up. The line goes from the way down to the way up, and that puts the
/// part on its left. A corner exactly in the plane counts as above, so there are no special cases.
#[must_use]
pub fn cut_triangle(mesh: &Mesh, triangle: usize, z: f64) -> Option<Cut> {
    let corners = mesh.triangles[triangle];
    let below = corners.map(|i| mesh.points[i][2] < z);
    let edge_after = |k: usize| {
        let (a, b) = (corners[k], corners[(k + 1) % 3]);
        [a.min(b), a.max(b)]
    };
    let down = (0..3).find(|&k| !below[k] && below[(k + 1) % 3])?;
    let up = (0..3).find(|&k| below[k] && !below[(k + 1) % 3])?;
    let edges = [edge_after(down), edge_after(up)];
    Some(Cut {
        triangle,
        edges,
        ends: edges.map(|edge| crossing(mesh, edge, z)),
    })
}

/// Cuts all triangles with the plane at height `z`.
#[must_use]
pub fn cut(mesh: &Mesh, z: f64) -> Vec<Cut> {
    (0..mesh.triangles.len())
        .filter_map(|triangle| cut_triangle(mesh, triangle, z))
        .collect()
}

/// Finds the order in which the lines of a layer follow each other.
///
/// No distance is measured here. A line that ends on an edge of the mesh goes on with the line
/// that starts on the same edge, in the triangle on the other side.
#[must_use]
pub fn join(cuts: &[Cut]) -> Vec<Chain> {
    let edges: Vec<_> = cuts.iter().map(|cut| cut.edges).collect();
    chains(&edges)
}

/// The border of the part at height `z`: cuts all triangles and joins the lines.
///
/// # Examples
///
/// ```
/// use algorithms::shapes::slicing::{outline, parts::Part};
///
/// // The wall of the pot is a ring: one loop around it and one around the hole.
/// let ring = outline(&Part::Pot.mesh(), 15.0);
/// assert_eq!(ring.closed.len(), 2);
/// assert!(ring.open.is_empty());
/// ```
#[must_use]
pub fn outline(mesh: &Mesh, z: f64) -> Outline {
    let cuts = cut(mesh, z);
    let mut out = Outline::default();
    for chain in join(&cuts) {
        let mut points: Loop = chain.lines.iter().map(|&i| cuts[i].ends[0]).collect();
        if chain.closed {
            let points = regions::without_needless_points(&points);
            if points.len() >= 3 {
                out.closed.push(points);
            }
        } else {
            points.extend(chain.lines.last().map(|&i| cuts[i].ends[1]));
            out.open.push(points);
        }
    }
    out
}

/// The outlines of all layers, from the lowest to the highest. Each layer is cut at its middle.
///
/// # Errors
///
/// If the layers have no thickness or are too many, or if a loop does not close because the
/// surface of the mesh has a hole.
pub fn outlines(mesh: &Mesh, layer: f64) -> Result<Vec<Vec<Loop>>, SliceError> {
    let height = mesh.bounds()[1][2];
    if !(layer > 0.0 && height > 0.0 && height.is_finite()) {
        return Err(SliceError::Settings("part and layers need a height"));
    }
    if height / layer > MOST_LAYERS {
        return Err(SliceError::Settings("too many layers"));
    }
    // A rest that is thinner than half a layer cannot be printed.
    let count = (height / layer - 1e-9).round().max(1.0) as usize;
    (0..count)
        .map(|k| (k as f64 + 0.5) * layer)
        .map(|z| match outline(mesh, z) {
            Outline { closed, open } if open.is_empty() => Ok(closed),
            _ => Err(SliceError::Open { z }),
        })
        .collect()
}

/// Why a part cannot be sliced.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliceError {
    /// The surface has a hole, so the outline at this height does not close.
    Open {
        /// The height in millimeters.
        z: f64,
    },
    /// A setting makes no sense.
    Settings(&'static str),
}

impl std::fmt::Display for SliceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open { z } => write!(f, "the surface has a hole at a height of {z:.2} mm"),
            Self::Settings(problem) => f.write_str(problem),
        }
    }
}

impl std::error::Error for SliceError {}
