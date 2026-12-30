//! From a cloud of points to a closed surface.
//!
//! A scanner measures points, but not how they belong together. The way from there to triangles:
//!
//! 1. [`PointCloud`] fits a small plane to the neighbors of each point. The direction in which they
//!    are spread the least is the normal, but it may point in or out.
//! 2. A tree that grows from neighbor to neighbor turns all normals to the same side.
//! 3. [`poisson_field`] finds the function whose slopes fit the normals best. It is about 1 inside
//!    and 0 outside, and it also has values where there are no points at all.
//! 4. [`GridField::surface`] puts triangles where this function has the value in the middle.
//!
//! [`plane_field`] is the older and simpler way for step 3: the distance to the nearest of the small
//! planes. It knows nothing where there are no points, so holes stay open.
//!
//! Everything before the triangles also works for points on a curve in the plane, with `D` = 2.
//!
//! Hoppe, DeRose, Duchamp, McDonald and Stuetzle, *Surface reconstruction from unorganized points*,
//! 1992, for the planes and the tree. Kazhdan, Bolitho and Hoppe, *Poisson surface reconstruction*,
//! 2006, for the function.

use crate::{isosurface, GeometryError, TriMesh};
use collision::Aabb;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::PI;
use std::ops::Range;

/// The axis that is up. The highest point of a shape shows which side is outside.
const UP: usize = 1;

/// How far a point spreads its normal: at least this many distances to its neighbors, so that
/// there are no gaps between them, and this many cells, so that the grid does not show.
const SPREAD: [f32; 2] = [1.5, 1.5];

/// Rounds of multigrid. Each makes the error about eight times smaller.
const ROUNDS: usize = 5;

/// A plane through the neighbors of a point, or a line for points on a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane<const D: usize> {
    /// Mean of the neighbors.
    pub center: [f32; D],
    /// Directions at right angles, from the one with the least spread to the one with the most. The
    /// first one is the normal.
    pub axes: [[f32; D]; D],
    /// Mean square of the distance to the center along each axis.
    pub spread: [f32; D],
    /// Size of the piece of surface that belongs to the point.
    pub area: f32,
}

impl<const D: usize> Plane<D> {
    /// The direction in which the neighbors are spread the least.
    #[must_use]
    pub fn normal(&self) -> [f32; D] {
        self.axes[0]
    }

    /// Turns the normal around.
    pub fn flip(&mut self) {
        self.axes[0] = self.axes[0].map(|v| -v);
    }

    /// About how far away the next points are.
    fn spacing(&self) -> f32 {
        self.area.powf(1.0 / (D - 1) as f32)
    }
}

/// Points of a surface with a normal for each, which all point to the same side.
///
/// # Examples
///
/// ```
/// use geometry::reconstruct::PointCloud;
/// use geometry::TriMesh;
/// let ball = TriMesh::icosphere(1.0, 3);
/// let cloud = PointCloud::new(ball.positions, 10).unwrap();
/// for (p, plane) in cloud.points().iter().zip(&cloud.planes) {
///     let out: f32 = (0..3).map(|k| p[k] * plane.normal()[k]).sum();
///     assert!(out > 0.99);
/// }
/// ```
#[derive(Clone, Debug)]
pub struct PointCloud<const D: usize> {
    points: Vec<[f32; D]>,
    /// The points as a tree: the middle one of a range splits it, along one axis after the other.
    order: Vec<u32>,
    neighbors: Vec<u32>,
    per_point: usize,
    /// The plane at each point.
    pub planes: Vec<Plane<D>>,
    tree: Vec<[u32; 2]>,
}

impl<const D: usize> PointCloud<D> {
    /// Finds the normal of every point from `neighbors` points, itself included.
    ///
    /// Few neighbors follow the noise, and many of them round off the edges. About 10 to 20 are
    /// good for a scan.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` if there are fewer points than neighbors, and
    /// `GeometryError::InvalidParameter` if `neighbors` is not more than `D` or a point is not
    /// finite.
    pub fn new(points: Vec<[f32; D]>, neighbors: usize) -> Result<Self, GeometryError> {
        if neighbors <= D || !points.as_flattened().iter().all(|v| v.is_finite()) {
            return Err(GeometryError::InvalidParameter(format!(
                "a normal needs more than {D} neighbors, and points that are finite"
            )));
        }
        if points.len() < neighbors {
            return Err(GeometryError::EmptyInput);
        }
        let mut order: Vec<u32> = (0..points.len() as u32).collect();
        split(&points, &mut order, 0);
        let mut cloud = Self {
            order,
            neighbors: Vec::with_capacity(points.len() * neighbors),
            per_point: neighbors,
            planes: Vec::with_capacity(points.len()),
            tree: Vec::with_capacity(points.len()),
            points,
        };
        for i in 0..cloud.points.len() {
            let near = cloud.nearest(cloud.points[i], neighbors, f32::INFINITY);
            cloud.neighbors.extend(near.iter().map(|&(_, j)| j));
            cloud.planes.push(cloud.fit(&near));
        }
        cloud.agree();
        Ok(cloud)
    }

    /// The points, in the order in which they came.
    #[must_use]
    pub fn points(&self) -> &[[f32; D]] {
        &self.points
    }

    /// The points that made the plane of point `i`, from the closest one, which is `i` itself.
    #[must_use]
    pub fn neighbors(&self, i: usize) -> &[u32] {
        &self.neighbors[i * self.per_point..][..self.per_point]
    }

    /// How the normals were turned to the same side: the point that told it and the point that
    /// learned it, in this order. A point that starts a tree has itself.
    #[must_use]
    pub fn tree(&self) -> &[[u32; 2]] {
        &self.tree
    }

    /// The closest points to a place with their distances, at most `count` and nearer than `reach`.
    #[must_use]
    pub fn nearest(&self, place: [f32; D], count: usize, reach: f32) -> Vec<(f32, u32)> {
        let mut search = Search {
            cloud: self,
            place,
            count,
            reach: reach * reach,
            found: Vec::with_capacity(count + 1),
        };
        search.look(0..self.order.len(), 0);
        let found = search.found.into_iter();
        found.map(|(square, i)| (square.sqrt(), i)).collect()
    }

    /// The plane that fits a group of points best. The last one is the farthest.
    fn fit(&self, group: &[(f32, u32)]) -> Plane<D> {
        let count = group.len() as f64;
        let points = || {
            let place = |&(_, i): &(f32, u32)| self.points[i as usize].map(f64::from);
            group.iter().map(place)
        };
        let mut center = [0.0; D];
        points().for_each(|p| (0..D).for_each(|k| center[k] += p[k] / count));
        let mut covariance = [[0.0; D]; D];
        for p in points() {
            for (i, row) in covariance.iter_mut().enumerate() {
                for (j, v) in row.iter_mut().enumerate() {
                    *v += (p[i] - center[i]) * (p[j] - center[j]) / count;
                }
            }
        }
        let (spread, axes) = principal_axes(covariance);
        // The others share a disk around the point, or a piece of a curve.
        let reach = group.last().map_or(0.0, |&(far, _)| far);
        let disk = if D == 2 {
            2.0 * reach
        } else {
            PI * reach * reach
        };
        Plane {
            center: center.map(|v| v as f32),
            axes: axes.map(|axis| axis.map(|v| v as f32)),
            spread: spread.map(|v| v as f32),
            area: disk / (group.len() - 1) as f32,
        }
    }

    /// Turns the normals to the same side, from one point to the next.
    ///
    /// The highest point has a normal that points up. From there, a tree always grows to the point
    /// whose plane differs least from the one next to it (Prim, 1957), and the new normal is turned
    /// so that both agree. This way, the tree goes around sharp edges as long as it can.
    fn agree(&mut self) {
        let mut links = vec![Vec::new(); self.points.len()];
        for i in 0..self.points.len() {
            for &j in &self.neighbors(i)[1..] {
                links[i].push(j);
                links[j as usize].push(i as u32);
            }
        }
        let mut starts: Vec<u32> = (0..self.points.len() as u32).collect();
        let height = |i: &u32| self.points[*i as usize][UP];
        starts.sort_unstable_by(|a, b| height(b).total_cmp(&height(a)));
        let mut seen = vec![false; self.points.len()];
        let mut open = BinaryHeap::new();
        // A part that no neighbor connects with the rest starts a tree of its own.
        for start in starts {
            open.push((Reverse(0), start, start));
            while let Some((_, i, from)) = open.pop() {
                if std::mem::replace(&mut seen[i as usize], true) {
                    continue;
                }
                let normal = self.planes[i as usize].normal();
                let agrees = if i == from {
                    normal[UP]
                } else {
                    dot(normal, self.planes[from as usize].normal())
                };
                if agrees < 0.0 {
                    self.planes[i as usize].flip();
                }
                self.tree.push([from, i]);
                for &j in links[i as usize].iter().filter(|&&j| !seen[j as usize]) {
                    let same = dot(normal, self.planes[j as usize].normal()).abs();
                    let differs = (1e6 * (1.0 - same).max(0.0)) as u32;
                    open.push((Reverse(differs), j, i));
                }
            }
        }
    }
}

/// Looks for the closest points to a place.
struct Search<'a, const D: usize> {
    cloud: &'a PointCloud<D>,
    place: [f32; D],
    count: usize,
    /// Only points nearer than this are of interest. It is a square, as all distances here.
    reach: f32,
    found: Vec<(f32, u32)>,
}

impl<const D: usize> Search<'_, D> {
    /// Looks through a part of the tree, which is split along `axis`.
    fn look(&mut self, range: Range<usize>, axis: usize) {
        if range.is_empty() {
            return;
        }
        let middle = range.start + range.len() / 2;
        let i = self.cloud.order[middle];
        let p = self.cloud.points[i as usize];
        let far: f32 = (0..D).map(|k| (p[k] - self.place[k]).powi(2)).sum();
        if far < self.reach {
            let slot = self.found.partition_point(|&(d, _)| d <= far);
            self.found.insert(slot, (far, i));
            self.found.truncate(self.count);
            if self.found.len() == self.count {
                self.reach = self.found.last().map_or(0.0, |&(last, _)| last);
            }
        }
        let beyond = self.place[axis] - p[axis];
        let (low, high) = (range.start..middle, middle + 1..range.end);
        let (near, other) = if beyond < 0.0 {
            (low, high)
        } else {
            (high, low)
        };
        let next = (axis + 1) % D;
        self.look(near, next);
        if beyond * beyond < self.reach {
            self.look(other, next);
        }
    }
}

fn dot<const D: usize>(a: [f32; D], b: [f32; D]) -> f32 {
    (0..D).map(|k| a[k] * b[k]).sum()
}

/// Puts the middle point in the middle and the lower ones before it, again and again.
fn split<const D: usize>(points: &[[f32; D]], order: &mut [u32], axis: usize) {
    if order.len() < 2 {
        return;
    }
    let key = |i: &u32| points[*i as usize][axis];
    let middle = order.len() / 2;
    let (low, _, high) = order.select_nth_unstable_by(middle, |a, b| key(a).total_cmp(&key(b)));
    split(points, low, (axis + 1) % D);
    split(points, high, (axis + 1) % D);
}

/// Eigenvalues of a symmetric matrix from small to large, and an eigenvector for each.
///
/// Turns two axes at a time, so that the number that connects them becomes zero (Jacobi, 1846).
fn principal_axes<const D: usize>(mut m: [[f64; D]; D]) -> ([f64; D], [[f64; D]; D]) {
    let mut axes: [[f64; D]; D] =
        std::array::from_fn(|i| std::array::from_fn(|j| f64::from(u8::from(i == j))));
    let turn = |(a, b): (f64, f64), sin: f64, cos: f64| (cos * a - sin * b, sin * a + cos * b);
    // The numbers next to the diagonal shrink faster and faster, so this is more than enough.
    for _ in 0..8 {
        for p in 0..D {
            for q in p + 1..D {
                if m[p][q] == 0.0 {
                    continue;
                }
                let ratio = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
                let tan = ratio.signum() / (ratio.abs() + ratio.hypot(1.0));
                let cos = 1.0 / tan.hypot(1.0);
                let sin = tan * cos;
                for row in &mut m {
                    (row[p], row[q]) = turn((row[p], row[q]), sin, cos);
                }
                for k in 0..D {
                    (m[p][k], m[q][k]) = turn((m[p][k], m[q][k]), sin, cos);
                    (axes[p][k], axes[q][k]) = turn((axes[p][k], axes[q][k]), sin, cos);
                }
            }
        }
    }
    let mut order: [usize; D] = std::array::from_fn(|k| k);
    order.sort_by(|&a, &b| m[a][a].total_cmp(&m[b][b]));
    (order.map(|k| m[k][k].max(0.0)), order.map(|k| axes[k]))
}

/// Numbers at the corners of a grid of cubes, or of squares in the plane.
///
/// Where the number is higher than `level` is inside. A number can also be missing (NaN).
#[derive(Clone, Debug, PartialEq)]
pub struct GridField<const D: usize> {
    /// The corner with the lowest coordinates.
    pub min: [f32; D],
    /// Side of a cell.
    pub cell: f32,
    /// Cells along each axis. There is one corner more.
    pub cells: [usize; D],
    /// The numbers. The first axis runs fastest.
    pub values: Vec<f32>,
    /// The value on the surface.
    pub level: f32,
}

impl<const D: usize> GridField<D> {
    /// A grid of zeros, with at least 2 cells along each axis.
    ///
    /// [`poisson_field`] halves the grid as long as all numbers of cells are even, so multiples of 8
    /// are best.
    #[must_use]
    pub fn new(min: [f32; D], cell: f32, cells: [usize; D]) -> Self {
        let cells = cells.map(|n| n.max(2));
        Self {
            min,
            cell,
            cells,
            values: vec![0.0; cells.iter().map(|n| n + 1).product()],
            level: 0.0,
        }
    }

    /// A grid of zeros around the points. It has `cells` cells along its longest side, rounded up
    /// to a multiple of 8.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if `cells` is not from 8 to 128, or if all points
    /// are at one place.
    pub fn around(cloud: &PointCloud<D>, cells: usize) -> Result<Self, GeometryError> {
        let pick = |k: usize, f: fn(f32, f32) -> f32| {
            cloud.points.iter().map(|p| p[k]).reduce(f).unwrap_or(0.0)
        };
        let low: [f32; D] = std::array::from_fn(|k| pick(k, f32::min));
        let size: [f32; D] = std::array::from_fn(|k| pick(k, f32::max) - low[k]);
        let longest = size.into_iter().fold(0.0, f32::max);
        if !(8..=128).contains(&cells) || longest <= 0.0 {
            return Err(GeometryError::InvalidParameter(
                "the grid needs 8 to 128 cells, and points at more than one place".to_string(),
            ));
        }
        // Free space on each side, so that the border is outside.
        let free = 0.15 * longest;
        let cell = (longest + 2.0 * free) / cells.next_multiple_of(8) as f32;
        let cells = size.map(|side| {
            let count = ((side + 2.0 * free) / cell - 1e-3).ceil() as usize;
            count.next_multiple_of(8)
        });
        let min = std::array::from_fn(|k| low[k] + 0.5 * (size[k] - cells[k] as f32 * cell));
        Ok(Self::new(min, cell, cells))
    }

    /// Position of a corner.
    #[must_use]
    pub fn place(&self, corner: [usize; D]) -> [f32; D] {
        std::array::from_fn(|k| self.min[k] + corner[k] as f32 * self.cell)
    }

    /// Value at any place in the grid, from the corners of the cell around it.
    #[must_use]
    pub fn value(&self, place: [f32; D]) -> f32 {
        let at: [f32; D] = std::array::from_fn(|k| (place[k] - self.min[k]) / self.cell);
        let low: [usize; D] =
            std::array::from_fn(|k| (at[k].max(0.0) as usize).min(self.cells[k] - 1));
        let step = strides(self.cells);
        let corner = |bits: usize| {
            let (mut weight, mut index) = (1.0, 0);
            for k in 0..D {
                let part = (at[k] - low[k] as f32).clamp(0.0, 1.0);
                let far = bits >> k & 1;
                weight *= if far == 1 { part } else { 1.0 - part };
                index += (low[k] + far) * step[k];
            }
            weight * self.values[index]
        };
        (0..1 << D).map(corner).sum()
    }
}

impl GridField<3> {
    /// Triangles where the numbers go through `level`, by marching cubes. There are none next to a
    /// missing number, so the mesh has a border there.
    #[must_use]
    pub fn surface(&self) -> TriMesh {
        let bounds = Aabb::new(self.min, self.place(self.cells));
        let step = strides(self.cells);
        let mut mesh = isosurface(&bounds, self.cells, |p| {
            let corner = |k: usize| ((p[k] - self.min[k]) / self.cell).round() as usize;
            self.level - self.values[(0..3).map(|k| corner(k) * step[k]).sum::<usize>()]
        });
        // A point next to a missing number has no place.
        let known: Vec<bool> = mesh.positions.iter().map(|p| p[0].is_finite()).collect();
        if known.contains(&false) {
            mesh.indices
                .retain(|t| t.iter().all(|&v| known[v as usize]));
            mesh = mesh.welded();
        }
        mesh
    }
}

/// How far apart the numbers of two neighbors along each axis are in memory.
fn strides<const D: usize>(cells: [usize; D]) -> [usize; D] {
    let mut step = [1; D];
    for k in 1..D {
        step[k] = step[k - 1] * (cells[k - 1] + 1);
    }
    step
}

/// Calls `visit` for every corner from `low` to `high`, both included. The first axis runs fastest.
fn each_corner<const D: usize>(
    low: [usize; D],
    high: [usize; D],
    mut visit: impl FnMut([usize; D]),
) {
    if (0..D).any(|k| low[k] > high[k]) {
        return;
    }
    let mut at = low;
    loop {
        visit(at);
        let Some(k) = (0..D).find(|&k| at[k] < high[k]) else {
            return;
        };
        at[..k].copy_from_slice(&low[..k]);
        at[k] += 1;
    }
}

/// How deep each corner of the grid is below the nearest of the small planes. The number is missing
/// if no point is near.
#[must_use]
pub fn plane_field<const D: usize>(cloud: &PointCloud<D>, grid: GridField<D>) -> GridField<D> {
    let mut field = grid;
    let spacing = cloud.planes.iter().map(Plane::spacing).sum::<f32>() / cloud.planes.len() as f32;
    // Far enough to get from point to point, and through a cell.
    let reach = (2.0 * spacing).max(1.8 * field.cell);
    let mut values = Vec::with_capacity(field.values.len());
    each_corner([0; D], field.cells, |corner| {
        let place = field.place(corner);
        let near = cloud.nearest(place, 1, reach);
        values.push(near.first().map_or(f32::NAN, |&(_, i)| {
            let plane = &cloud.planes[i as usize];
            let up = std::array::from_fn(|k| plane.center[k] - place[k]);
            dot(up, plane.normal())
        }));
    });
    field.values = values;
    field.level = 0.0;
    field
}

/// The function that is about 1 inside and 0 outside, and whose slopes fit the normals best.
///
/// At the surface, such a function falls from 1 to 0 in the direction of the normal. So the points
/// say how much it should change along each edge of the grid near them, see [`wanted_changes`], and
/// that it should not change anywhere else. No function fits everywhere. The one with the smallest
/// sum of squared errors solves a Poisson equation. On the border of the grid, it is 0.
#[must_use]
pub fn poisson_field<const D: usize>(cloud: &PointCloud<D>, grid: GridField<D>) -> GridField<D> {
    let mut field = grid;
    let mut grids = vec![Grid::new(field.cells)];
    while let Some(coarse) = grids.last().and_then(Grid::halved) {
        grids.push(coarse);
    }
    let Grid { source, step, .. } = &mut grids[0];
    for (i, change) in wanted_changes(cloud, &field).into_iter().enumerate() {
        for k in (0..D).filter(|&k| change[k] != 0.0) {
            source[i] -= change[k];
            source[i + step[k]] += change[k];
        }
    }
    for _ in 0..ROUNDS {
        improve(&mut grids);
    }
    field.values = std::mem::take(&mut grids[0].u);
    // The surface is where the points are, on average.
    let (mut sum, mut total) = (0.0, 0.0);
    for (&p, plane) in cloud.points.iter().zip(&cloud.planes) {
        sum += plane.area * field.value(p);
        total += plane.area;
    }
    field.level = sum / total;
    field
}

/// How much the function of [`poisson_field`] should rise from each corner of the grid to the next
/// one along each axis.
///
/// Each point stands for a piece of the surface, and it spreads its wish to the edges around it.
#[must_use]
pub fn wanted_changes<const D: usize>(cloud: &PointCloud<D>, grid: &GridField<D>) -> Vec<[f32; D]> {
    let step = strides(grid.cells);
    let mut changes = vec![[0.0; D]; grid.values.len()];
    for (p, plane) in cloud.points.iter().zip(&cloud.planes) {
        let reach = (SPREAD[0] * plane.spacing() / grid.cell).max(SPREAD[1]);
        let pieces = plane.area / grid.cell.powi(D as i32 - 1);
        for (axis, along) in plane.normal().into_iter().enumerate() {
            // The middle of an edge along this axis is half a cell further than its corner.
            let at: [f32; D] = std::array::from_fn(|k| {
                (p[k] - grid.min[k]) / grid.cell - if k == axis { 0.5 } else { 0.0 }
            });
            let low = at.map(|v| (v - reach).max(0.0).ceil() as usize);
            let high: [usize; D] = std::array::from_fn(|k| {
                let last = grid.cells[k] - usize::from(k == axis);
                ((at[k] + reach).max(0.0) as usize).min(last)
            });
            let weight = |k: usize, i: usize| (1.0 - (i as f32 - at[k]).abs() / reach).max(0.0);
            let total: f32 = (0..D)
                .map(|k| (low[k]..=high[k]).map(|i| weight(k, i)).sum::<f32>())
                .product();
            let wish = -along * pieces / total.max(f32::MIN_POSITIVE);
            each_corner(low, high, |corner| {
                let index: usize = (0..D).map(|k| corner[k] * step[k]).sum();
                let share: f32 = (0..D).map(|k| weight(k, corner[k])).product();
                changes[index][axis] += wish * share;
            });
        }
    }
    changes
}

/// One of the grids of the multigrid method, from fine to coarse. Its border stays zero.
///
/// `algorithms::fields::multigrid` explains the method, for a square.
struct Grid<const D: usize> {
    cells: [usize; D],
    step: [usize; D],
    /// First free corner of each row.
    rows: Vec<usize>,
    u: Vec<f32>,
    source: Vec<f32>,
    rest: Vec<f32>,
}

impl<const D: usize> Grid<D> {
    fn new(cells: [usize; D]) -> Self {
        let step = strides(cells);
        let mut rows = Vec::new();
        let mut last = cells.map(|n| n - 1);
        last[0] = 1;
        each_corner([1; D], last, |at| {
            rows.push((0..D).map(|k| at[k] * step[k]).sum());
        });
        let zeros = vec![0.0; cells.iter().map(|n| n + 1).product()];
        Self {
            cells,
            step,
            rows,
            u: zeros.clone(),
            source: zeros.clone(),
            rest: zeros,
        }
    }

    /// The same space with cells that are twice as large.
    fn halved(&self) -> Option<Self> {
        let fits = self.cells.iter().all(|n| n % 2 == 0 && *n > 2);
        fits.then(|| Self::new(self.cells.map(|n| n / 2)))
    }

    /// Sum of the neighbors of a free corner.
    #[inline]
    fn around(&self, i: usize) -> f32 {
        self.step
            .iter()
            .map(|s| self.u[i - s] + self.u[i + s])
            .sum()
    }

    /// Gives every free corner the value that fits to its neighbors, one after the other.
    fn smooth(&mut self, passes: usize) {
        for _ in 0..passes {
            for row in 0..self.rows.len() {
                for i in self.rows[row]..self.rows[row] + self.cells[0] - 1 {
                    self.u[i] = (self.source[i] + self.around(i)) / (2 * D) as f32;
                }
            }
        }
    }

    /// Writes what is missing in the equation of each free corner to `rest`.
    fn find_rest(&mut self) {
        for row in 0..self.rows.len() {
            for i in self.rows[row]..self.rows[row] + self.cells[0] - 1 {
                self.rest[i] = self.source[i] + self.around(i) - (2 * D) as f32 * self.u[i];
            }
        }
    }

    /// Calls `visit(fine, coarse)` with each free corner of this grid and the 2ᴰ corners of a
    /// coarser one next to it. A corner that lies between fewer of them has some more than once.
    fn each_pair(&self, coarse: [usize; D], mut visit: impl FnMut(usize, usize)) {
        let mut last = self.cells.map(|n| n - 1);
        last[0] = 1;
        each_corner([1; D], last, |at| {
            let row: usize = (1..D).map(|k| at[k] * self.step[k]).sum();
            for bits in 0..1 << (D - 1) {
                let near = |k: usize| (at[k] + (bits >> (k - 1) & 1)) / 2 * coarse[k];
                let other: usize = (1..D).map(near).sum();
                for x in 1..self.cells[0] {
                    visit(row + x, other + x / 2);
                    visit(row + x, other + x.div_ceil(2));
                }
            }
        });
    }
}

/// Makes the error of the first grid smaller, with the help of the coarser ones: what is left after
/// two passes is smooth, so a coarse grid can find the correction.
fn improve<const D: usize>(grids: &mut [Grid<D>]) {
    let Some((fine, others)) = grids.split_first_mut() else {
        return;
    };
    let Some(coarse) = others.first_mut() else {
        fine.smooth(24);
        return;
    };
    fine.smooth(2);
    fine.find_rest();
    let step = coarse.step;
    coarse.u.fill(0.0);
    coarse.source.fill(0.0);
    // The mean of what is missing around a coarse corner, times 4 for sides that are twice as long.
    let share = 4.0 / (1 << (2 * D)) as f32;
    fine.each_pair(step, |i, j| coarse.source[j] += share * fine.rest[i]);
    improve(others);
    let part = 1.0 / (1 << D) as f32;
    let mut corrected = std::mem::take(&mut fine.u);
    fine.each_pair(step, |i, j| corrected[i] += part * others[0].u[j]);
    fine.u = corrected;
    fine.smooth(2);
}

/// A closed mesh through the points of a scan: [`PointCloud::new`], [`poisson_field`] and
/// [`GridField::surface`] together.
///
/// `neighbors` is the number of points for each normal. `cells` is the number of grid cells along
/// the longest side, and a detail that is smaller than a cell gets lost.
///
/// # Examples
///
/// ```
/// use geometry::{reconstruct_surface, topology::Topology, TriMesh};
/// let ring = TriMesh::torus(1.0, 0.4, 48, 20);
/// let mesh = reconstruct_surface(&ring.positions, 12, 32).unwrap();
/// assert!(mesh.is_closed());
/// assert_eq!(Topology::of(&mesh).unwrap().genus(), 1);
/// ```
///
/// # Errors
/// The same as [`PointCloud::new`] and [`GridField::around`].
pub fn reconstruct_surface(
    points: &[[f32; 3]],
    neighbors: usize,
    cells: usize,
) -> Result<TriMesh, GeometryError> {
    let cloud = PointCloud::new(points.to_vec(), neighbors)?;
    let grid = GridField::around(&cloud, cells)?;
    Ok(poisson_field(&cloud, grid).surface())
}
