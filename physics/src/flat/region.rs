//! Outlines with holes.
//!
//! A bridge from each hole to the border around it makes one loop of them, which ear clipping can
//! split like any other polygon (Eberly, "Triangulation by Ear Clipping", 2002).

use super::FlatError;
use super::math::Vec2;
use super::polygon::{
    Rings, convex_parts, moments, outline, parts_along, segments_cross, size_of, subtract,
};
use super::shape::Shape;

/// Checks an outline and its holes. Holes come back clockwise.
pub(super) fn checked(points: &[Vec2], holes: &[Vec<Vec2>]) -> Result<Rings, FlatError> {
    let mut rings = vec![outline(points)?];
    for hole in holes {
        let mut hole = outline(hole)?;
        hole.reverse();
        let apart = |ring: &Vec<Vec2>| {
            let mut pairs = sides(&hole).flat_map(|a| sides(ring).map(move |b| (a, b)));
            !pairs.any(|((a, b), (c, d))| segments_cross(a, b, c, d))
        };
        let clear = rings.iter().all(apart)
            && is_inside(hole[0], &rings[0])
            && rings[1..]
                .iter()
                .all(|other| !is_inside(hole[0], other) && !is_inside(other[0], &hole));
        if !clear {
            return Err(FlatError::BadHole);
        }
        rings.push(hole);
    }
    Ok(rings)
}

fn sides(ring: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
}

fn is_inside(p: Vec2, ring: &[Vec2]) -> bool {
    let hits = sides(ring)
        .filter(|(a, b)| (a.y > p.y) != (b.y > p.y))
        .filter(|(a, b)| p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y));
    hits.count() % 2 == 1
}

/// Convex parts of a shape with holes, as numbers into all points of its rings.
pub fn region_parts(rings: &[Vec<Vec2>]) -> Vec<Vec<usize>> {
    if let [ring] = rings {
        return convex_parts(ring);
    }
    let points: Vec<Vec2> = rings.iter().flatten().copied().collect();
    let mut first = 0;
    let mut loops: Vec<Vec<usize>> = Vec::with_capacity(rings.len());
    for ring in rings {
        loops.push((first..first + ring.len()).collect());
        first += ring.len();
    }
    let mut left = loops.split_off(1);
    let mut along = loops.remove(0);
    let right = |ring: &Vec<usize>| {
        let far = ring.iter().map(|&i| points[i].x);
        far.fold(f32::NEG_INFINITY, f32::max)
    };
    // From the right, so that no other hole is in the way of the next one for long.
    left.sort_by(|a, b| right(b).total_cmp(&right(a)));
    let near = 1e-5 * size_of(&points);
    while !left.is_empty() {
        let borders: Vec<(usize, usize)> = std::iter::once(&along)
            .chain(&left)
            .flat_map(|ring| (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])))
            .collect();
        // The shortest line from a hole to the loop that nothing crosses.
        let mut best: Option<(f32, usize, usize, usize)> = None;
        for strict in [true, false] {
            for (h, hole) in left.iter().enumerate() {
                for (k, &from) in hole.iter().enumerate() {
                    for (at, &to) in along.iter().enumerate() {
                        let (p, q) = (points[from], points[to]);
                        let length = (q - p).length();
                        if best.is_some_and(|b| b.0 <= length) || !opens(&points, &along, at, p) {
                            continue;
                        }
                        let blocked = borders.iter().any(|&(a, b)| {
                            let ends = [from, to];
                            if ends.contains(&a) || ends.contains(&b) {
                                return false;
                            }
                            let (a, b) = (points[a], points[b]);
                            segments_cross(p, q, a, b) || strict && distance(a, p, q) < near
                        });
                        if !blocked {
                            best = Some((length, h, k, at));
                        }
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        let Some((_, h, k, at)) = best else {
            break;
        };
        let hole = left.swap_remove(h);
        let n = hole.len();
        let mut joined = Vec::with_capacity(along.len() + n + 2);
        joined.extend(&along[..=at]);
        joined.extend((0..=n).map(|i| hole[(k + i) % n]));
        joined.extend(&along[at..]);
        along = joined;
    }
    parts_along(&points, along)
}

/// Whether the corner `at` of a loop has its material in the direction of `p`.
fn opens(points: &[Vec2], along: &[usize], at: usize, p: Vec2) -> bool {
    let n = along.len();
    let [a, b, c] = [(at + n - 1) % n, at, (at + 1) % n].map(|i| points[along[i]]);
    let (into, out, way) = (b - a, c - b, p - b);
    let (left_of_first, left_of_second) = (into.cross(way) > 0.0, out.cross(way) > 0.0);
    if into.cross(out) >= 0.0 {
        left_of_first && left_of_second
    } else {
        left_of_first || left_of_second
    }
}

fn distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let e = b - a;
    let t = ((p - a).dot(e) / e.dot(e).max(1e-30)).clamp(0.0, 1.0);
    (p - a - e * t).length()
}

/// A shape from rings: with one ring it is a plain polygon.
pub(super) fn shape_of(mut rings: Rings) -> Shape {
    let points = rings.remove(0);
    if rings.is_empty() {
        Shape::Polygon { points }
    } else {
        Shape::Region {
            points,
            holes: rings,
        }
    }
}

impl Shape {
    /// Its borders: the outline counterclockwise, and then the holes clockwise.
    pub fn rings(&self) -> Vec<Vec<Vec2>> {
        let mut rings = vec![self.outline()];
        if let Self::Region { holes, .. } = self {
            rings.extend(holes.iter().cloned());
        }
        rings
    }

    /// What is left without everything inside of an outline. It may be nothing, several parts, or
    /// the same shape with a hole.
    pub fn without(&self, border: &[Vec2]) -> Result<Vec<Self>, FlatError> {
        self.taken(&outline(border)?)
    }

    /// The parts of it inside of an outline.
    pub fn within(&self, border: &[Vec2]) -> Result<Vec<Self>, FlatError> {
        let mut border = outline(border)?;
        border.reverse();
        self.taken(&border)
    }

    fn taken(&self, border: &[Vec2]) -> Result<Vec<Self>, FlatError> {
        let rings = self.clone().checked()?.rings();
        let middle = moments(border).center;
        let blade = |k: u32| {
            let grow = 1.0 + 1e-5 * f64::from(k);
            let wide = |p: &Vec2| {
                [(p.x, middle.x), (p.y, middle.y)]
                    .map(|(v, m)| f64::from(m) + (f64::from(v) - f64::from(m)) * grow)
            };
            border.iter().map(wide).collect()
        };
        let parts = subtract(&rings, blade)?;
        if parts.len() == 1 && parts[0] == rings {
            // A round shape stays round.
            return Ok(vec![self.clone()]);
        }
        Ok(parts.into_iter().map(shape_of).collect())
    }
}
