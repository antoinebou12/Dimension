//! Simple polygons, counterclockwise. The holes of a [`Shape::Region`](super::Shape::Region) go
//! clockwise, so that the material is always left of a border.
//!
//! Convex parts come from ear clipping, and parts that stay convex together are joined again
//! (Hertel and Mehlhorn 1983). A blade is subtracted by walking along both borders and changing
//! from one to the other where they cross (Weiler and Atherton 1977).

use super::FlatError;
use super::math::{Bounds, Vec2, vec2};

/// Area, center of the area, and the second moment of the area around this center.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moments {
    /// Area. Negative for a clockwise outline.
    pub area: f32,
    /// Center.
    pub center: Vec2,
    /// Times the density this is the moment of inertia.
    pub second: f32,
}

/// Moments of a polygon.
pub fn moments(points: &[Vec2]) -> Moments {
    let Some(&origin) = points.first() else {
        return Moments::default();
    };
    let at = |i: usize| {
        let p = points[i % points.len()];
        [
            f64::from(p.x) - f64::from(origin.x),
            f64::from(p.y) - f64::from(origin.y),
        ]
    };
    let (mut area, mut center, mut second) = (0.0, [0.0; 2], 0.0);
    for i in 0..points.len() {
        let (a, b) = (at(i), at(i + 1));
        let cross = a[0] * b[1] - a[1] * b[0];
        area += 0.5 * cross;
        for k in 0..2 {
            center[k] += cross * (a[k] + b[k]) / 6.0;
            second += cross * (a[k] * a[k] + a[k] * b[k] + b[k] * b[k]) / 12.0;
        }
    }
    if area.abs() < f64::MIN_POSITIVE {
        return Moments {
            center: origin,
            ..Moments::default()
        };
    }
    let c = center.map(|v| v / area);
    Moments {
        area: area as f32,
        center: origin + vec2(c[0] as f32, c[1] as f32),
        second: (second - area * (c[0] * c[0] + c[1] * c[1])) as f32,
    }
}

pub(super) fn size_of(points: &[Vec2]) -> f32 {
    let b = Bounds::of(points.iter().copied());
    (b.max.x - b.min.x).max(b.max.y - b.min.y)
}

/// Makes an outline counterclockwise and drops points that do not change its shape.
fn tidy(points: &[Vec2]) -> Vec<Vec2> {
    let near = 1e-5 * size_of(points);
    let mut out = points.to_vec();
    loop {
        let n = out.len();
        if n < 3 {
            return Vec::new();
        }
        let useless = (0..n).find(|&i| {
            let (a, b, c) = (out[(i + n - 1) % n], out[i], out[(i + 1) % n]);
            let along = c - a;
            let length = along.length();
            (b - a).length() <= near
                || length > near && (along.cross(b - a) / length).abs() <= near && {
                    let t = along.dot(b - a) / (length * length);
                    (0.0..=1.0).contains(&t)
                }
        });
        match useless {
            Some(i) => out.remove(i),
            None => break,
        };
    }
    if moments(&out).area < 0.0 {
        out.reverse();
    }
    out
}

/// Whether the segments `ab` and `cd` cross at a point inside of both.
pub(super) fn segments_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).cross(r - p);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Checks an outline from outside and returns it counterclockwise.
pub fn outline(points: &[Vec2]) -> Result<Vec<Vec2>, FlatError> {
    if !points.iter().all(|p| p.is_finite()) {
        return Err(FlatError::NotFinite("outline"));
    }
    let out = tidy(points);
    let size = size_of(&out);
    if out.len() < 3 || moments(&out).area < 1e-6 * size * size {
        return Err(FlatError::Empty);
    }
    let n = out.len();
    let edge = |i: usize| (out[i], out[(i + 1) % n]);
    for i in 0..n {
        for j in i + 2..n {
            let ((a, b), (c, d)) = (edge(i), edge(j));
            if (j + 1) % n != i && segments_cross(a, b, c, d) {
                return Err(FlatError::CrossesItself);
            }
        }
    }
    Ok(out)
}

/// Whether a counterclockwise outline has no corner that points inside.
pub fn is_convex(points: &[Vec2]) -> bool {
    let n = points.len();
    (0..n).all(|i| turn(points, i, (i + 1) % n, (i + 2) % n) >= 0.0)
}

fn turn(points: &[Vec2], a: usize, b: usize, c: usize) -> f32 {
    (points[b] - points[a]).cross(points[c] - points[b])
}

/// Splits an outline into convex parts. Each part lists its corners counterclockwise.
pub fn convex_parts(points: &[Vec2]) -> Vec<Vec<usize>> {
    if is_convex(points) {
        return vec![(0..points.len()).collect()];
    }
    parts_along(points, (0..points.len()).collect())
}

/// Splits a loop through some of the points into convex parts. It may pass a point twice.
pub(super) fn parts_along(points: &[Vec2], along: Vec<usize>) -> Vec<Vec<usize>> {
    join_convex(points, clip_ears(points, along))
}

fn clip_ears(points: &[Vec2], mut left: Vec<usize>) -> Vec<Vec<usize>> {
    let mut triangles = Vec::with_capacity(left.len() - 2);
    while left.len() > 3 {
        let n = left.len();
        let corner = |i: usize| (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
        // Round ears first: they leave fewer splinters.
        let quality = |i: usize| {
            let (a, b, c) = corner(i);
            let (pa, pb, pc) = (points[a], points[b], points[c]);
            let twice = (pb - pa).cross(pc - pb);
            let longest = [pb - pa, pc - pb, pa - pc]
                .map(|e| e.dot(e))
                .into_iter()
                .fold(0.0, f32::max);
            twice / longest.max(1e-30)
        };
        let is_ear = |i: usize| {
            let (a, b, c) = corner(i);
            let (pa, pb, pc) = (points[a], points[b], points[c]);
            (pb - pa).cross(pc - pb) > 0.0
                && left.iter().all(|&k| {
                    let p = points[k];
                    k == a
                        || k == b
                        || k == c
                        || (pb - pa).cross(p - pa) < 0.0
                        || (pc - pb).cross(p - pb) < 0.0
                        || (pa - pc).cross(p - pc) < 0.0
                })
        };
        let mut order: Vec<(f32, usize)> = (0..n).map(|i| (quality(i), i)).collect();
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        // Rounding can hide the last ears of a thin splinter, then the best corner has to do.
        let (_, ear) = *order.iter().find(|o| is_ear(o.1)).unwrap_or(&order[0]);
        let (a, b, c) = corner(ear);
        triangles.push(vec![a, b, c]);
        left.remove(ear);
    }
    triangles.push(left);
    triangles.retain(|t| turn(points, t[0], t[1], t[2]) > 0.0);
    triangles
}

fn join_convex(points: &[Vec2], mut parts: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    /// The loop around both if they share an edge and stay convex.
    fn joined(points: &[Vec2], p: &[usize], q: &[usize]) -> Option<Vec<usize>> {
        let (n, m) = (p.len(), q.len());
        for i in 0..n {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let Some(j) = (0..m).find(|&j| q[j] == b && q[(j + 1) % m] == a) else {
                continue;
            };
            let all: Vec<_> = (1..n)
                .map(|k| p[(i + k) % n])
                .chain((1..m).map(|k| q[(j + k) % m]))
                .collect();
            let k = all.len();
            let convex =
                |at: usize| turn(points, all[(at + k - 1) % k], all[at], all[(at + 1) % k]) >= 0.0;
            return (convex(0) && convex(n - 1)).then_some(all);
        }
        None
    }
    let mut i = 0;
    while i < parts.len() {
        let found = (i + 1..parts.len())
            .find_map(|j| joined(points, &parts[i], &parts[j]).map(|loop_| (j, loop_)));
        match found {
            Some((j, loop_)) => {
                parts[i] = loop_;
                parts.remove(j);
            }
            None => i += 1,
        }
    }
    parts
}

type P = [f64; 2];

fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

fn distance_to_segment(p: P, a: P, b: P) -> f64 {
    let (d, e) = (sub(p, a), sub(b, a));
    let t = ((d[0] * e[0] + d[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
    (d[0] - t * e[0]).hypot(d[1] - t * e[1])
}

fn is_inside(p: P, border: &[P]) -> bool {
    let n = border.len();
    let edges = (0..n).map(|i| (border[i], border[(i + 1) % n]));
    let hits = edges
        .filter(|(a, b)| (a[1] > p[1]) != (b[1] > p[1]))
        .filter(|(a, b)| p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]));
    hits.count() % 2 == 1
}

/// An outline counterclockwise and then its holes clockwise.
pub(super) type Rings = Vec<Vec<Vec2>>;

/// Takes the polygon `blade(k)` out of a shape. A clockwise one takes away everything around it.
/// `k` counts up from 0 until no corner of one lies on the border of the other, so `blade` should
/// change a bit with it.
pub(super) fn subtract(
    rings: &[Vec<Vec2>],
    blade: impl Fn(u32) -> Vec<[f64; 2]>,
) -> Result<Vec<Rings>, FlatError> {
    let wide = |v: &Vec2| [f64::from(v.x), f64::from(v.y)];
    let p: Vec<Vec<P>> = rings.iter().map(|r| r.iter().map(wide).collect()).collect();
    let near = 1e-9 * f64::from(size_of(&rings[0]));
    let clear = |points: &[P], border: &[P]| {
        points.iter().all(|&v| {
            (0..border.len())
                .all(|i| distance_to_segment(v, border[i], border[(i + 1) % border.len()]) > near)
        })
    };
    let q = (0..64)
        .map(blade)
        .find(|q| p.iter().all(|p| clear(p, q) && clear(q, p)))
        .ok_or(FlatError::BadBlade)?;

    struct Crossing {
        point: P,
        /// Ring, side and share of the side.
        on_p: (usize, usize, f64),
        on_q: (usize, f64),
        leaves: bool,
    }
    let mut crossings = Vec::new();
    for (ring, p) in p.iter().enumerate() {
        for i in 0..p.len() {
            let (a, d) = (p[i], sub(p[(i + 1) % p.len()], p[i]));
            for j in 0..q.len() {
                let (c, e) = (q[j], sub(q[(j + 1) % q.len()], q[j]));
                let across = cross(d, e);
                if across == 0.0 {
                    continue;
                }
                let t = cross(sub(c, a), e) / across;
                let u = cross(sub(c, a), d) / across;
                if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                    crossings.push(Crossing {
                        point: [a[0] + t * d[0], a[1] + t * d[1]],
                        on_p: (ring, i, t),
                        on_q: (j, u),
                        // The inside of the blade is left of its edges.
                        leaves: cross(e, d) < 0.0,
                    });
                }
            }
        }
    }
    // Sorted along the rings, so the crossings of one ring stay together.
    crossings.sort_by(|a, b| {
        let (a, b) = (a.on_p, b.on_p);
        (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2))
    });
    let mut along_q: Vec<usize> = (0..crossings.len()).collect();
    along_q.sort_by(|&a, &b| {
        let (a, b) = (crossings[a].on_q, crossings[b].on_q);
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    let place = |c: usize| along_q.iter().position(|&k| k == c).unwrap_or(0);
    let next_on_p = |at: usize| {
        let ring = crossings[at].on_p.0;
        let same = |k: &usize| crossings.get(*k).is_some_and(|c| c.on_p.0 == ring);
        Some(at + 1)
            .filter(same)
            .unwrap_or_else(|| crossings.partition_point(|c| c.on_p.0 < ring))
    };

    let mut used = vec![false; crossings.len()];
    let mut loops: Vec<Vec<P>> = Vec::new();
    for start in 0..crossings.len() {
        if used[start] || !crossings[start].leaves {
            continue;
        }
        let mut points: Vec<P> = Vec::new();
        let mut at = start;
        // Each round uses one crossing out of the blade, so there are not more rounds than those.
        for _ in 0..crossings.len() {
            used[at] = true;
            points.push(crossings[at].point);
            let next = next_on_p(at);
            let (from, to) = (crossings[at].on_p, crossings[next].on_p);
            let p = &p[from.0];
            let corners = if (to.1, to.2) > (from.1, from.2) {
                to.1 - from.1
            } else {
                to.1 + p.len() - from.1
            };
            points.extend((1..=corners).map(|k| p[(from.1 + k) % p.len()]));
            points.push(crossings[next].point);

            let back = (place(next) + along_q.len() - 1) % along_q.len();
            let after = along_q[back];
            let (from, to) = (crossings[next].on_q, crossings[after].on_q);
            let corners = if to < from {
                from.0 - to.0
            } else {
                from.0 + q.len() - to.0
            };
            points.extend((0..corners).map(|k| q[(from.0 + q.len() - k) % q.len()]));
            at = after;
            if at == start {
                break;
            }
        }
        loops.push(points);
    }

    let crossed = |ring: usize| crossings.iter().any(|c| c.on_p.0 == ring);
    let narrow = |v: &P| vec2(v[0] as f32, v[1] as f32);
    let around: f64 = (0..q.len())
        .map(|i| cross(q[i], q[(i + 1) % q.len()]))
        .sum();
    let taken = |v: P| is_inside(v, &q) != (around < 0.0);
    let whole = moments(&rings[0]).area;
    let mut pieces: Vec<Rings> = Vec::new();
    let mut holes: Rings = Vec::new();
    let mut within = p.iter().map(|ring| is_inside(q[0], ring));
    if crossings.is_empty() && within.next() == Some(true) && !within.any(|w| w) {
        loops.push(q.iter().rev().copied().collect());
    }
    for (k, ring) in p.iter().enumerate() {
        match k {
            _ if crossed(k) || taken(ring[0]) => {}
            0 => pieces.push(vec![rings[0].clone()]),
            _ => holes.push(rings[k].clone()),
        }
    }
    for points in loops {
        let points: Vec<_> = points.iter().map(narrow).collect();
        let area = moments(&points).area;
        let mut ring = tidy(&points);
        if area > 1e-4 * whole {
            pieces.push(vec![ring]);
        } else if area < -1e-6 * whole && !ring.is_empty() {
            ring.reverse();
            holes.push(ring);
        }
    }
    for hole in holes {
        let on = wide(&hole[0]);
        let around = |piece: &&mut Rings| {
            let outline: Vec<P> = piece[0].iter().map(wide).collect();
            is_inside(on, &outline)
        };
        if let Some(piece) = pieces.iter_mut().find(around) {
            piece.push(hole);
        }
    }
    Ok(pieces)
}

/// Lengths along the line `from + t · direction` where it goes into and out of a shape, in pairs.
/// `direction` is a unit vector.
pub(super) fn chords(rings: &[Vec<Vec2>], from: Vec2, direction: Vec2) -> Vec<[f32; 2]> {
    // Which side a point is on, with a point on the line counted as left.
    let left = |p: Vec2| direction.cross(p - from) >= 0.0;
    let edges = rings
        .iter()
        .flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])));
    let mut hits: Vec<f32> = edges
        .filter(|&(a, b)| left(a) != left(b))
        .map(|(a, b)| {
            let (sa, sb) = (direction.cross(a - from), direction.cross(b - from));
            direction.dot(a.lerp(b, sa / (sa - sb)) - from)
        })
        .collect();
    hits.sort_by(f32::total_cmp);
    hits.as_chunks::<2>().0.to_vec()
}
