//! Heat on a surface, distances along it, and the shortest way between two points.
//!
//! [`HeatFlow`] lets heat spread over a triangle mesh in time steps of any size.
//! [`HeatMethod`] finds the distance of every vertex to a source with a trick: heat shows the way.
//! Let it flow for a short time, look in which direction it gets colder, and find the function that
//! grows by one per meter in this direction. That takes two sparse systems of equations, whose
//! matrices are the same for every source. They are factored once, and then each new source costs
//! a few milliseconds for some thousand vertices.
//! [`SurfacePaths`] walks from vertex to vertex and then pulls the way tight like a rope.
//!
//! Crane, Weischedel, Wardetzky: *Geodesics in Heat*, 2013, and *The Heat Method for Distance
//! Computation*, 2017. All formulas are from there. They only need the lengths of the edges, so
//! each triangle is laid out flat here, and the way it sits in space does not matter.

mod cholesky;
mod path;

pub use cholesky::{nested_dissection, SparseCholesky, SymmetricMatrix};
pub use path::{SurfacePath, SurfacePaths};

use crate::hash::FastMap;
use crate::{GeometryError, TriMesh};

type P2 = [f64; 2];
type P3 = [f64; 3];

const NONE: u32 = u32::MAX;
/// A triangle with two corners at the same place. It has no part in anything.
const COLLAPSED: [u32; 3] = [NONE; 3];

/// A point on a triangle of a mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfacePoint {
    /// Index of the triangle in the mesh.
    pub triangle: usize,
    /// Share of each corner. They add up to 1.
    pub weights: [f64; 3],
}

impl SurfacePoint {
    /// The place of a vertex, or `None` if no triangle uses it.
    #[must_use]
    pub fn at_vertex(mesh: &TriMesh, vertex: usize) -> Option<Self> {
        mesh.indices.iter().enumerate().find_map(|(triangle, t)| {
            let corner = t.iter().position(|v| *v as usize == vertex)?;
            let mut weights = [0.0; 3];
            weights[corner] = 1.0;
            Some(Self { triangle, weights })
        })
    }

    /// Where a ray first meets the front of the mesh, or `None` if it misses.
    ///
    /// Tests every triangle (Möller and Trumbore, 1997).
    #[must_use]
    pub fn under_ray(mesh: &TriMesh, origin: P3, direction: P3) -> Option<Self> {
        let mut best: Option<(f64, Self)> = None;
        for triangle in 0..mesh.num_triangles() {
            let [a, b, c] = mesh.triangle(triangle).map(|p| p.map(f64::from));
            let (ab, ac, from) = (sub(b, a), sub(c, a), sub(origin, a));
            let across = cross(direction, ac);
            let size = dot(ab, across);
            if size <= 0.0 {
                continue; // From behind, or along the triangle.
            }
            let v = dot(from, across) / size;
            let turned = cross(from, ab);
            let w = dot(direction, turned) / size;
            let far = dot(ac, turned) / size;
            let weights = [1.0 - v - w, v, w];
            let nearer = best.is_none_or(|(other, _)| far < other);
            if weights.iter().all(|w| *w >= 0.0) && far >= 0.0 && nearer {
                best = Some((far, Self { triangle, weights }));
            }
        }
        best.map(|(_, point)| point)
    }

    /// Where the point is in space.
    ///
    /// # Panics
    /// Panics if the mesh does not have the triangle.
    #[must_use]
    pub fn position(&self, mesh: &TriMesh) -> P3 {
        let t = mesh.triangle(self.triangle);
        [0, 1, 2].map(|k| (0..3).map(|i| self.weights[i] * f64::from(t[i][k])).sum())
    }

    fn check(&self, triangles: &[[u32; 3]]) -> Result<(), GeometryError> {
        let sum: f64 = self.weights.iter().sum();
        if triangles
            .get(self.triangle)
            .is_some_and(|t| *t != COLLAPSED)
            && self.weights.iter().all(|w| *w >= 0.0)
            && (sum - 1.0).abs() < 1e-6
        {
            Ok(())
        } else {
            Err(GeometryError::InvalidParameter(format!(
                "{self:?} is not a point on the mesh"
            )))
        }
    }
}

/// A mesh as the heat sees it: vertices at the same place are one, and each triangle lies flat.
#[derive(Clone, Debug)]
struct Sheet {
    /// For each vertex of the mesh, its node here, or `NONE` if no triangle uses it.
    node_of: Vec<u32>,
    places: Vec<P3>,
    /// The triangles of the mesh with nodes as corners, or `COLLAPSED`.
    triangles: Vec<[u32; 3]>,
    flat: Vec<Flat>,
    /// A third of the area around each node.
    mass: Vec<f64>,
    /// Which connected part of the surface a node belongs to, named after one of its nodes.
    part: Vec<u32>,
    /// Average length of the edges.
    spacing: f64,
}

/// A triangle in the plane. Corner 0 is at zero and corner 1 on the first axis.
#[derive(Clone, Copy, Debug, Default)]
struct Flat {
    corners: [P2; 3],
    /// Cotangent of the angle at each corner.
    cotangents: [f64; 3],
    area: f64,
}

impl Flat {
    /// From the lengths of the sides, each opposite to the corner with the same number.
    fn new([a, b, c]: [f64; 3]) -> Self {
        // Heron's formula in the order of Kahan, which stays exact for needles.
        let mut sorted = [a, b, c];
        sorted.sort_by(|p, q| q.total_cmp(p));
        let [x, y, z] = sorted;
        let product = (x + (y + z)) * (z - (x - y)) * (z + (x - y)) * (x + (y - z));
        let area = 0.25 * product.max(0.0).sqrt();
        let cotangent = |near: f64, other: f64, opposite: f64| {
            (near * near + other * other - opposite * opposite) / (4.0 * area)
        };
        let along = (b * b + c * c - a * a) / (2.0 * c);
        Self {
            corners: [[0.0; 2], [c, 0.0], [along, 2.0 * area / c]],
            cotangents: [cotangent(b, c, a), cotangent(c, a, b), cotangent(a, b, c)],
            area,
        }
    }

    /// From one corner to the next.
    fn side(&self, k: usize) -> P2 {
        let (from, to) = (self.corners[k], self.corners[(k + 1) % 3]);
        [to[0] - from[0], to[1] - from[1]]
    }

    /// Direction in which a function falls, as a unit vector. Zero where it is flat.
    fn downhill(&self, values: [f64; 3]) -> P2 {
        // Every value counts with the opposite side, turned to the left. Only differences matter,
        // and taking them first keeps the tiny values far from the source exact.
        let mut slope = [0.0; 2];
        for k in 1..3 {
            let [x, y] = self.side((k + 1) % 3);
            let rise = values[k] - values[0];
            slope = [slope[0] - rise * y, slope[1] + rise * x];
        }
        let steepest = slope[0].abs().max(slope[1].abs());
        if steepest == 0.0 || !steepest.is_finite() {
            return [0.0; 2];
        }
        // Dividing twice, because the square of a tiny number would be zero.
        let slope = slope.map(|v| v / steepest);
        let size = slope[0].hypot(slope[1]);
        slope.map(|v| -v / size)
    }

    /// How much of a field that is the same in the whole triangle flows out around each corner.
    fn outflow(&self, field: P2) -> [f64; 3] {
        let along = [0, 1, 2].map(|k| {
            let [x, y] = self.side(k);
            x * field[0] + y * field[1]
        });
        // The sides of corner k are k (to the next corner) and k + 2 (from the one before).
        [0, 1, 2].map(|k| {
            let (next, before) = ((k + 1) % 3, (k + 2) % 3);
            0.5 * (self.cotangents[before] * along[k] - self.cotangents[next] * along[before])
        })
    }
}

impl Sheet {
    fn new(mesh: &TriMesh) -> Result<Self, GeometryError> {
        if let Some(v) = mesh
            .indices
            .iter()
            .flatten()
            .find(|v| **v as usize >= mesh.num_vertices())
        {
            return Err(GeometryError::InvalidTopology(format!("no vertex {v}")));
        }
        // Adding zero turns -0.0 into 0.0, which is the same place.
        let key = |v: u32| mesh.positions[v as usize].map(|x| (x + 0.0).to_bits());
        let mut by_place: FastMap<[u32; 3], u32> = FastMap::default();
        let mut places = Vec::new();
        let mut triangles = Vec::with_capacity(mesh.num_triangles());
        for t in &mesh.indices {
            let [a, b, c] = t.map(key);
            if a == b || b == c || a == c {
                triangles.push(COLLAPSED);
                continue;
            }
            triangles.push(t.map(|v| {
                *by_place.entry(key(v)).or_insert_with(|| {
                    places.push(mesh.positions[v as usize].map(f64::from));
                    places.len() as u32 - 1
                })
            }));
        }
        if places.is_empty() {
            return Err(GeometryError::EmptyInput);
        }
        if let Some(p) = places.iter().find(|p| !p.iter().all(|x| x.is_finite())) {
            return Err(GeometryError::DegenerateMesh(format!(
                "a vertex is at {p:?}"
            )));
        }
        let mut node_of = vec![NONE; mesh.num_vertices()];
        for &v in mesh.indices.iter().flatten() {
            node_of[v as usize] = by_place.get(&key(v)).copied().unwrap_or(NONE);
        }
        let sides: Vec<[f64; 3]> = triangles
            .iter()
            .filter(|t| **t != COLLAPSED)
            .map(|t| {
                [0, 1, 2].map(|k| {
                    let [p, q] = [t[(k + 1) % 3], t[(k + 2) % 3]].map(|v| places[v as usize]);
                    length(sub(p, q))
                })
            })
            .collect();
        let spacing = sides.iter().flatten().sum::<f64>() / (3 * sides.len()) as f64;
        // A triangle without an area has no angles. If there is one, all edges grow by the same
        // small length, until every triangle has a little area (Sharp and Crane, *A Laplacian for
        // Nonmanifold Triangle Meshes*, 2020).
        let slack = |[a, b, c]: [f64; 3]| (a + b - c).min(b + c - a).min(c + a - b);
        let least = sides
            .iter()
            .map(|s| slack(*s))
            .fold(f64::INFINITY, f64::min);
        let longer = (1e-5 * spacing - least).max(0.0);
        let mut sheet = Self {
            flat: vec![Flat::default(); triangles.len()],
            mass: vec![0.0; places.len()],
            part: (0..places.len() as u32).collect(),
            spacing,
            node_of,
            places,
            triangles,
        };
        let mut sides = sides.into_iter();
        for (t, flat) in sheet.triangles.iter().zip(&mut sheet.flat) {
            if *t == COLLAPSED {
                continue;
            }
            let sides = sides.next().expect("every other triangle has sides");
            *flat = Flat::new(sides.map(|s| s + longer));
            for &v in t {
                sheet.mass[v as usize] += flat.area / 3.0;
                let (a, b) = (root(&mut sheet.part, t[0]), root(&mut sheet.part, v));
                sheet.part[a as usize] = b;
            }
        }
        for v in 0..sheet.part.len() as u32 {
            sheet.part[v as usize] = root(&mut sheet.part, v);
        }
        if let Some(v) = sheet.mass.iter().position(|m| !(*m > 0.0 && m.is_finite())) {
            return Err(GeometryError::DegenerateMesh(format!(
                "the area around {:?} is {}",
                sheet.places[v], sheet.mass[v]
            )));
        }
        Ok(sheet)
    }

    /// Number, corners and flat shape of every triangle that has some area.
    fn proper(&self) -> impl Iterator<Item = (usize, &[u32; 3], &Flat)> + '_ {
        let all = self.triangles.iter().zip(&self.flat).enumerate();
        all.filter(|(_, (t, _))| **t != COLLAPSED)
            .map(|(i, (t, flat))| (i, t, flat))
    }

    /// The cotangent Laplacian with the opposite sign, so that nothing in it is below zero.
    fn stiffness(&self) -> SymmetricMatrix {
        let n = self.places.len();
        let sides = |t: &[u32; 3]| [0, 1, 2].map(|k| (t[k], t[(k + 1) % 3]));
        // Room for each edge once per triangle and direction, and for the diagonal.
        let mut room = vec![0; n + 1];
        for (a, b) in self.proper().flat_map(|(_, t, _)| sides(t)) {
            room[a as usize + 1] += 1;
            room[b as usize + 1] += 1;
        }
        for v in 0..n {
            room[v + 1] += room[v] + 1;
        }
        let mut end = room.clone();
        let mut entries = vec![(0_u32, 0.0); room[n]];
        let mut add = |row: u32, column: u32, value: f64| {
            entries[end[row as usize]] = (column, value);
            end[row as usize] += 1;
        };
        for v in 0..n as u32 {
            add(v, v, 0.0);
        }
        for (_, t, flat) in self.proper() {
            for (k, (a, b)) in sides(t).into_iter().enumerate() {
                let weight = 0.5 * flat.cotangents[(k + 2) % 3];
                add(a, b, -weight);
                add(b, a, -weight);
            }
        }
        // Put equal columns together. The diagonal makes the sum of every row zero.
        let mut matrix = SymmetricMatrix {
            starts: vec![0],
            ..SymmetricMatrix::default()
        };
        for v in 0..n {
            let row = &mut entries[room[v]..end[v]];
            row.sort_unstable_by_key(|(column, _)| *column);
            let sum: f64 = row.iter().filter(|e| e.0 != v as u32).map(|e| e.1).sum();
            for part in row.chunk_by(|a, b| a.0 == b.0) {
                let own = part[0].0 == v as u32;
                let value = if own {
                    -sum
                } else {
                    part.iter().map(|e| e.1).sum()
                };
                matrix.columns.push(part[0].0);
                matrix.values.push(value);
            }
            matrix.starts.push(matrix.columns.len());
        }
        matrix
    }

    /// A number for every vertex of the mesh from one for every node.
    fn per_vertex(&self, values: &[f64], without: f64) -> Vec<f64> {
        let of = |node: &u32| values.get(*node as usize).copied().unwrap_or(without);
        self.node_of.iter().map(of).collect()
    }

    /// Splits points among the corners of their triangles.
    fn spread(&self, points: &[SurfacePoint], amount: f64) -> Result<Vec<f64>, GeometryError> {
        let mut out = vec![0.0; self.places.len()];
        for point in points {
            point.check(&self.triangles)?;
            for (v, w) in self.triangles[point.triangle].iter().zip(point.weights) {
                out[*v as usize] += amount * w;
            }
        }
        Ok(out)
    }

    /// Two axes in space for the plane of a triangle.
    fn axes(&self, triangle: usize) -> [P3; 2] {
        let [a, b, c] = self.triangles[triangle].map(|v| self.places[v as usize]);
        let unit = |v: P3| {
            let size = length(v);
            v.map(|x| if size > 0.0 { x / size } else { 0.0 })
        };
        let first = unit(sub(b, a));
        let normal = unit(cross(first, sub(c, a)));
        [first, cross(normal, first)]
    }
}

/// `mass + time * stiffness`, which is the matrix of one implicit step.
fn heat_matrix(sheet: &Sheet, stiffness: &SymmetricMatrix, time: f64) -> SymmetricMatrix {
    let mut matrix = stiffness.clone();
    for v in 0..matrix.len() {
        for i in matrix.starts[v]..matrix.starts[v + 1] {
            matrix.values[i] *= time;
            if matrix.columns[i] as usize == v {
                matrix.values[i] += sheet.mass[v];
            }
        }
    }
    matrix
}

fn check_time(time: f64) -> Result<(), GeometryError> {
    if time > 0.0 && time.is_finite() {
        Ok(())
    } else {
        Err(GeometryError::InvalidParameter(format!(
            "the time must be above zero, got {time}"
        )))
    }
}

/// Heat that spreads over a surface.
///
/// Each step solves `(M + t S) next = M now`, where `M` is the area around each vertex and `S` the
/// cotangent Laplacian (with the sign that makes it positive). It asks how warm everything is
/// after the step, so it is stable for every `t`. No heat gets lost, because the columns of `S`
/// add up to zero.
///
/// # Examples
///
/// ```
/// use geometry::geodesic::{HeatFlow, SurfacePoint};
/// use geometry::TriMesh;
/// let ball = TriMesh::icosphere(1.0, 3);
/// let mut heat = HeatFlow::new(&ball, 0.01)?;
/// heat.add(SurfacePoint::at_vertex(&ball, 0).unwrap(), 5.0)?;
/// for _ in 0..1000 {
///     heat.step();
/// }
/// // All of it is still there, and now it is the same everywhere.
/// assert!((heat.total() - 5.0).abs() < 1e-9);
/// let t = heat.temperatures();
/// assert!((t[0] - t[100]).abs() < 1e-6);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Debug)]
pub struct HeatFlow {
    sheet: Sheet,
    stiffness: SymmetricMatrix,
    order: Vec<u32>,
    factor: SparseCholesky,
    temperature: Vec<f64>,
}

impl HeatFlow {
    /// A cold surface. `time` is the length of a step.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` if the mesh has no triangles,
    /// `GeometryError::DegenerateMesh` or `GeometryError::InvalidTopology` if it is broken, and
    /// `GeometryError::InvalidParameter` if `time` is not above zero.
    pub fn new(mesh: &TriMesh, time: f64) -> Result<Self, GeometryError> {
        check_time(time)?;
        let sheet = Sheet::new(mesh)?;
        let stiffness = sheet.stiffness();
        let order = nested_dissection(&stiffness, &sheet.places);
        let factor = SparseCholesky::new(&heat_matrix(&sheet, &stiffness, time), &order)?;
        let temperature = vec![0.0; sheet.places.len()];
        Ok(Self {
            sheet,
            stiffness,
            order,
            factor,
            temperature,
        })
    }

    /// Changes the length of a step and keeps the temperatures.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if `time` is not above zero.
    pub fn set_time(&mut self, time: f64) -> Result<(), GeometryError> {
        check_time(time)?;
        let matrix = heat_matrix(&self.sheet, &self.stiffness, time);
        self.factor = SparseCholesky::new(&matrix, &self.order)?;
        Ok(())
    }

    /// Puts an amount of heat on a point.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if the point is not on the mesh or `amount` is
    /// not finite.
    pub fn add(&mut self, point: SurfacePoint, amount: f64) -> Result<(), GeometryError> {
        if !amount.is_finite() {
            return Err(GeometryError::InvalidParameter(format!(
                "the amount of heat is {amount}"
            )));
        }
        let heat = self.sheet.spread(&[point], amount)?;
        for ((t, heat), mass) in self.temperature.iter_mut().zip(heat).zip(&self.sheet.mass) {
            *t += heat / mass;
        }
        Ok(())
    }

    /// Lets one step pass.
    pub fn step(&mut self) {
        let stored: Vec<f64> = self
            .temperature
            .iter()
            .zip(&self.sheet.mass)
            .map(|(t, mass)| t * mass)
            .collect();
        self.temperature = self.factor.solve(&stored);
    }

    /// Temperature of each vertex of the mesh. It is zero for vertices without a triangle.
    #[must_use]
    pub fn temperatures(&self) -> Vec<f64> {
        self.sheet.per_vertex(&self.temperature, 0.0)
    }

    /// Heat on the whole surface: temperature times area.
    #[must_use]
    pub fn total(&self) -> f64 {
        let each = self.temperature.iter().zip(&self.sheet.mass);
        each.map(|(t, mass)| t * mass).sum()
    }
}

/// What the heat method finds, step by step.
#[derive(Clone, Debug)]
pub struct DistanceField {
    /// Heat at each vertex after a short time. Far from the source it is tiny, but not zero.
    pub heat: Vec<f64>,
    /// For each triangle, the direction in which it gets colder, as a unit vector.
    pub directions: Vec<P3>,
    /// For each vertex, how much more of these directions leaves than arrives. Directions start at
    /// the source and end where they meet, on the far side.
    pub divergence: Vec<f64>,
    /// Distance of each vertex to the closest source. It is infinite where no way leads.
    pub distance: Vec<f64>,
}

impl DistanceField {
    /// Distance of any point on the mesh, from the distances of the corners of its triangle.
    /// `None` if there is no such triangle.
    #[must_use]
    pub fn at(&self, mesh: &TriMesh, point: &SurfacePoint) -> Option<f64> {
        let corners = mesh.indices.get(point.triangle)?.iter();
        let parts = corners.zip(point.weights);
        Some(parts.map(|(v, w)| w * self.distance[*v as usize]).sum())
    }
}

/// Distances along a surface from any source, with the heat method.
///
/// # Examples
///
/// ```
/// use geometry::geodesic::{HeatMethod, SurfacePoint};
/// use geometry::TriMesh;
/// let ball = TriMesh::icosphere(1.0, 4);
/// let method = HeatMethod::new(&ball)?;
/// // Vertex 3 is on the other side of vertex 0, so the way is half of a circle.
/// let source = SurfacePoint::at_vertex(&ball, 0).unwrap();
/// let distance = method.distances(&[source])?.distance;
/// assert_eq!(distance[0], 0.0);
/// assert!((distance[3] - std::f64::consts::PI).abs() < 0.05, "{}", distance[3]);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Debug)]
pub struct HeatMethod {
    sheet: Sheet,
    stiffness: SymmetricMatrix,
    order: Vec<u32>,
    heat: SparseCholesky,
    poisson: SparseCholesky,
    /// The time that the paper recommends: the square of the average edge.
    unit: f64,
}

impl HeatMethod {
    /// Prepares a mesh. This factors both matrices.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` if the mesh has no triangles, and
    /// `GeometryError::DegenerateMesh` or `GeometryError::InvalidTopology` if it is broken.
    pub fn new(mesh: &TriMesh) -> Result<Self, GeometryError> {
        let sheet = Sheet::new(mesh)?;
        let stiffness = sheet.stiffness();
        let order = nested_dissection(&stiffness, &sheet.places);
        // Heat falls by a constant factor per edge. On a long mesh it would become smaller than
        // the smallest number, so there it gets more time.
        let edges = steps_across(&stiffness) as f64;
        let unit = (sheet.spacing * (edges / 300.0).max(1.0)).powi(2);
        let heat = SparseCholesky::new(&heat_matrix(&sheet, &stiffness, unit), &order)?;
        // Adding a constant to all distances of a part changes no slope, so there is no single
        // solution. Holding one node of each part fixes that without changing the slopes.
        let mut held = stiffness.clone();
        for v in 0..held.len() {
            if sheet.part[v] as usize == v {
                for i in held.starts[v]..held.starts[v + 1] {
                    if held.columns[i] as usize == v {
                        held.values[i] *= 2.0;
                    }
                }
            }
        }
        let poisson = SparseCholesky::new(&held, &order)?;
        Ok(Self {
            sheet,
            stiffness,
            order,
            heat,
            poisson,
            unit,
        })
    }

    /// Lets the heat flow for `factor` times the recommended time. More time gives smoother lines
    /// of equal distance, but less exact ones.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if `factor` is not above zero.
    pub fn set_time(&mut self, factor: f64) -> Result<(), GeometryError> {
        check_time(factor)?;
        let matrix = heat_matrix(&self.sheet, &self.stiffness, factor * self.unit);
        self.heat = SparseCholesky::new(&matrix, &self.order)?;
        Ok(())
    }

    /// Number of entries in the factors of both matrices.
    #[must_use]
    pub fn entries(&self) -> usize {
        self.heat.entries() + self.poisson.entries()
    }

    /// Distance of every vertex to the closest of the sources, with all steps on the way.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` without a source, and
    /// `GeometryError::InvalidParameter` if a source is not on the mesh.
    pub fn distances(&self, sources: &[SurfacePoint]) -> Result<DistanceField, GeometryError> {
        if sources.is_empty() {
            return Err(GeometryError::EmptyInput);
        }
        let sheet = &self.sheet;
        let heat = self.heat.solve(&sheet.spread(sources, 1.0)?);
        let mut directions = vec![[0.0; 3]; sheet.triangles.len()];
        let mut divergence = vec![0.0; heat.len()];
        for (i, t, flat) in sheet.proper() {
            let direction = flat.downhill(t.map(|v| heat[v as usize]));
            for (v, out) in t.iter().zip(flat.outflow(direction)) {
                divergence[*v as usize] += out;
            }
            let [x, y] = sheet.axes(i);
            directions[i] = [0, 1, 2].map(|k| direction[0] * x[k] + direction[1] * y[k]);
        }
        let right: Vec<f64> = divergence.iter().map(|v| -v).collect();
        let mut distance = self.poisson.solve(&right);
        self.move_to_zero(&mut distance, sources);
        Ok(DistanceField {
            heat: sheet.per_vertex(&heat, 0.0),
            directions,
            divergence: sheet.per_vertex(&divergence, 0.0),
            distance: sheet.per_vertex(&distance, f64::INFINITY),
        })
    }

    /// Adds the constant to each part of the surface that makes the distance at the source zero.
    fn move_to_zero(&self, distance: &mut [f64], sources: &[SurfacePoint]) {
        let sheet = &self.sheet;
        let corners = |source: &SurfacePoint| {
            let t = sheet.triangles[source.triangle];
            let p = [0, 1, 2].map(|k| {
                (0..3)
                    .map(|i| source.weights[i] * sheet.places[t[i] as usize][k])
                    .sum::<f64>()
            });
            t.map(|v| (v as usize, length(sub(sheet.places[v as usize], p))))
        };
        let mut least = vec![f64::INFINITY; distance.len()];
        for source in sources {
            // Within one triangle, the distance is known.
            let near = corners(source);
            let zero: f64 = near
                .iter()
                .zip(source.weights)
                .map(|((v, known), w)| w * (distance[*v] - known))
                .sum();
            let part = &mut least[sheet.part[near[0].0] as usize];
            *part = part.min(zero);
        }
        for (d, part) in distance.iter_mut().zip(&sheet.part) {
            let zero = least[*part as usize];
            *d = if zero.is_finite() {
                (*d - zero).max(0.0)
            } else {
                f64::INFINITY
            };
        }
        for source in sources {
            for (v, known) in corners(source) {
                distance[v] = distance[v].min(known);
            }
        }
    }
}

/// Most edges between two nodes, counted from one of them and doubled, so it is never too few.
fn steps_across(matrix: &SymmetricMatrix) -> usize {
    let mut seen = vec![false; matrix.len()];
    let mut most = 0;
    for start in 0..matrix.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut front = vec![start];
        for steps in 0.. {
            most = most.max(2 * steps);
            let mut next = Vec::new();
            for v in front {
                for (w, _) in matrix.row(v) {
                    if !std::mem::replace(&mut seen[w], true) {
                        next.push(w);
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            front = next;
        }
    }
    most
}

/// Name of the group of `v`, with shorter ways for the next time.
fn root(group: &mut [u32], mut v: u32) -> u32 {
    while group[v as usize] != v {
        group[v as usize] = group[group[v as usize] as usize];
        v = group[v as usize];
    }
    v
}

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
