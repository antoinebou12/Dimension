//! Flat pieces of cloth, and which of their edges are sewn together.

use super::form::Form;
use crate::more_statistic::Pcg32;
use crate::shapes::delaunay::Triangulation;
use std::f64::consts::TAU;

/// A thread of a seam, or of a tape that keeps an edge from getting longer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thread {
    /// Numbers of the two particles.
    pub ends: [u32; 2],
    /// Its length now.
    pub length: f32,
    /// A seam only pulls, and it gets shorter until its length is 0.
    pub is_seam: bool,
}

/// What happens to an edge of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// Sewn to the same edge of the other piece.
    Sewn,
    /// A tape keeps its length.
    Taped,
    /// Nothing.
    Open,
}

/// The path along one edge of a piece, and what happens to it. It ends where the next one starts.
type Side = (Vec<[f64; 2]>, Edge);

/// The pieces of a garment, cut into triangles and laid out around the dress form.
#[derive(Debug, Clone, Default)]
pub struct Pattern {
    /// Where each particle is in the flat piece, in meters.
    pub flat: Vec<[f32; 2]>,
    /// Particles of each triangle. The outside of the cloth sees them counterclockwise.
    pub triangles: Vec<[u32; 3]>,
    /// Where each particle starts in space.
    pub start: Vec<[f32; 3]>,
    /// Seams and tapes.
    pub threads: Vec<Thread>,
    /// The number of the first particle of each piece.
    pub pieces: Vec<u32>,
    /// Particles along the outline of each piece, in order.
    pub outlines: Vec<Vec<u32>>,
}

/// Distance of the pieces from the middle of the form at the start.
const APART: f32 = 0.2;

impl Pattern {
    /// A skirt from two equal pieces. `waist` is the length around the waist in meters, and `flare`
    /// tells how much of a full circle both pieces cover: 0 is a tube, and 1 is a circle with a
    /// hole. Below about 0.3, it is too narrow for the hips of the dress form and has to stretch.
    /// It has about `particles` particles.
    ///
    /// # Panics
    ///
    /// If a number is not positive, or `flare` is not from 0 to 1.
    #[must_use]
    pub fn skirt(waist: f64, length: f64, flare: f64, particles: usize) -> Self {
        assert!(waist > 0.0 && length > 0.0 && (0.0..=1.0).contains(&flare));
        // The upper edge of a piece is an arc with the length of half of the waist.
        let angle = 0.5 * TAU * flare.max(1e-4);
        let radius = 0.5 * waist / angle;
        let top = f64::from(Form::WAIST);
        let at = |share: f64, down: f64| {
            let turn = angle * (share - 0.5);
            let far = radius + down;
            [far * turn.sin(), top + radius - far * turn.cos()]
        };
        let line = |from: [f64; 2], to: [f64; 2]| -> Vec<[f64; 2]> {
            let part = |t: f64| {
                at(
                    from[0] + t * (to[0] - from[0]),
                    from[1] + t * (to[1] - from[1]),
                )
            };
            (0..=64).map(|i| part(f64::from(i) / 64.0)).collect()
        };
        let edges = vec![
            (line([1.0, 0.0], [0.0, 0.0]), Edge::Taped),
            (line([0.0, 0.0], [0.0, length]), Edge::Sewn),
            (line([0.0, length], [1.0, length]), Edge::Open),
            (line([1.0, length], [1.0, 0.0]), Edge::Sewn),
        ];
        Self::from_two(&[edges.clone(), edges], particles)
    }

    /// A dress from two pieces with straps, which is `length` meters long below the waist. The two
    /// pieces only differ in the neckline. `flare` makes the hem wider, by up to 0.35 m on each side.
    ///
    /// # Panics
    ///
    /// If a number is not positive, or `flare` is not from 0 to 1.
    #[must_use]
    pub fn dress(waist: f64, length: f64, flare: f64, particles: usize) -> Self {
        assert!(waist > 0.0 && length > 0.0 && (0.0..=1.0).contains(&flare));
        let top = f64::from(Form::WAIST);
        let (half, hem) = (0.25 * waist, 0.27 + 0.35 * flare);
        let piece = |neck: f64| {
            // The right side from the shoulder down to the hem.
            let armhole = vec![[0.135, 1.42], [0.125, 1.33], [0.15, 1.26], [0.235, 1.22]];
            // The hips need room, whatever the hem is.
            let side = vec![
                [0.235, 1.22],
                [half, top],
                [half.max(0.262), top - 0.17],
                [hem, top - length],
            ];
            let strap = vec![[0.085, 1.44], [0.135, 1.42]];
            let neckline = vec![
                [-0.085, 1.44],
                [-0.05, neck + 0.02],
                [0.0, neck],
                [0.05, neck + 0.02],
                [0.085, 1.44],
            ];
            let left = |path: &[[f64; 2]]| -> Vec<[f64; 2]> {
                path.iter().rev().map(|p| [-p[0], p[1]]).collect()
            };
            let lower = vec![
                [-hem, top - length],
                [0.0, top - length - 0.02],
                [hem, top - length],
            ];
            // Counterclockwise, from the left end of the hem.
            let mut edges = vec![(smooth(&lower), Edge::Open)];
            let back = |path: &[[f64; 2]]| path.iter().rev().copied().collect::<Vec<_>>();
            edges.push((smooth(&back(&side)), Edge::Sewn));
            edges.push((smooth(&back(&armhole)), Edge::Taped));
            edges.push((back(&strap), Edge::Sewn));
            edges.push((smooth(&back(&neckline)), Edge::Taped));
            edges.push((left(&back(&strap)), Edge::Sewn));
            edges.push((smooth(&left(&back(&armhole))), Edge::Taped));
            edges.push((smooth(&left(&back(&side))), Edge::Sewn));
            edges
        };
        Self::from_two(&[piece(1.29), piece(1.38)], particles)
    }

    /// One flat strip of cloth without seams, for a tensile test.
    #[must_use]
    pub fn strip(width: f64, length: f64, particles: usize) -> Self {
        let corners = [[-0.5, 0.0], [0.5, 0.0], [0.5, 1.0], [-0.5, 1.0]];
        let at = |i: usize| [width * corners[i % 4][0], length * corners[i % 4][1]];
        let edges: Vec<Side> = (0..4)
            .map(|i| (vec![at(i), at(i + 1)], Edge::Open))
            .collect();
        let mut pattern = Self::default();
        pattern.add(&edges, spacing(width * length, particles), 0.0);
        pattern
    }

    /// The particles along the hem: all on an outline that no thread holds.
    #[must_use]
    pub fn hem(&self) -> Vec<u32> {
        let mut held = vec![false; self.flat.len()];
        for end in self.threads.iter().flat_map(|t| t.ends) {
            held[end as usize] = true;
        }
        let all = self.outlines.iter().flatten().copied();
        all.filter(|i| !held[*i as usize]).collect()
    }

    /// Two pieces with the same kinds of edges, one in front of the form and one behind it.
    fn from_two(pieces: &[Vec<Side>; 2], particles: usize) -> Self {
        let size: f64 = pieces.iter().map(|p| area(&outline(p))).sum();
        let spacing = spacing(size, particles);
        let mut pattern = Self::default();
        let front = pattern.add(&pieces[0], spacing, APART);
        let back = pattern.add(&pieces[1], spacing, -APART);
        for (k, (_, kind)) in pieces[0].iter().enumerate() {
            match kind {
                Edge::Sewn => {
                    for (&a, &b) in front[k].iter().zip(&back[k]) {
                        let long = 2.0 * APART;
                        pattern.threads.push(Thread {
                            ends: [a, b],
                            length: long,
                            is_seam: true,
                        });
                    }
                }
                Edge::Taped => {
                    for line in [&front[k], &back[k]] {
                        pattern.tape(line);
                    }
                }
                Edge::Open => {}
            }
        }
        // Two seams that meet in a corner have the same thread there.
        pattern.threads.sort_unstable_by_key(|t| t.ends);
        pattern.threads.dedup_by_key(|t| t.ends);
        pattern
    }

    /// Keeps the length of a line of particles.
    fn tape(&mut self, line: &[u32]) {
        for pair in line.windows(2) {
            let [a, b] = [0, 1].map(|k| self.flat[pair[k] as usize]);
            self.threads.push(Thread {
                ends: [pair[0], pair[1]],
                length: (a[0] - b[0]).hypot(a[1] - b[1]),
                is_seam: false,
            });
        }
    }

    /// Cuts a piece into triangles. Returns the particles of each edge.
    fn add(&mut self, edges: &[Side], spacing: f64, z: f32) -> Vec<Vec<u32>> {
        let first = self.flat.len() as u32;
        let mut points: Vec<[f64; 2]> = Vec::new();
        let mut lines = Vec::new();
        for (path, _) in edges {
            let even = walk(path, spacing);
            let from = first + points.len() as u32;
            // The last point of an edge is the first one of the next edge.
            let steps = even.len() as u32 - 1;
            lines.push((from..=from + steps).collect::<Vec<u32>>());
            points.extend(&even[..even.len() - 1]);
        }
        if let Some(last) = lines.last_mut().and_then(|l| l.last_mut()) {
            *last = first;
        }
        let border = points.clone();
        self.outlines
            .push((first..first + border.len() as u32).collect());
        fill(&mut points, spacing);
        // The triangles of Delaunay cover the whole hull, so some of them lie outside. Others are
        // only there because the points on a straight edge are not perfectly on one line.
        let net = Triangulation::new(&points).expect("the pieces are small");
        for corners in net.triangles() {
            let [a, b, c] = corners.map(|i| points[i]);
            let middle = [0, 1].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            if is_inside(&border, middle) && area(&[a, b, c]) > 0.02 * spacing * spacing {
                let [a, b, c] = corners.map(|i| first + i as u32);
                // The outside of the piece behind the form faces away from the other one.
                self.triangles
                    .push(if z < 0.0 { [a, c, b] } else { [a, b, c] });
            }
        }
        self.pieces.push(first);
        for [x, y] in points.iter().map(|p| p.map(|v| v as f32)) {
            self.flat.push([x, y]);
            self.start.push([x, y, z]);
        }
        lines
    }
}

/// Side of the triangles, so that an area gets about this many particles.
fn spacing(area: f64, particles: usize) -> f64 {
    (area / (0.75_f64.sqrt() * particles.max(20) as f64)).sqrt()
}

fn outline(edges: &[Side]) -> Vec<[f64; 2]> {
    edges
        .iter()
        .flat_map(|(path, _)| path.iter().copied())
        .collect()
}

/// Area of a polygon.
fn area(corners: &[[f64; 2]]) -> f64 {
    let next = corners.iter().cycle().skip(1);
    let twice: f64 = corners
        .iter()
        .zip(next)
        .map(|(p, q)| p[0] * q[1] - p[1] * q[0])
        .sum();
    0.5 * twice.abs()
}

/// A smooth curve through some points.
fn smooth(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let last = points.len() - 1;
    let at = |i: usize, k: usize| points[i][k];
    let mut out = Vec::new();
    for i in 0..last {
        for step in 0..16 {
            let t = f64::from(step) / 16.0;
            out.push([0, 1].map(|k| {
                // Catmull and Rom: at each point, the curve is parallel to the line between the two
                // points beside it.
                let (p, q) = (at(i, k), at(i + 1, k));
                let m = 0.5 * (q - at(i.saturating_sub(1), k));
                let n = 0.5 * (at((i + 2).min(last), k) - p);
                p + t * (m + t * (3.0 * (q - p) - 2.0 * m - n + t * (2.0 * (p - q) + m + n)))
            }));
        }
    }
    out.push(points[last]);
    out
}

/// Points with the same distance along a path, from its start to its end.
fn walk(path: &[[f64; 2]], spacing: f64) -> Vec<[f64; 2]> {
    let mut at = vec![0.0];
    for pair in path.windows(2) {
        let long = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        at.push(at[at.len() - 1] + long);
    }
    let long = at[at.len() - 1];
    let steps = (long / spacing).round().max(1.0) as usize;
    let mut k = 0;
    (0..=steps)
        .map(|i| {
            let wanted = long * i as f64 / steps as f64;
            while k + 2 < at.len() && at[k + 1] < wanted {
                k += 1;
            }
            let t = ((wanted - at[k]) / (at[k + 1] - at[k]).max(1e-12)).clamp(0.0, 1.0);
            [0, 1].map(|c| path[k][c] + t * (path[k + 1][c] - path[k][c]))
        })
        .collect()
}

/// Adds points inside of a border, in rows that are shifted like the cells of a honeycomb.
fn fill(points: &mut Vec<[f64; 2]>, spacing: f64) {
    let border = points.clone();
    let end = |k: usize, f: fn(f64, f64) -> f64, start| border.iter().map(|p| p[k]).fold(start, f);
    let [left, low] = [0, 1].map(|k| end(k, f64::min, f64::MAX));
    let [right, high] = [0, 1].map(|k| end(k, f64::max, f64::MIN));
    let mut random = Pcg32::new(1);
    let height = 0.75_f64.sqrt() * spacing;
    for row in 0..=((high - low) / height) as usize {
        for column in 0..=((right - left) / spacing) as usize {
            let shift = 0.5 * (row % 2) as f64;
            // A bit of chance, or the folds would follow the rows.
            let mut near = || 0.2 * spacing * (random.unit() - 0.5);
            let x = left + (column as f64 + shift) * spacing + near();
            let y = low + row as f64 * height + near();
            let close = |p: &[f64; 2]| (p[0] - x).hypot(p[1] - y) < 0.65 * spacing;
            if is_inside(&border, [x, y]) && !border.iter().any(close) {
                points.push([x, y]);
            }
        }
    }
}

/// Whether a line from the point to the right crosses the border an odd number of times.
fn is_inside(border: &[[f64; 2]], [x, y]: [f64; 2]) -> bool {
    let next = border.iter().cycle().skip(1);
    let crosses = |(p, q): &(&[f64; 2], &[f64; 2])| {
        (p[1] > y) != (q[1] > y) && x < p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0])
    };
    border.iter().zip(next).filter(crosses).count() % 2 == 1
}
