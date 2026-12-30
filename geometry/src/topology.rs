//! What stays the same when a surface is bent and stretched, but not torn or glued.
//!
//! - [`Topology`] counts vertices, edges and triangles. `V - E + F` does not depend on how fine the
//!   mesh is, only on the shape, and it tells how many holes there are.
//! - [`TreeCotree`] finds loops that cannot shrink to a point, two for each hole.
//! - [`angle_defects`] measures how much every vertex sticks out. Bending moves this around, but
//!   the sum stays the same.
//! - [`tighten`] pulls a loop tight on a surface, like a rubber band.
//!
//! Vertices at exactly the same position count as one, as in [`TriMesh::welded`], and the numbers of
//! vertices and triangles in the results refer to the mesh that it returns.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::f64::consts::{PI, TAU};

use crate::hash::FastMap;
use crate::{GeometryError, TriMesh};

/// Numbers that describe a surface up to bending and stretching.
///
/// # Examples
///
/// ```
/// use geometry::{topology::Topology, TriMesh};
/// let coarse = Topology::of(&TriMesh::torus(1.0, 0.4, 8, 5))?;
/// let fine = Topology::of(&TriMesh::torus(1.0, 0.4, 80, 50))?;
/// assert_eq!((coarse.vertices, coarse.edges, coarse.faces), (40, 120, 80));
/// assert_eq!(coarse.euler_characteristic(), fine.euler_characteristic());
/// assert_eq!(fine.genus(), 1);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Topology {
    /// Number of vertices. A point where two parts of the surface only touch counts twice.
    pub vertices: usize,
    /// Number of edges.
    pub edges: usize,
    /// Number of triangles.
    pub faces: usize,
    /// Number of parts that do not hang together.
    pub parts: usize,
    /// Number of closed lines along which the surface ends. A closed surface has none.
    pub borders: usize,
    /// Whether the surface has two sides. A Möbius strip has only one.
    pub two_sided: bool,
}

impl Topology {
    /// Counts everything about a mesh.
    ///
    /// Neighbors may be turned in different ways. Corners that no triangle uses do not count.
    ///
    /// # Errors
    ///
    /// Returns [`GeometryError::EmptyInput`] if there are no triangles, and
    /// [`GeometryError::NonManifold`] if more than two triangles share an edge.
    pub fn of(mesh: &TriMesh) -> Result<Self, GeometryError> {
        Ok(Surface::new(mesh)?.topology())
    }

    /// Vertices minus edges plus triangles.
    #[must_use]
    pub fn euler_characteristic(&self) -> i64 {
        (self.vertices + self.faces) as i64 - self.edges as i64
    }

    /// Number of holes that you can put a finger through: 0 for a ball, 1 for a ring or a mug.
    ///
    /// Holes in several parts are added up. For a surface with one side, this is the number of
    /// crosscaps: 1 for a Möbius strip and 2 for a Klein bottle.
    #[must_use]
    pub fn genus(&self) -> usize {
        // A ball has a characteristic of 2. Each border takes 1 away, and each handle 2.
        let missing = (2 * self.parts - self.borders) as i64 - self.euler_characteristic();
        let missing = usize::try_from(missing).unwrap_or(0);
        if self.two_sided {
            missing / 2
        } else {
            missing
        }
    }
}

/// An edge with the triangles beside it.
#[derive(Clone, Copy, Debug)]
struct Edge {
    /// Both ends, as numbers of fans.
    ends: [usize; 2],
    faces: [usize; 2],
    /// Whether both triangles are turned the same way.
    agrees: bool,
}

impl Edge {
    fn is_border(&self) -> bool {
        self.faces[1] == OUTSIDE
    }
}

/// Stands for the missing triangle at a border.
const OUTSIDE: usize = usize::MAX;

/// A welded mesh that knows its edges.
///
/// Its vertices are fans: triangles around a position that hang together by their edges. Where two
/// parts of a surface touch in a point, there are two of them.
struct Surface {
    mesh: TriMesh,
    /// Number of the fan at each corner of each triangle.
    corners: Vec<[usize; 3]>,
    /// Vertex of the mesh that each fan is at.
    fans: Vec<u32>,
    edges: Vec<Edge>,
}

/// The first member of the set of `i`, which all links in `parent` lead to.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Makes one set of the sets of `a` and `b`. Returns false if they were one already.
fn join(parent: &mut [usize], a: usize, b: usize) -> bool {
    let (a, b) = (root(parent, a), root(parent, b));
    parent[a.max(b)] = a.min(b);
    a != b
}

impl Surface {
    fn new(mesh: &TriMesh) -> Result<Self, GeometryError> {
        let mesh = mesh.welded();
        if mesh.indices.is_empty() {
            return Err(GeometryError::EmptyInput);
        }
        // Side k of triangle t goes from corner k to the next one, and has the number 3 t + k.
        let after = |side: usize| side - side % 3 + (side + 1) % 3;
        let at = |corner: usize| mesh.indices[corner / 3][corner % 3];
        let mut beside: FastMap<[u32; 2], [usize; 2]> = FastMap::default();
        let mut order = Vec::new();
        for side in 0..3 * mesh.indices.len() {
            let (a, b) = (at(side), at(after(side)));
            let key = [a.min(b), a.max(b)];
            match beside.get_mut(&key) {
                None => {
                    beside.insert(key, [side, OUTSIDE]);
                    order.push(key);
                }
                Some([_, second]) if *second == OUTSIDE => *second = side,
                Some(_) => {
                    return Err(GeometryError::NonManifold(
                        "more than two triangles share an edge".to_string(),
                    ));
                }
            }
        }

        // Corners at the same vertex belong together if a shared edge leads from one to the other.
        let mut parent: Vec<usize> = (0..3 * mesh.indices.len()).collect();
        for [first, second] in beside.values().copied().filter(|s| s[1] != OUTSIDE) {
            for corner in [first, after(first)] {
                let same = [second, after(second)]
                    .into_iter()
                    .find(|&c| at(c) == at(corner));
                if let Some(same) = same {
                    join(&mut parent, corner, same);
                }
            }
        }
        let mut fans = Vec::new();
        let mut number = vec![usize::MAX; parent.len()];
        for corner in 0..parent.len() {
            let first = root(&mut parent, corner);
            if first == corner {
                number[corner] = fans.len();
                fans.push(at(corner));
            }
            number[corner] = number[first];
        }

        let edges = order.iter().map(|key| {
            let [first, second] = beside[key];
            let twin = second != OUTSIDE;
            Edge {
                ends: [number[first], number[after(first)]],
                faces: [first / 3, if twin { second / 3 } else { OUTSIDE }],
                agrees: !twin || at(first) != at(second),
            }
        });
        let edges = edges.collect();
        let corners = number.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
        Ok(Self {
            corners,
            fans,
            edges,
            mesh,
        })
    }

    fn topology(&self) -> Topology {
        let faces = self.corners.len();
        // Face f has the number 2 f, and its back 2 f + 1. A walk over an edge between triangles
        // that are turned differently changes from fronts to backs.
        let mut sides: Vec<usize> = (0..2 * faces).collect();
        let mut whole: Vec<usize> = (0..faces).collect();
        let mut parts = faces;
        for edge in self.edges.iter().filter(|e| !e.is_border()) {
            let [a, b] = edge.faces;
            parts -= usize::from(join(&mut whole, a, b));
            let flip = usize::from(!edge.agrees);
            join(&mut sides, 2 * a, 2 * b + flip);
            join(&mut sides, 2 * a + 1, 2 * b + 1 - flip);
        }
        let two_sided = (0..faces).all(|f| root(&mut sides, 2 * f) != root(&mut sides, 2 * f + 1));

        // Each vertex on a border has two edges there, so they make closed lines.
        let mut lines: Vec<usize> = (0..self.fans.len()).collect();
        let mut on_border = vec![false; self.fans.len()];
        let mut joined = 0;
        for edge in self.edges.iter().filter(|e| e.is_border()) {
            let [a, b] = edge.ends;
            on_border[a] = true;
            on_border[b] = true;
            joined += usize::from(join(&mut lines, a, b));
        }
        Topology {
            vertices: self.fans.len(),
            edges: self.edges.len(),
            faces,
            parts,
            borders: on_border.iter().filter(|b| **b).count() - joined,
            two_sided,
        }
    }

    fn place(&self, fan: usize) -> [f64; 3] {
        self.mesh.positions[self.fans[fan] as usize].map(f64::from)
    }
}

/// Two trees that never cross, and the edges that neither of them can use.
///
/// The first tree connects all vertices along edges. The second one connects all triangles across
/// edges, but only those that the first tree left out. On a ball, that is all of them. Every hole
/// leaves two more edges. Each one closes a loop with the first tree, and none of these loops can
/// shrink to a point.
///
/// The first tree has the shortest ways from the start, and the second one takes the edges with the
/// longest loops first. What is left are the shortest loops through the start (Erickson and
/// Whittlesey, 2005).
///
/// # Examples
///
/// ```
/// use geometry::{topology::TreeCotree, TriMesh};
/// let ring = TriMesh::torus(1.0, 0.3, 40, 16);
/// assert_eq!(TreeCotree::new(&ring, 0)?.loops.len(), 2);
/// assert!(TreeCotree::new(&TriMesh::icosphere(1.0, 2), 0)?.loops.is_empty());
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Debug)]
pub struct TreeCotree {
    /// Edges of the tree over the vertices, each from the start outward, the closest ones first.
    pub tree: Vec<[u32; 2]>,
    /// Pairs of triangles that the second tree connects, in the order of a walk through it.
    pub cotree: Vec<[u32; 2]>,
    /// The edges that are left.
    pub left: Vec<[u32; 2]>,
    /// For each edge that is left, the vertices along its loop. The last one is a neighbor of the
    /// first. The way that the loop has in common with itself is left out.
    pub loops: Vec<Vec<u32>>,
}

impl TreeCotree {
    /// Finds both trees and the loops. `start` is the vertex where all loops come by.
    ///
    /// If the surface has borders, there is one loop less than twice the number of holes plus the
    /// number of borders, because the last border is all other loops together.
    ///
    /// # Errors
    ///
    /// Fails in the same cases as [`Topology::of`], and with [`GeometryError::InvalidParameter`] if
    /// there is no such vertex or if the surface has more than one part.
    pub fn new(mesh: &TriMesh, start: usize) -> Result<Self, GeometryError> {
        let surface = Surface::new(mesh)?;
        let start = surface.fans.iter().position(|&v| v as usize == start);
        let Some(start) = start else {
            return Err(GeometryError::InvalidParameter(
                "no triangle uses the start".to_string(),
            ));
        };
        if surface.topology().parts > 1 {
            return Err(GeometryError::InvalidParameter(
                "the surface has more than one part".to_string(),
            ));
        }
        let lengths: Vec<f64> = surface
            .edges
            .iter()
            .map(|e| distance(surface.place(e.ends[0]), surface.place(e.ends[1])))
            .collect();
        let (from, far, order) = shortest_ways(&surface, &lengths, start);

        // The tree over the triangles takes the edges with the longest loops first.
        let mut in_tree = vec![false; surface.edges.len()];
        from.iter()
            .flatten()
            .for_each(|&(edge, _)| in_tree[edge] = true);
        let mut others: Vec<usize> = (0..surface.edges.len()).filter(|e| !in_tree[*e]).collect();
        let around = |e: usize| {
            let [a, b] = surface.edges[e].ends;
            far[a] + far[b] + lengths[e]
        };
        others.sort_by(|a, b| around(*b).total_cmp(&around(*a)).then(a.cmp(b)));
        // Everything outside of the borders is one more triangle.
        let faces = surface.corners.len();
        let number = |face: usize| face.min(faces);
        let mut parent: Vec<usize> = (0..=faces).collect();
        let mut beside = vec![Vec::new(); faces + 1];
        let mut left = Vec::new();
        for e in others {
            let [a, b] = surface.edges[e].faces.map(number);
            if join(&mut parent, a, b) {
                beside[a].push(b);
                beside[b].push(a);
            } else {
                left.push(e);
            }
        }

        let vertex = |fan: usize| surface.fans[fan];
        let loops = left.iter().map(|&e| {
            let way = |mut v: usize| {
                let mut way = vec![v];
                while let Some((_, before)) = from[v] {
                    v = before;
                    way.push(v);
                }
                way
            };
            let [mut there, mut back] = surface.edges[e].ends.map(way);
            // Both ways lead to the start. Where they run together, only their last meeting counts.
            while there.len() > 1
                && back.len() > 1
                && there[there.len() - 2] == back[back.len() - 2]
            {
                there.pop();
                back.pop();
            }
            back.pop();
            there.extend(back.into_iter().rev());
            there.into_iter().map(vertex).collect()
        });
        let loops = loops.collect();
        let tree = order.iter().filter_map(|&v| {
            let (_, before) = from[v]?;
            Some([vertex(before), vertex(v)])
        });
        Ok(Self {
            tree: tree.collect(),
            cotree: walk(&beside, if beside[faces].is_empty() { 0 } else { faces })
                .into_iter()
                .filter(|pair| pair.iter().all(|f| *f < faces))
                .map(|pair| pair.map(|f| f as u32))
                .collect(),
            left: left
                .iter()
                .map(|&e| surface.edges[e].ends.map(vertex))
                .collect(),
            loops,
        })
    }

    /// Length of all loops together.
    #[must_use]
    pub fn length(&self, mesh: &TriMesh) -> f64 {
        let places = mesh.welded().positions;
        let place = |v: &u32| places[*v as usize].map(f64::from);
        let line = |line: &Vec<u32>| line.iter().map(place).collect::<Vec<_>>();
        self.loops.iter().map(|l| loop_length(&line(l))).sum()
    }
}

/// For each vertex, the edge and the vertex before it on the shortest way from the start.
type Before = Vec<Option<(usize, usize)>>;

/// Dijkstra's algorithm. Returns the way back, the distances, and the vertices by distance.
fn shortest_ways(
    surface: &Surface,
    lengths: &[f64],
    start: usize,
) -> (Before, Vec<f64>, Vec<usize>) {
    let count = surface.fans.len();
    let mut around = vec![Vec::new(); count];
    for (e, edge) in surface.edges.iter().enumerate() {
        let [a, b] = edge.ends;
        around[a].push((e, b));
        around[b].push((e, a));
    }
    let mut far = vec![f64::INFINITY; count];
    let mut from = vec![None; count];
    let mut done = vec![false; count];
    let mut order = Vec::with_capacity(count);
    far[start] = 0.0;
    // Distances are not negative, so their bits have the same order as the numbers.
    let mut queue = BinaryHeap::from([Reverse((0_u64, start))]);
    while let Some(Reverse((_, v))) = queue.pop() {
        if std::mem::replace(&mut done[v], true) {
            continue;
        }
        order.push(v);
        for &(e, next) in &around[v] {
            let new = far[v] + lengths[e];
            if new < far[next] {
                far[next] = new;
                from[next] = Some((e, v));
                queue.push(Reverse((new.to_bits(), next)));
            }
        }
    }
    (from, far, order)
}

/// The links of a tree in the order in which a walk through it finds them.
fn walk(beside: &[Vec<usize>], start: usize) -> Vec<[usize; 2]> {
    let mut seen = vec![false; beside.len()];
    seen[start] = true;
    let mut queue = VecDeque::from([start]);
    let mut links = Vec::with_capacity(beside.len());
    while let Some(a) = queue.pop_front() {
        for &b in &beside[a] {
            if !std::mem::replace(&mut seen[b], true) {
                links.push([a, b]);
                queue.push_back(b);
            }
        }
    }
    links
}

/// How much is missing from a full turn at each vertex, in radians.
///
/// It is 0 where the surface is flat, positive at the tip of a cone and negative on a saddle. On a
/// border, half a turn counts as flat. All of them together are always `TAU` times
/// [`Topology::euler_characteristic`], no matter how the surface is bent (Descartes, Gauss and
/// Bonnet).
///
/// # Errors
///
/// Fails in the same cases as [`Topology::of`].
///
/// # Examples
///
/// ```
/// use std::f64::consts::TAU;
/// use geometry::{topology::angle_defects, TriMesh};
/// let cube = TriMesh::cuboid([1.0; 3]);
/// // Three right angles meet at each corner, so a quarter turn is missing at each one.
/// assert!((angle_defects(&cube)?[0] - TAU / 4.0).abs() < 1e-6);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
pub fn angle_defects(mesh: &TriMesh) -> Result<Vec<f64>, GeometryError> {
    let surface = Surface::new(mesh)?;
    let mut missing = vec![TAU; surface.fans.len()];
    for edge in surface.edges.iter().filter(|e| e.is_border()) {
        // Two edges of the border meet at each vertex there.
        edge.ends.iter().for_each(|&v| missing[v] -= PI / 2.0);
    }
    for corners in &surface.corners {
        let p = corners.map(|v| surface.place(v));
        for k in 0..3 {
            missing[corners[k]] -= angle(p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
        }
    }
    let mut all = vec![0.0; surface.mesh.positions.len()];
    for (fan, value) in missing.into_iter().enumerate() {
        all[surface.fans[fan] as usize] += value;
    }
    Ok(all)
}

/// Length of a closed line, with the way from its last point back to the first.
#[must_use]
pub fn loop_length(points: &[[f64; 3]]) -> f64 {
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| distance(*a, *b)).sum()
}

/// Pulls a closed line tight on the surface where `field` is zero, like a rubber band.
///
/// In every step, each point moves toward the middle of its two neighbors, and then back onto the
/// surface along the slope of the field. The line never leaves the surface, so it cannot jump over a
/// hole. If it can shrink to a point, it does.
///
/// `field` should be smooth near the surface and have a slope there, like a signed distance.
/// [`loop_length`] tells how much shorter the line got.
///
/// # Examples
///
/// ```
/// use geometry::topology::tighten;
/// let ball = |[x, y, z]: [f64; 3]| (x * x + y * y + z * z).sqrt() - 1.0;
/// let mut band: Vec<[f64; 3]> = (0..60)
///     .map(|i| (0.1 * std::f64::consts::PI / 3.0 * f64::from(i)).sin_cos())
///     .map(|(sin, cos)| [0.8 * cos, 0.6, 0.8 * sin])
///     .collect();
/// tighten(&mut band, ball, 5000);
/// assert!((band[0][1] - 1.0).abs() < 1e-3, "it slips over the top");
/// ```
pub fn tighten(band: &mut [[f64; 3]], field: impl Fn([f64; 3]) -> f64, steps: usize) {
    let count = band.len();
    if count < 3 {
        return;
    }
    for _ in 0..steps {
        // Every second point at a time, so that neighbors do not chase each other.
        for first in 0..2 {
            for i in (first..count).step_by(2) {
                let (a, b) = (band[(i + count - 1) % count], band[(i + 1) % count]);
                let middle = [0, 1, 2].map(|k| 0.5 * (a[k] + b[k]));
                band[i] = onto_surface(middle, &field);
            }
        }
    }
}

/// Moves a point along the slope of a field to where the field is zero.
fn onto_surface(mut p: [f64; 3], field: &impl Fn([f64; 3]) -> f64) -> [f64; 3] {
    const STEP: f64 = 1e-4;
    for _ in 0..3 {
        let value = field(p);
        let slope = [0, 1, 2].map(|k| {
            let [mut up, mut down] = [p, p];
            up[k] += STEP;
            down[k] -= STEP;
            (field(up) - field(down)) / (2.0 * STEP)
        });
        let steep: f64 = slope.iter().map(|s| s * s).sum();
        if steep < 1e-12 {
            break;
        }
        p = [0, 1, 2].map(|k| p[k] - value * slope[k] / steep);
    }
    p
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let square = |k: usize| (a[k] - b[k]).powi(2);
    (square(0) + square(1) + square(2)).sqrt()
}

/// Angle at `p` between the directions to `a` and `b`.
fn angle(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let (u, v) = (
        [0, 1, 2].map(|k| a[k] - p[k]),
        [0, 1, 2].map(|k| b[k] - p[k]),
    );
    let cross = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let dot: f64 = (0..3).map(|k| u[k] * v[k]).sum();
    distance(cross, [0.0; 3]).atan2(dot)
}
