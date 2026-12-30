//! Subdivision surfaces of Catmull and Clark: a coarse mesh becomes a smooth surface.
//!
//! One round puts a new point into the middle of each face and near the middle of each edge, moves
//! the old points a little, and connects them to four times as many faces with four corners. All
//! new points are averages of a few old ones. After four or five rounds the mesh looks smooth, and
//! after infinitely many it is a surface. Where four faces with four corners meet everywhere, this
//! is exactly the surface of bicubic B-splines. Each round costs O(n), but n grows fourfold.
//!
//! Edges can stay sharp for some rounds or for ever. The border of an open mesh is always sharp.
//!
//! Sources:
//! - E. Catmull and J. Clark, "Recursively generated B-spline surfaces on arbitrary topological
//!   meshes", 1978, for the three rules of a round.
//! - T. DeRose, M. Kass and T. Truong, "Subdivision Surfaces in Character Animation", 1998, for
//!   edges that are sharp for some rounds. This version takes 1 from the sharpness of an edge in
//!   each round. It leaves out the smooth change between neighbors with different sharpness.
//! - M. Halstead, M. Kass and T. DeRose, "Efficient, Fair Interpolation using Catmull-Clark
//!   Surfaces", 1993, for the place where a point ends after infinitely many rounds.

use std::collections::HashMap;

/// Why a list of faces is not a mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshError {
    /// A face has fewer than three corners, or the same corner twice in a row.
    NoFace(usize),
    /// A face has a corner with a number that no point has.
    NoPoint(u32),
    /// More than two faces meet at the edge between these points.
    Crowded(u32, u32),
}

impl std::fmt::Display for MeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoFace(face) => write!(f, "face {face} needs three different corners"),
            Self::NoPoint(point) => write!(f, "there is no point {point}"),
            Self::Crowded(a, b) => write!(f, "more than two faces at the edge from {a} to {b}"),
        }
    }
}

impl std::error::Error for MeshError {}

/// A line between two points where one or two faces end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// The two points.
    pub ends: [u32; 2],
    /// For how many rounds the edge stays sharp. It can be a fraction or infinite.
    pub sharpness: f64,
}

/// Faces with three or more corners. Neighbors share their points and edges.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    points: Vec<[f64; 3]>,
    /// The corners of all faces in a row.
    corners: Vec<u32>,
    /// For each corner, the edge from it to the next corner of the face.
    sides: Vec<u32>,
    /// Where the corners of each face end.
    ends: Vec<u32>,
    edges: Vec<Edge>,
}

/// What the rules need to know about a point.
#[derive(Clone, Copy, Default)]
struct Around {
    edges: u32,
    faces: u32,
    /// Sum of the other ends of all edges.
    neighbors: [f64; 3],
    /// Sum of the new points in the middle of the faces.
    middles: [f64; 3],
    sharp_edges: u32,
    sharpness: f64,
    /// Sum of the other ends of the sharp edges.
    sharp_neighbors: [f64; 3],
}

impl Around {
    fn add(&mut self, other: [f64; 3], sharpness: f64) {
        self.edges += 1;
        self.neighbors = sum(self.neighbors, other);
        if sharpness > 0.0 {
            self.sharp_edges += 1;
            self.sharpness += sharpness;
            self.sharp_neighbors = sum(self.sharp_neighbors, other);
        }
    }

    /// Where three sharp edges meet, a point stays. So does the corner of a single face.
    const fn is_corner(&self) -> bool {
        self.sharp_edges > 2 || self.faces < 2
    }
}

impl Mesh {
    /// Makes a mesh out of points and the corners of each face. All edges are smooth.
    ///
    /// # Errors
    ///
    /// If a face has fewer than three corners or an unknown one, or if more than two faces share
    /// an edge.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::shapes::subdivision::Mesh;
    ///
    /// // A cube around zero: corner 5 = 1 + 4 is on the positive side of x and z.
    /// let points: Vec<_> = (0..8).map(|i| [1, 2, 4].map(|bit| if i & bit == 0 { -1.0 } else { 1.0 })).collect();
    /// let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    /// let cube = Mesh::new(&points, &faces)?;
    ///
    /// let round = cube.round();
    /// // 8 old points, 6 in the faces, 12 at the edges.
    /// assert_eq!((round.points().len(), round.faces().count()), (26, 24));
    /// // The corner (1, 1, 1) moves inwards, and ends even closer to the middle.
    /// assert!((round.points()[7][0] - 5.0 / 9.0).abs() < 1e-15);
    /// assert!((cube.limit_point(7)[0] - 0.5).abs() < 1e-15);
    /// # Ok::<(), algorithms::shapes::subdivision::MeshError>(())
    /// ```
    pub fn new<F: AsRef<[u32]>>(points: &[[f64; 3]], faces: &[F]) -> Result<Self, MeshError> {
        let mut out = Self {
            points: points.to_vec(),
            corners: Vec::new(),
            sides: Vec::new(),
            ends: Vec::new(),
            edges: Vec::new(),
        };
        let mut known: HashMap<[u32; 2], (u32, u32)> = HashMap::new();
        for (number, face) in faces.iter().enumerate() {
            let face = face.as_ref();
            if face.len() < 3 {
                return Err(MeshError::NoFace(number));
            }
            for (i, &a) in face.iter().enumerate() {
                let b = face[(i + 1) % face.len()];
                if a as usize >= points.len() {
                    return Err(MeshError::NoPoint(a));
                }
                if a == b {
                    return Err(MeshError::NoFace(number));
                }
                let ends = [a.min(b), a.max(b)];
                let new = (out.edges.len() as u32, 0);
                let (edge, faces) = known.entry(ends).or_insert(new);
                *faces += 1;
                match *faces {
                    1 => out.edges.push(Edge {
                        ends,
                        sharpness: 0.0,
                    }),
                    2 => {}
                    _ => return Err(MeshError::Crowded(a, b)),
                }
                out.corners.push(a);
                out.sides.push(*edge);
            }
            out.ends.push(out.corners.len() as u32);
        }
        Ok(out)
    }

    /// The outside of cubes with side 1, each given by its lowest corner.
    ///
    /// # Errors
    ///
    /// If two cubes only touch at an edge. Then four faces would share it.
    pub fn around_cubes(cubes: &[[i32; 3]]) -> Result<Self, MeshError> {
        let mut corners: Vec<[i32; 3]> = Vec::new();
        let mut faces = Vec::new();
        for &cube in cubes {
            for (axis, side) in [0, 1, 2].into_iter().flat_map(|k| [(k, 0), (k, 1)]) {
                let mut neighbor = cube;
                neighbor[axis] += 2 * side - 1;
                if cubes.contains(&neighbor) {
                    continue;
                }
                // Counterclockwise, seen from outside.
                let around = if side == 1 {
                    [[0, 0], [1, 0], [1, 1], [0, 1]]
                } else {
                    [[0, 0], [0, 1], [1, 1], [1, 0]]
                };
                faces.push(around.map(|[a, b]| {
                    let mut corner = cube;
                    corner[axis] += side;
                    corner[(axis + 1) % 3] += a;
                    corner[(axis + 2) % 3] += b;
                    place(&mut corners, corner)
                }));
            }
        }
        let points: Vec<_> = corners.iter().map(|c| c.map(f64::from)).collect();
        Self::new(&points, &faces)
    }

    /// All points.
    #[must_use]
    pub fn points(&self) -> &[[f64; 3]] {
        &self.points
    }

    /// All points, to move them.
    pub fn points_mut(&mut self) -> &mut [[f64; 3]] {
        &mut self.points
    }

    /// The corners of each face.
    pub fn faces(&self) -> impl Iterator<Item = &[u32]> {
        self.ranges().map(|(_, range)| &self.corners[range])
    }

    /// All edges.
    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// All edges, to change how sharp they are. The ends must stay.
    pub fn sharpness_mut(&mut self) -> impl Iterator<Item = ([u32; 2], &mut f64)> {
        self.edges
            .iter_mut()
            .map(|edge| (edge.ends, &mut edge.sharpness))
    }

    /// The number of edges at each point. If a point inside of the mesh has another number than
    /// four, the surface there is no bicubic B-spline.
    #[must_use]
    pub fn edges_at_points(&self) -> Vec<u32> {
        let mut count = vec![0; self.points.len()];
        for end in self.edges.iter().flat_map(|edge| edge.ends) {
            count[end as usize] += 1;
        }
        count
    }

    /// For each face, an arrow that stands on it and is twice as long as the area of the face.
    ///
    /// It points to the side from which the corners run counterclockwise.
    #[must_use]
    pub fn face_normals(&self) -> Vec<[f64; 3]> {
        let normal = |face: &[u32]| {
            let first = self.points[face[0] as usize];
            let away = |i: u32| [0, 1, 2].map(|k| self.points[i as usize][k] - first[k]);
            let pairs = face[1..].windows(2);
            pairs.fold([0.0; 3], |all, pair| {
                sum(all, cross(away(pair[0]), away(pair[1])))
            })
        };
        self.faces().map(normal).collect()
    }

    /// The direction of the surface at each corner of each face, one face after the other, to draw
    /// the mesh with smooth light.
    ///
    /// It is the mean over the faces at the same point, where larger faces count more. A face only
    /// counts if the cosine of the angle between both is more than `almost_flat`, so that sharp
    /// edges stay sharp. With [`f64::INFINITY`], each face keeps its own direction.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::shapes::subdivision::Mesh;
    ///
    /// let cube = Mesh::around_cubes(&[[0; 3]])?;
    /// // The edges of a cube have 90°, so nothing gets smooth below that.
    /// assert_eq!(cube.corner_normals(0.5), cube.corner_normals(f64::INFINITY));
    /// // With all faces around it, the direction at a corner is the diagonal.
    /// let smooth = cube.corner_normals(-0.5);
    /// assert!(smooth.iter().flatten().all(|x| (x.abs() - 1.0 / 3f64.sqrt()).abs() < 1e-12));
    /// # Ok::<(), algorithms::shapes::subdivision::MeshError>(())
    /// ```
    #[must_use]
    pub fn corner_normals(&self, almost_flat: f64) -> Vec<[f64; 3]> {
        let normals = self.face_normals();
        let units: Vec<_> = normals.iter().map(|&n| unit(n)).collect();
        // The faces at each point, one point after the other. `starts` first counts them, then says
        // where the ones of a point end, and at last where they start.
        let mut starts = vec![0; self.points.len() + 1];
        for &i in &self.corners {
            starts[i as usize] += 1;
        }
        let mut total = 0;
        for start in &mut starts {
            total += *start;
            *start = total;
        }
        let mut around = vec![0; total];
        for (number, face) in self.faces().enumerate() {
            for &i in face {
                starts[i as usize] -= 1;
                around[starts[i as usize]] = number;
            }
        }
        let mut out = Vec::with_capacity(self.corners.len());
        for (own, face) in self.faces().enumerate() {
            for &i in face {
                let near = &around[starts[i as usize]..starts[i as usize + 1]];
                let near = near
                    .iter()
                    .filter(|&&other| other == own || dot(units[other], units[own]) > almost_flat);
                out.push(unit(near.fold([0.0; 3], |mean, &n| sum(mean, normals[n]))));
            }
        }
        out
    }

    /// Number and corners of each face.
    fn ranges(&self) -> impl Iterator<Item = (usize, std::ops::Range<usize>)> {
        let starts = std::iter::once(&0).chain(&self.ends);
        let pairs = starts.zip(&self.ends);
        pairs
            .map(|(&from, &to)| from as usize..to as usize)
            .enumerate()
    }

    /// One round: about four times as many faces, all with four corners.
    ///
    /// The old points keep their numbers. After them comes a point for each face, and then one for
    /// each edge.
    #[must_use]
    pub fn round(&self) -> Self {
        let first_edge = (self.points.len() + self.ends.len()) as u32;
        Self {
            points: self.round_points(),
            corners: self.round_corners(first_edge),
            sides: self.round_sides(),
            ends: (1..=self.corners.len() as u32).map(|i| 4 * i).collect(),
            edges: self.round_edges(first_edge),
        }
    }

    fn round_points(&self) -> Vec<[f64; 3]> {
        let old = self.points.len();
        let mut points = Vec::with_capacity(old + self.ends.len() + self.edges.len());
        points.extend_from_slice(&self.points);
        let mut around = vec![Around::default(); old];
        // For each edge, the sum of the middles of its faces, and how many there are.
        let mut beside = vec![([0.0; 3], 0); self.edges.len()];

        // The first rule: a new point in the middle of each face.
        for (_, face) in self.ranges() {
            let corners = &self.corners[face.clone()];
            let all = corners.iter().map(|&i| self.points[i as usize]);
            let middle = times(all.fold([0.0; 3], sum), 1.0 / corners.len() as f64);
            points.push(middle);
            for i in face {
                let (sum_beside, count) = &mut beside[self.sides[i] as usize];
                *sum_beside = sum(*sum_beside, middle);
                *count += 1;
                let around = &mut around[self.corners[i] as usize];
                around.middles = sum(around.middles, middle);
                around.faces += 1;
            }
        }

        // The second rule: a new point for each edge, the average of its two ends and the middles
        // of its two faces. On a sharp edge, only the ends count.
        for (edge, (middles, count)) in self.edges.iter().zip(beside) {
            let sharpness = if count == 2 {
                edge.sharpness
            } else {
                f64::INFINITY
            };
            let [a, b] = edge.ends.map(|i| self.points[i as usize]);
            let ends = sum(a, b);
            let smooth = times(sum(ends, middles), 0.25);
            points.push(mix(smooth, times(ends, 0.5), sharpness));
            around[edge.ends[0] as usize].add(b, sharpness);
            around[edge.ends[1] as usize].add(a, sharpness);
        }

        // The third rule: the old points move.
        for (point, around) in points.iter_mut().zip(&around) {
            let n = f64::from(around.edges);
            if around.edges == 0 {
                continue;
            }
            let others = times(sum(around.neighbors, around.middles), 1.0 / (n * n));
            let smooth = sum(times(*point, (n - 2.0) / n), others);
            if around.sharp_edges < 2 {
                *point = smooth;
                continue;
            }
            let sharp = if around.is_corner() {
                *point
            } else {
                times(sum(times(*point, 6.0), around.sharp_neighbors), 0.125)
            };
            let mean = around.sharpness / f64::from(around.sharp_edges);
            *point = mix(smooth, sharp, mean);
        }
        points
    }

    /// Each corner of a face gets a face of its own: the corner, the edge after it, the middle,
    /// and the edge before it.
    fn round_corners(&self, first_edge: u32) -> Vec<u32> {
        let first_face = self.points.len() as u32;
        let mut out = Vec::with_capacity(4 * self.corners.len());
        for (number, face) in self.ranges() {
            let mut before = self.sides[face.end - 1];
            for i in face {
                let after = self.sides[i];
                out.extend([
                    self.corners[i],
                    first_edge + after,
                    first_face + number as u32,
                    first_edge + before,
                ]);
                before = after;
            }
        }
        out
    }

    /// The edges of the new faces, in the order of [`round_edges`](Self::round_edges).
    fn round_sides(&self) -> Vec<u32> {
        let inner = 2 * self.edges.len() as u32;
        let mut out = Vec::with_capacity(4 * self.corners.len());
        // The half of an edge that is at this point.
        let half = |edge: u32, point: u32| {
            2 * edge + u32::from(self.edges[edge as usize].ends[0] != point)
        };
        for (_, face) in self.ranges() {
            let mut before = face.end - 1;
            for i in face {
                out.extend([
                    half(self.sides[i], self.corners[i]),
                    inner + i as u32,
                    inner + before as u32,
                    half(self.sides[before], self.corners[i]),
                ]);
                before = i;
            }
        }
        out
    }

    /// First the two halves of each edge, and then the edges from there to the middles of faces.
    fn round_edges(&self, first_edge: u32) -> Vec<Edge> {
        let mut out = Vec::with_capacity(2 * self.edges.len() + self.corners.len());
        for (middle, edge) in (first_edge..).zip(&self.edges) {
            let sharpness = (edge.sharpness - 1.0).max(0.0);
            let [a, b] = edge.ends;
            out.extend([[a, middle], [middle, b]].map(|ends| Edge { ends, sharpness }));
        }
        let first_face = self.points.len() as u32;
        for (number, face) in self.ranges() {
            out.extend(self.sides[face].iter().map(|side| Edge {
                ends: [first_edge + side, first_face + number as u32],
                sharpness: 0.0,
            }));
        }
        out
    }

    /// Where a point ends after infinitely many rounds.
    ///
    /// The next place of a point only depends on the faces around it. So this function takes just
    /// these faces, does rounds until no edge loses its sharpness anymore, and then uses a formula.
    ///
    /// # Panics
    ///
    /// If there is no point with this number.
    #[must_use]
    pub fn limit_point(&self, point: usize) -> [f64; 3] {
        let mut part = self.faces_at(point as u32);
        for _ in 0..64 {
            part = part.round().faces_at(0);
            if let Some(limit) = part.formula() {
                return limit;
            }
        }
        // At the end of a line of sharp edges there is no such formula, but the point has not
        // moved for a long time.
        part.points[0]
    }

    /// A mesh of the faces around a point, which becomes point 0.
    fn faces_at(&self, point: u32) -> Self {
        let mut out = Self {
            points: vec![self.points[point as usize]],
            corners: Vec::new(),
            sides: Vec::new(),
            ends: Vec::new(),
            edges: Vec::new(),
        };
        let mut points = vec![point];
        let mut edges = Vec::new();
        for (_, face) in self
            .ranges()
            .filter(|(_, r)| self.corners[r.clone()].contains(&point))
        {
            for i in face {
                out.corners.push(place(&mut points, self.corners[i]));
                out.sides.push(place(&mut edges, self.sides[i]));
            }
            out.ends.push(out.corners.len() as u32);
        }
        for &i in &points[1..] {
            out.points.push(self.points[i as usize]);
        }
        for edge in edges {
            let Edge { ends, sharpness } = self.edges[edge as usize];
            let ends = ends.map(|i| place(&mut points, i));
            out.edges.push(Edge { ends, sharpness });
        }
        out
    }

    /// The limit of point 0, if all faces are around it and have four corners. `None` if a rule
    /// will change in later rounds, or if there is no formula.
    fn formula(&self) -> Option<[f64; 3]> {
        let point = self.points[0];
        let mut faces_at = vec![0; self.edges.len()];
        self.sides
            .iter()
            .for_each(|&side| faces_at[side as usize] += 1);
        let mut around = Around::default();
        for (edge, faces) in self.edges.iter().zip(faces_at) {
            let [a, b] = edge.ends;
            if a != 0 && b != 0 {
                continue;
            }
            let sharpness = if faces == 2 {
                edge.sharpness
            } else {
                f64::INFINITY
            };
            if sharpness > 0.0 && sharpness.is_finite() {
                return None;
            }
            around.add(self.points[a.max(b) as usize], sharpness);
        }
        for face in self.faces() {
            // Across from the point.
            let at = face.iter().position(|&i| i == 0)?;
            around.middles = sum(around.middles, self.points[face[(at + 2) % 4] as usize]);
            around.faces += 1;
        }
        let n = f64::from(around.edges);
        match around.sharp_edges {
            0 if around.edges == 0 => Some(point),
            0 => {
                let others = sum(times(around.neighbors, 4.0), around.middles);
                Some(times(
                    sum(times(point, n * n), others),
                    1.0 / (n * (n + 5.0)),
                ))
            }
            1 => None,
            _ if around.is_corner() => Some(point),
            _ => Some(times(
                sum(times(point, 4.0), around.sharp_neighbors),
                1.0 / 6.0,
            )),
        }
    }

    /// How much of each old point is in one point of the next round. The sum of all is 1.
    ///
    /// The rules only take averages, so it is enough to try them with old points that are 1 or 0.
    ///
    /// # Panics
    ///
    /// If the next round has no point with this number.
    #[must_use]
    pub fn weights(&self, new_point: usize) -> Vec<f64> {
        let mut trial = self.clone();
        let mut out = Vec::with_capacity(self.points.len());
        for first in (0..self.points.len()).step_by(3) {
            for (i, point) in trial.points.iter_mut().enumerate() {
                *point = [0, 1, 2].map(|k| if i == first + k { 1.0 } else { 0.0 });
            }
            out.extend(trial.round_points()[new_point]);
        }
        out.truncate(self.points.len());
        out
    }
}

/// The place of an item in a short list, where it is added if it is missing.
fn place<T: PartialEq>(list: &mut Vec<T>, item: T) -> u32 {
    let known = list.iter().position(|other| *other == item);
    known.unwrap_or_else(|| {
        list.push(item);
        list.len() - 1
    }) as u32
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The same direction with the length 1, or zero.
fn unit(a: [f64; 3]) -> [f64; 3] {
    let length = dot(a, a).sqrt();
    a.map(|x| if length > 0.0 { x / length } else { 0.0 })
}

fn sum(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn times(a: [f64; 3], factor: f64) -> [f64; 3] {
    a.map(|x| factor * x)
}

/// The smooth place for 0, the sharp one for 1 and more, and something between them for a fraction.
fn mix(smooth: [f64; 3], sharp: [f64; 3], sharpness: f64) -> [f64; 3] {
    if sharpness >= 1.0 {
        return sharp;
    }
    sum(times(smooth, 1.0 - sharpness), times(sharp, sharpness))
}
