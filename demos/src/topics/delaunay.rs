//! Bindings of `algorithms::shapes::delaunay` for the page about Delaunay triangles.

use algorithms::more_statistic::random::Pcg32;
use algorithms::shapes::delaunay::{Triangulation, angles, area_and_middle, circle, even_out};
use algorithms::shapes::predicates::{in_circle, turn};
use std::collections::HashMap;
use std::f64::consts::PI;
use wasm_bindgen::prelude::*;

/// Most points of one picture.
const MOST: usize = 5000;

/// Reads x and y of each point.
fn read(flat: &[f64]) -> Result<Vec<[f64; 2]>, String> {
    let (points, rest) = flat.as_chunks();
    if !rest.is_empty() {
        return Err("each point needs an x and a y".into());
    }
    if points.len() > MOST {
        return Err(format!("at most {MOST} points"));
    }
    Ok(points.to_vec())
}

/// Reads the half width and height of a rectangle around zero.
fn rectangle(width: f64, height: f64) -> Result<([f64; 2], [f64; 2]), String> {
    let fine = |x: f64| x.is_finite() && x > 0.0;
    if fine(width) && fine(height) {
        Ok(([-width, -height], [width, height]))
    } else {
        Err("a rectangle needs a width and a height".into())
    }
}

/// Numbers of corners as they go to JavaScript.
fn numbers<const N: usize>(groups: impl IntoIterator<Item = [usize; N]>) -> Vec<u32> {
    groups.into_iter().flatten().map(|i| i as u32).collect()
}

/// `count` points with x and y from −1 to 1. The kind is `spread`, `scattered`, `clusters`, `grid`
/// or `circle`.
#[wasm_bindgen(js_name = delaunayPoints)]
pub fn points(kind: &str, count: usize, seed: u32) -> Result<Vec<f64>, String> {
    let mut random = Pcg32::new(u64::from(seed));
    let mut place = || [0, 1].map(|_| 2.0 * random.unit() - 1.0);
    let count = count.min(MOST);
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(count);
    match kind {
        "scattered" => out.extend((0..count).map(|_| place())),
        "spread" => {
            // Each point is the one of twelve that is farthest from all points so far.
            while out.len() < count.min(200) {
                let room = |p: &[f64; 2]| {
                    let far = |q: &[f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
                    out.iter().map(far).fold(f64::INFINITY, f64::min)
                };
                let tries: Vec<_> = (0..12).map(|_| place()).collect();
                out.extend(tries.iter().max_by(|a, b| room(a).total_cmp(&room(b))));
            }
        }
        "clusters" => {
            let middles = [[-0.6, -0.45], [0.55, -0.55], [0.1, 0.5]];
            out.extend((0..count).map(|i| {
                let [a, b] = place();
                let far = 0.4 * a.abs();
                let (y, x) = (PI * b).sin_cos();
                let [mx, my] = middles[i % 3];
                [mx + far * x, my + far * y]
            }));
        }
        "grid" => {
            let side = (count as f64).sqrt().ceil().max(2.0) as usize;
            let at = |i: usize| 2.0 * i as f64 / (side - 1) as f64 - 1.0;
            out.extend((0..count).map(|i| [at(i % side), at(i / side)]));
        }
        "circle" => out.extend((0..count).map(|i| {
            let angle = 2.0 * PI * i as f64 / count as f64;
            [angle.cos(), angle.sin()]
        })),
        _ => return Err(format!("unknown kind {kind}")),
    }
    Ok(out.into_flattened())
}

/// What one point finds when it comes.
struct Step {
    way: Vec<u32>,
    around: Vec<u32>,
    seen: Vec<u32>,
    first: usize,
}

/// Points that come one after the other, and what each of them changes.
#[wasm_bindgen]
pub struct DelaunaySteps {
    /// The triangles after 0, 1, 2 and more points, and the number of points on their border.
    triangles: Vec<(Vec<u32>, usize)>,
    steps: Vec<Step>,
}

#[wasm_bindgen]
impl DelaunaySteps {
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64]) -> Result<Self, String> {
        let points = read(flat)?;
        if points.len() > 200 {
            return Err("at most 200 points step by step".into());
        }
        let mut now = Triangulation::default();
        let mut out = Self {
            triangles: vec![(Vec::new(), 0)],
            steps: Vec::new(),
        };
        for point in points {
            let hull = now.hull();
            let sides = hull.iter().zip(hull.iter().cycle().skip(1));
            let seen = sides.map(|(&a, &b)| [a, b]);
            let seen = seen.filter(|side| {
                let [a, b] = side.map(|i| now.points()[i]);
                turn(a, b, point) < 0.0
            });
            let (way, around, seen) = (
                numbers(now.way_to(point)),
                numbers(now.around(point)),
                numbers(seen),
            );
            let first = now.insert(point).map_err(|e| e.to_string())?;
            out.steps.push(Step {
                way,
                around,
                seen,
                first,
            });
            let border = now.hull().len();
            out.triangles.push((numbers(now.triangles()), border));
        }
        Ok(out)
    }

    /// Corners of all triangles once this many points are there.
    pub fn triangles(&self, count: usize) -> Vec<u32> {
        self.triangles
            .get(count)
            .map_or_else(Vec::new, |(corners, _)| corners.clone())
    }

    /// The number of points on the border once this many points are there.
    pub fn border(&self, count: usize) -> usize {
        self.triangles.get(count).map_or(0, |&(_, border)| border)
    }

    /// Triangles on the way to a new point, from the last one on.
    pub fn way(&self, point: usize) -> Vec<u32> {
        self.steps
            .get(point)
            .map_or_else(Vec::new, |step| step.way.clone())
    }

    /// Triangles with a circle that contains the new point.
    pub fn around(&self, point: usize) -> Vec<u32> {
        self.steps
            .get(point)
            .map_or_else(Vec::new, |step| step.around.clone())
    }

    /// Sides of the hull that a new point outside sees, with their two ends.
    pub fn seen(&self, point: usize) -> Vec<u32> {
        self.steps
            .get(point)
            .map_or_else(Vec::new, |step| step.seen.clone())
    }

    /// The number of the first point at the same place.
    pub fn first(&self, point: usize) -> usize {
        self.steps.get(point).map_or(point, |step| step.first)
    }
}

/// The three points of each triangle.
fn corners(flat: &[f64], triangles: &[u32]) -> Result<Vec<[[f64; 2]; 3]>, String> {
    let points = read(flat)?;
    if triangles.iter().any(|&i| i as usize >= points.len()) {
        return Err("a triangle has a corner without a point".into());
    }
    let (triangles, _) = triangles.as_chunks::<3>();
    let corners = triangles.iter().map(|t| t.map(|i| points[i as usize]));
    Ok(corners.collect())
}

/// The circle around each triangle, as x and y of its middle, and its radius.
#[wasm_bindgen(js_name = delaunayCircles)]
pub fn circles(flat: &[f64], triangles: &[u32]) -> Result<Vec<f64>, String> {
    let circles = corners(flat, triangles)?.into_iter().map(circle);
    Ok(circles
        .flat_map(|([x, y], radius)| [x, y, radius])
        .collect())
}

/// The smallest angle of each triangle in degrees.
#[wasm_bindgen(js_name = delaunaySmallestAngles)]
pub fn smallest_angles(flat: &[f64], triangles: &[u32]) -> Result<Vec<f64>, String> {
    let smallest = |t| angles(t).into_iter().fold(PI, f64::min).to_degrees();
    Ok(corners(flat, triangles)?
        .into_iter()
        .map(smallest)
        .collect())
}

/// Triangles and Voronoi cells of points in a rectangle around zero.
#[wasm_bindgen]
pub struct DelaunayMap {
    triangulation: Triangulation,
    cells: Vec<Vec<[f64; 2]>>,
}

#[wasm_bindgen]
impl DelaunayMap {
    /// `width` and `height` are half of the sides of the rectangle.
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64], width: f64, height: f64) -> Result<Self, String> {
        let (low, high) = rectangle(width, height)?;
        let triangulation = Triangulation::new(&read(flat)?).map_err(|e| e.to_string())?;
        let cells = triangulation.cells(low, high);
        Ok(Self {
            triangulation,
            cells,
        })
    }

    /// The corners of all triangles.
    pub fn triangles(&self) -> Vec<u32> {
        numbers(self.triangulation.triangles())
    }

    /// The points on the border, counterclockwise.
    pub fn hull(&self) -> Vec<u32> {
        numbers(
            [self.triangulation.hull()]
                .concat()
                .into_iter()
                .map(|i| [i]),
        )
    }

    /// The cell of each point: its number of corners, and then x and y of each.
    pub fn cells(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for cell in &self.cells {
            out.push(cell.len() as f64);
            out.extend(cell.as_flattened());
        }
        out
    }

    /// The area of each cell.
    pub fn areas(&self) -> Vec<f64> {
        let area = |cell: &Vec<_>| area_and_middle(cell).map_or(0.0, |(area, _)| area);
        self.cells.iter().map(area).collect()
    }

    /// The smallest angle of all triangles in degrees, or 0 without triangles.
    #[wasm_bindgen(getter, js_name = smallestAngle)]
    pub fn smallest_angle(&self) -> f64 {
        self.triangulation
            .smallest_angle()
            .map_or(0.0, f64::to_degrees)
    }
}

/// Moves every point to the middle of its cell.
#[wasm_bindgen(js_name = delaunayEven)]
pub fn even(flat: &[f64], width: f64, height: f64) -> Result<Vec<f64>, String> {
    let (low, high) = rectangle(width, height)?;
    let moved = even_out(&read(flat)?, low, high).map_err(|e| e.to_string())?;
    Ok(moved.into_flattened())
}

/// Triangles that start with thin ones and become Delaunay triangles, one flip after the other.
#[wasm_bindgen]
pub struct DelaunayFlips {
    /// The triangles after 0, 1, 2 and more flips.
    triangles: Vec<Vec<u32>>,
    /// The four corners of each flip.
    flips: Vec<[usize; 4]>,
    /// Sides that break the rule after 0, 1, 2 and more flips.
    broken: Vec<Vec<u32>>,
    angles: Vec<f64>,
}

#[wasm_bindgen]
impl DelaunayFlips {
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64]) -> Result<Self, String> {
        let points = read(flat)?;
        if points.len() > 100 {
            return Err("at most 100 points flip by flip".into());
        }
        let mut now = Triangulation::from_left_to_right(&points).map_err(|e| e.to_string())?;
        let mut out = Self {
            triangles: Vec::new(),
            flips: Vec::new(),
            broken: Vec::new(),
            angles: Vec::new(),
        };
        loop {
            out.triangles.push(numbers(now.triangles()));
            out.broken.push(broken(&now));
            out.angles
                .push(now.smallest_angle().map_or(0.0, f64::to_degrees));
            match now.flip_next() {
                Some(flip) => out.flips.push(flip),
                None => return Ok(out),
            }
        }
    }

    /// The number of flips.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.flips.len()
    }

    /// The corners of all triangles after some flips.
    pub fn triangles(&self, flips: usize) -> Vec<u32> {
        self.triangles.get(flips).cloned().unwrap_or_default()
    }

    /// The four corners of one flip. The old side goes from the second to the fourth, the new one
    /// from the first to the third.
    pub fn flip(&self, number: usize) -> Vec<u32> {
        numbers(self.flips.get(number).copied())
    }

    /// Sides with a triangle whose circle contains the corner on the other side, with their ends.
    pub fn broken(&self, flips: usize) -> Vec<u32> {
        self.broken.get(flips).cloned().unwrap_or_default()
    }

    /// The smallest angle in degrees after 0, 1, 2 and more flips.
    pub fn angles(&self) -> Vec<f64> {
        self.angles.clone()
    }
}

/// The sides that break the rule of Delaunay.
fn broken(triangulation: &Triangulation) -> Vec<u32> {
    let mut across = HashMap::new();
    for [a, b, c] in triangulation.triangles() {
        across.extend([((a, b), c), ((b, c), a), ((c, a), b)]);
    }
    let mut out = Vec::new();
    for [a, b, c] in triangulation.triangles() {
        for [a, b, c] in [[a, b, c], [b, c, a], [c, a, b]] {
            let Some(&d) = across.get(&(b, a)).filter(|_| a < b) else {
                continue;
            };
            let [p, q, r, s] = [a, b, c, d].map(|i| triangulation.points()[i]);
            if in_circle(p, q, r, s) > 0.0 {
                out.push([a, b]);
            }
        }
    }
    numbers(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [&str; 5] = ["spread", "scattered", "clusters", "grid", "circle"];

    #[test]
    fn steps_and_flips_end_with_the_same_triangles() {
        for kind in KINDS {
            for count in [0, 1, 2, 3, 4, 17, 60] {
                let points = points(kind, count, 3).unwrap();
                assert_eq!(points.len(), 2 * count);
                assert!(points.iter().all(|x| x.abs() <= 1.0));
                let map = DelaunayMap::new(&points, 1.0, 1.0).unwrap();
                let steps = DelaunaySteps::new(&points).unwrap();
                let flips = DelaunayFlips::new(&points).unwrap();
                assert_eq!(steps.triangles(count).len(), map.triangles().len());
                assert_eq!(flips.triangles(flips.count()).len(), map.triangles().len());
                assert!(flips.broken(flips.count()).is_empty());
                // Points on a grid or on a circle have several best triangulations. They have the
                // same smallest angle.
                let last = flips.angles()[flips.count()];
                assert!((last - map.smallest_angle()).abs() < 1e-9, "{kind} {count}");
                let circles = circles(&points, &map.triangles()).unwrap();
                assert!(circles.iter().all(|x| x.is_finite()));
                let thinnest = smallest_angles(&points, &map.triangles()).unwrap();
                let thinnest = thinnest.into_iter().reduce(f64::min).unwrap_or_default();
                assert!((thinnest - map.smallest_angle()).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn even_points_have_cells_with_six_sides() {
        let mut points = points("scattered", 120, 7).unwrap();
        let six = |points: &[f64]| {
            let map = DelaunayMap::new(points, 1.5, 1.0).unwrap();
            // Only cells that do not touch the border of the rectangle.
            let inside = |cell: &&Vec<[f64; 2]>| {
                let mut corners = cell.iter();
                corners.all(|[x, y]| x.abs() < 1.499 && y.abs() < 0.999)
            };
            let inside: Vec<_> = map.cells.iter().filter(inside).collect();
            let six = inside.iter().filter(|cell| cell.len() == 6).count();
            six as f64 / inside.len() as f64
        };
        let before = six(&points);
        for _ in 0..100 {
            points = even(&points, 1.5, 1.0).unwrap();
        }
        let after = six(&points);
        assert!(before < 0.4 && after > 0.6, "{before} {after}");
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(points("moon", 5, 1).is_err());
        assert!(DelaunayMap::new(&[0.0], 1.0, 1.0).is_err());
        assert!(DelaunayMap::new(&[0.0, 1.0], 0.0, 1.0).is_err());
        assert!(DelaunayMap::new(&[0.0, f64::NAN], 1.0, 1.0).is_err());
        assert!(DelaunaySteps::new(&[0.0, 1e99]).is_err());
        assert!(DelaunayFlips::new(&[0.5; 400]).is_err());
        assert!(even(&[0.0, 1.0], 1.0, f64::NAN).is_err());
        assert!(circles(&[0.0, 1.0], &[0, 1, 2]).is_err());
    }
}
