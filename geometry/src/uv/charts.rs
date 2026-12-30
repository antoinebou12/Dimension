//! Divides a surface into charts, and opens each chart so that it can lie flat.

use super::{cross, dot, length, sub, P3};
use crate::hash::FastMap;
use crate::{GeometryError, TriMesh};
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

pub(super) const NONE: u32 = u32::MAX;
/// Rounds that move the seeds of the charts to their middle.
const ROUNDS: usize = 4;

/// A mesh with joined corners, and the neighbors of each triangle.
pub(super) struct Surface {
    points: Vec<P3>,
    /// Joined corners. A triangle with two corners at one place has [`NONE`] three times.
    pub corners: Vec<[u32; 3]>,
    normals: Vec<P3>,
    pub areas: Vec<f64>,
    middles: Vec<P3>,
    /// Side `3 t + k` runs from corner k to the next one. This is the same side of the neighbor.
    across: Vec<u32>,
}

/// Part of the surface that will be flat.
pub(super) struct Chart {
    pub triangles: Vec<u32>,
    /// Corners of the triangles, numbered within the chart. Both sides of a cut have their own.
    pub corners: Vec<[u32; 3]>,
    pub points: Vec<P3>,
    /// Sides at the border and along cuts.
    pub border: Vec<[u32; 2]>,
}

/// Where each vertex goes when vertices at the same place are joined, and one vertex per place.
pub(super) fn joined(positions: &[[f32; 3]]) -> (Vec<u32>, Vec<u32>) {
    let mut seen: FastMap<[u32; 3], u32> = FastMap::default();
    let mut first = Vec::new();
    let place = positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            // Adding zero turns -0.0 into 0.0, which is the same place.
            *seen
                .entry(p.map(|v| (v + 0.0).to_bits()))
                .or_insert_with(|| {
                    first.push(i as u32);
                    first.len() as u32 - 1
                })
        })
        .collect();
    (place, first)
}

/// For each side `3 t + k` the same side of the neighbor, or [`NONE`] at a border and where more
/// than two triangles meet.
pub(super) fn neighbors(corners: &[[u32; 3]]) -> Vec<u32> {
    let mut sides: Vec<(u32, u32, u32)> = Vec::with_capacity(3 * corners.len());
    for (t, c) in corners.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (c[k], c[(k + 1) % 3]);
            if a != b {
                sides.push((a.min(b), a.max(b), (3 * t + k) as u32));
            }
        }
    }
    sides.sort_unstable();
    let start = |side: u32| corners[side as usize / 3][side as usize % 3];
    let mut across = vec![NONE; 3 * corners.len()];
    for run in sides.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        if let [(_, _, a), (_, _, b)] = *run {
            if start(a) != start(b) {
                (across[a as usize], across[b as usize]) = (b, a);
            }
        }
    }
    across
}

impl Surface {
    pub fn new(mesh: &TriMesh) -> Result<Self, GeometryError> {
        if mesh.indices.is_empty() {
            return Err(GeometryError::EmptyInput);
        }
        if !mesh.positions.iter().flatten().all(|v| v.is_finite()) {
            return Err(GeometryError::InvalidParameter(
                "a position is not a number".into(),
            ));
        }
        let (place, first) = joined(&mesh.positions);
        let points: Vec<P3> = first
            .iter()
            .map(|&i| mesh.positions[i as usize].map(f64::from))
            .collect();
        let corners: Vec<[u32; 3]> = mesh
            .indices
            .iter()
            .map(|t| t.map(|v| place[v as usize]))
            .map(|c| {
                if c[0] == c[1] || c[1] == c[2] || c[2] == c[0] {
                    [NONE; 3]
                } else {
                    c
                }
            })
            .collect();
        let mut surface = Self {
            across: neighbors(&corners),
            normals: Vec::with_capacity(corners.len()),
            areas: Vec::with_capacity(corners.len()),
            middles: Vec::with_capacity(corners.len()),
            corners,
            points,
        };
        for c in &surface.corners {
            let (mut normal, mut middle, mut double) = ([0.0; 3], [0.0; 3], 0.0);
            if c[0] != NONE {
                let [p, q, r] = c.map(|v| surface.points[v as usize]);
                normal = cross(sub(q, p), sub(r, p));
                middle = [0, 1, 2].map(|k| (p[k] + q[k] + r[k]) / 3.0);
                double = length(normal);
            }
            if double > 0.0 {
                normal = normal.map(|v| v / double);
            }
            surface.normals.push(normal);
            surface.areas.push(0.5 * double);
            surface.middles.push(middle);
        }
        if surface.areas.iter().sum::<f64>() > 0.0 {
            Ok(surface)
        } else {
            Err(GeometryError::DegenerateMesh("it has no area".into()))
        }
    }

    /// The triangle on the other side of a side.
    fn neighbor(&self, side: usize) -> Option<usize> {
        let other = self.across[side];
        (other != NONE).then_some(other as usize / 3)
    }

    /// Whether the surface bends by less than the limit across a side.
    fn smooth(&self, side: usize, least: f64) -> bool {
        self.neighbor(side)
            .is_some_and(|other| self.fits(other, self.normals[side / 3], least))
    }

    /// A triangle without an area has no normal, and fits everywhere.
    fn fits(&self, triangle: usize, normal: P3, least: f64) -> bool {
        self.areas[triangle] == 0.0
            || length(normal) == 0.0
            || dot(self.normals[triangle], normal) >= least
    }

    fn mean_normal(&self, triangles: &[u32]) -> P3 {
        let mut sum = [0.0; 3];
        for &t in triangles {
            let t = t as usize;
            sum = [0, 1, 2].map(|k| sum[k] + self.areas[t] * self.normals[t][k]);
        }
        let size = length(sum);
        sum.map(|v| if size > 0.0 { v / size } else { 0.0 })
    }

    /// Groups of triangles that bend by less than `max_angle` from side to side, and whose normals
    /// are not farther than that from the mean normal of the group.
    pub fn charts(&self, max_angle: f64) -> Vec<Vec<u32>> {
        // A bend of exactly the limit always ends a chart, whatever the rounding.
        let least = max_angle.cos() + 1e-6;
        let mut by_area: Vec<u32> = (0..self.corners.len() as u32)
            .filter(|t| self.corners[*t as usize][0] != NONE)
            .collect();
        by_area.sort_by(|a, b| self.areas[*b as usize].total_cmp(&self.areas[*a as usize]));

        let mut seeds: Vec<(u32, P3)> = Vec::new();
        let mut charts = Vec::new();
        for _ in 0..ROUNDS {
            let mut owner = vec![NONE; self.corners.len()];
            self.grow(&seeds, 0, &mut owner, least);
            for &t in &by_area {
                if owner[t as usize] == NONE {
                    seeds.push((t, self.normals[t as usize]));
                    self.grow(&seeds, seeds.len() - 1, &mut owner, least);
                }
            }
            charts = vec![Vec::new(); seeds.len()];
            for &t in &by_area {
                charts[owner[t as usize] as usize].push(t);
            }
            charts.retain(|chart| !chart.is_empty());
            seeds = charts.iter().map(|c| self.middle(c, least)).collect();
        }
        self.merge(charts, least)
    }

    /// The triangle in the middle of a chart, and the mean normal.
    fn middle(&self, chart: &[u32], least: f64) -> (u32, P3) {
        let normal = self.mean_normal(chart);
        let (mut sum, mut area) = ([0.0; 3], f64::MIN_POSITIVE);
        for &t in chart {
            let t = t as usize;
            area += self.areas[t];
            sum = [0, 1, 2].map(|k| sum[k] + self.areas[t] * self.middles[t][k]);
        }
        let center = sum.map(|v| v / area);
        let cost = |t: u32| {
            let off = sub(self.middles[t as usize], center);
            dot(off, off) / area + 4.0 * (1.0 - dot(self.normals[t as usize], normal))
        };
        let best = chart
            .iter()
            .copied()
            .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
            .expect("a chart has triangles");
        if self.fits(best as usize, normal, least) {
            (best, normal)
        } else {
            (best, self.normals[best as usize])
        }
    }

    /// Spreads from the seeds `from..` over triangles without an owner, the nearest one first.
    fn grow(&self, seeds: &[(u32, P3)], from: usize, owner: &mut [u32], least: f64) {
        let mut heap: BinaryHeap<Reverse<(Rank, u32, u32)>> = BinaryHeap::new();
        for (chart, (t, _)) in seeds.iter().enumerate().skip(from) {
            heap.push(Reverse((Rank(0.0), *t, chart as u32)));
        }
        while let Some(Reverse((Rank(way), t, chart))) = heap.pop() {
            let t = t as usize;
            if owner[t] != NONE {
                continue;
            }
            owner[t] = chart;
            let normal = seeds[chart as usize].1;
            for side in 3 * t..3 * t + 3 {
                let Some(next) = self.neighbor(side).filter(|n| owner[*n] == NONE) else {
                    continue;
                };
                if self.smooth(side, least) && self.fits(next, normal, least) {
                    let step = length(sub(self.middles[next], self.middles[t]));
                    let turn = 1.0 - dot(self.normals[next], normal);
                    let way = Rank(way + step * (1.0 + 2.0 * turn));
                    heap.push(Reverse((way, next as u32, chart)));
                }
            }
        }
    }

    /// Joins neighbors, the smallest first, as long as the normals of both stay close enough.
    fn merge(&self, mut charts: Vec<Vec<u32>>, least: f64) -> Vec<Vec<u32>> {
        let mut owner = vec![NONE; self.corners.len()];
        for (c, chart) in charts.iter().enumerate() {
            chart.iter().for_each(|t| owner[*t as usize] = c as u32);
        }
        let area = |chart: &[u32]| chart.iter().map(|t| self.areas[*t as usize]).sum::<f64>();
        let mut queue: BinaryHeap<Reverse<(Rank, u32)>> = (0..)
            .zip(&charts)
            .map(|(c, chart)| Reverse((Rank(area(chart)), c)))
            .collect();
        while let Some(Reverse((_, small))) = queue.pop() {
            for other in self.neighbors_of(&charts[small as usize], small, &owner, least) {
                let mut both = charts[small as usize].clone();
                both.extend(&charts[other as usize]);
                let normal = self.mean_normal(&both);
                if both.iter().all(|t| self.fits(*t as usize, normal, least)) {
                    charts[small as usize].clear();
                    both.iter().for_each(|t| owner[*t as usize] = other);
                    queue.push(Reverse((Rank(area(&both)), other)));
                    charts[other as usize] = both;
                    break;
                }
            }
        }
        charts.retain(|chart| !chart.is_empty());
        charts
    }

    /// Charts next to a chart, the one with the longest smooth border first.
    fn neighbors_of(&self, chart: &[u32], own: u32, owner: &[u32], least: f64) -> Vec<u32> {
        let mut shared: FastMap<u32, f64> = FastMap::default();
        for &t in chart {
            for side in 3 * t as usize..3 * t as usize + 3 {
                let next = self.neighbor(side).map(|n| owner[n]);
                if let Some(next) = next.filter(|n| *n != own && self.smooth(side, least)) {
                    let c = self.corners[t as usize];
                    let [p, q] = [c[side % 3], c[(side + 1) % 3]].map(|v| self.points[v as usize]);
                    *shared.entry(next).or_default() += length(sub(p, q));
                }
            }
        }
        let mut shared: Vec<(u32, f64)> = shared.into_iter().collect();
        shared.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        shared.into_iter().map(|(chart, _)| chart).collect()
    }

    /// Divides a chart into two connected parts, around two triangles that are far apart.
    pub fn halves(&self, chart: &[u32]) -> [Vec<u32>; 2] {
        let (_, a) = self.spread(chart, &chart[..1]);
        let (_, b) = self.spread(chart, &[a]);
        let (owner, _) = self.spread(chart, &[a, b]);
        [0, 1].map(|half| {
            let own = chart.iter().zip(&owner).filter(|(_, o)| **o == half);
            own.map(|(t, _)| *t).collect()
        })
    }

    /// The nearest seed for each triangle of a chart, and the triangle that is farthest from all.
    fn spread(&self, chart: &[u32], seeds: &[u32]) -> (Vec<u32>, u32) {
        let place: FastMap<u32, usize> = chart.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        let mut owner = vec![NONE; chart.len()];
        let mut last = seeds[0];
        let mut heap: BinaryHeap<_> = (0..)
            .zip(seeds)
            .map(|(seed, t)| Reverse((Rank(0.0), *t, seed)))
            .collect();
        while let Some(Reverse((Rank(way), t, seed))) = heap.pop() {
            if owner[place[&t]] != NONE {
                continue;
            }
            owner[place[&t]] = seed;
            last = t;
            for side in 3 * t as usize..3 * t as usize + 3 {
                let next = self.neighbor(side).map(|n| n as u32);
                if let Some(next) = next.filter(|n| place.contains_key(n)) {
                    let step = sub(self.middles[next as usize], self.middles[t as usize]);
                    heap.push(Reverse((Rank(way + length(step)), next, seed)));
                }
            }
        }
        (owner, last)
    }

    /// Cuts a chart open until it is a disc, along as few sides as possible.
    ///
    /// First, only the sides that a walk over all triangles crosses hold together, which always
    /// gives a disc. Then each cut that ends inside of the chart closes again from its end. What
    /// is left are the ways between holes (Gu, Gortler, Hoppe, *Geometry Images*, 2002). A flat
    /// chart keeps its holes, because it needs no cut to lie flat.
    pub fn open(&self, triangles: &[u32]) -> Chart {
        let local: FastMap<u32, u32> = (0..).zip(triangles).map(|(i, t)| (*t, i)).collect();
        let sides = 3 * triangles.len();
        let twins: Vec<Option<usize>> = (0..sides)
            .map(|side| {
                let other = self.across[3 * triangles[side / 3] as usize + side % 3];
                let found = local.get(&(other / 3)).filter(|_| other != NONE)?;
                Some((3 * found + other % 3) as usize)
            })
            .collect();
        let normal = self.mean_normal(triangles);
        let flat = |t: &u32| self.fits(*t as usize, normal, 1.0 - 1e-6);
        let holds = if triangles.iter().all(flat) {
            twins.iter().map(Option::is_some).collect()
        } else {
            let mut holds = self.walk(triangles, &twins);
            self.close_ends(triangles, &twins, &mut holds);
            holds
        };

        // Corners are the same vertex if a side that holds connects them.
        let mut group: Vec<u32> = (0..sides as u32).collect();
        let next = |side: usize| side - side % 3 + (side + 1) % 3;
        for (side, other) in twins.iter().enumerate() {
            let Some(other) = other.filter(|_| holds[side]) else {
                continue;
            };
            for (a, b) in [(side, next(other)), (next(side), other)] {
                let [a, b] = [a, b].map(|c| root(&mut group, c as u32));
                group[a.max(b) as usize] = a.min(b);
            }
        }
        let mut number = vec![NONE; sides];
        let mut points = Vec::new();
        let mut corners = vec![[0; 3]; triangles.len()];
        for corner in 0..sides {
            let first = root(&mut group, corner as u32) as usize;
            if number[first] == NONE {
                number[first] = points.len() as u32;
                let [vertex, _] = self.ends(triangles, corner);
                points.push(self.points[vertex as usize]);
            }
            corners[corner / 3][corner % 3] = number[first];
        }
        let border = (0..sides)
            .filter(|side| !holds[*side])
            .map(|side| [side, next(side)].map(|c| corners[c / 3][c % 3]))
            .collect();
        Chart {
            triangles: triangles.to_vec(),
            corners,
            points,
            border,
        }
    }

    /// Vertices at the two ends of a side of a chart.
    fn ends(&self, triangles: &[u32], side: usize) -> [u32; 2] {
        let c = self.corners[triangles[side / 3] as usize];
        [c[side % 3], c[(side + 1) % 3]]
    }

    /// The sides that the shortest ways from the first triangle to all others cross.
    fn walk(&self, triangles: &[u32], twins: &[Option<usize>]) -> Vec<bool> {
        let mut crossed = vec![false; twins.len()];
        let mut seen = vec![false; triangles.len()];
        let mut heap = BinaryHeap::from([Reverse((Rank(0.0), 0, None::<usize>))]);
        while let Some(Reverse((Rank(way), t, through))) = heap.pop() {
            if std::mem::replace(&mut seen[t], true) {
                continue;
            }
            if let Some(side) = through {
                crossed[side] = true;
                crossed[twins[side].expect("a way leads to a neighbor")] = true;
            }
            for (k, twin) in twins[3 * t..3 * t + 3].iter().enumerate() {
                if let Some(next) = twin.map(|s| s / 3).filter(|n| !seen[*n]) {
                    let [a, b] = [t, next].map(|i| self.middles[triangles[i] as usize]);
                    let way = Rank(way + length(sub(a, b)));
                    heap.push(Reverse((way, next, Some(3 * t + k))));
                }
            }
        }
        crossed
    }

    /// Closes cuts from their ends inside of a chart.
    fn close_ends(&self, triangles: &[u32], twins: &[Option<usize>], holds: &mut [bool]) {
        let mut lines: FastMap<u32, Vec<usize>> = FastMap::default();
        let mut cuts = 0;
        for side in 0..twins.len() {
            // Both sides of a cut are one line.
            if !holds[side] && twins[side].is_none_or(|other| side < other) {
                cuts += usize::from(twins[side].is_some());
                for v in self.ends(triangles, side) {
                    lines.entry(v).or_default().push(side);
                }
            }
        }
        // A closed surface needs a cut of at least two sides to open.
        let least = if twins.iter().all(Option::is_some) {
            2
        } else {
            0
        };
        let single = lines.iter().filter(|(_, own)| own.len() == 1);
        let mut ends: Vec<u32> = single.map(|(v, _)| *v).collect();
        ends.sort_unstable();
        while let Some(end) = ends.pop() {
            let [side] = lines[&end][..] else { continue };
            let Some(other) = twins[side].filter(|_| cuts > least) else {
                continue;
            };
            cuts -= 1;
            (holds[side], holds[other]) = (true, true);
            for v in self.ends(triangles, side) {
                let own = lines.get_mut(&v).expect("both ends are in the table");
                own.retain(|line| *line != side);
                if own.len() == 1 {
                    ends.push(v);
                }
            }
        }
    }
}

fn root(group: &mut [u32], mut i: u32) -> u32 {
    while group[i as usize] != i {
        group[i as usize] = group[group[i as usize] as usize];
        i = group[i as usize];
    }
    i
}

/// A number that can be sorted.
#[derive(Clone, Copy, PartialEq)]
struct Rank(f64);

impl Eq for Rank {}

impl PartialOrd for Rank {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rank {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}
