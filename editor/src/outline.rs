//! Outlines that people draw: closed lines through points, straight or curved.
//!
//! A round point has two handles: the line arrives along the one behind it and leaves along the one
//! ahead, so two neighbors make one cubic Bézier curve.

use parse::json::{FromJson, JsonError, ToJson, Value, json};
use physics::flat::{Vec2, vec2};

/// `[x, y]` for a corner, `[x, y, ahead x, ahead y]` for a round point, and two numbers more for a
/// handle behind that is not the same in the other direction. Handles are seen from the point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Knot {
    pub at: Vec2,
    pub ahead: Vec2,
    pub behind: Vec2,
}

pub type Ring = Vec<Knot>;

impl Knot {
    /// With the same handle on both sides.
    pub fn round(at: Vec2, ahead: Vec2) -> Self {
        Self {
            at,
            ahead,
            behind: -ahead,
        }
    }

    pub fn is_round(&self) -> bool {
        self.ahead != Vec2::ZERO || self.behind != Vec2::ZERO
    }

    /// The same point after a change of the plane, which must keep straight lines straight.
    pub fn map(&self, change: impl Fn(Vec2) -> Vec2) -> Self {
        let at = change(self.at);
        let tip = |handle: Vec2| {
            if handle == Vec2::ZERO {
                handle
            } else {
                change(self.at + handle) - at
            }
        };
        Self {
            at,
            ahead: tip(self.ahead),
            behind: tip(self.behind),
        }
    }

    /// Moves one handle. The other one keeps its length and stays in line, or where it is.
    pub fn pull(&mut self, ahead: bool, to: Vec2, alone: bool) {
        let (this, other) = if ahead {
            (&mut self.ahead, &mut self.behind)
        } else {
            (&mut self.behind, &mut self.ahead)
        };
        let same = (*this + *other).length() < 1e-3 * other.length();
        *this = to;
        if same && !alone {
            *other = -to;
        } else if !alone && *other != Vec2::ZERO && to.length() > 1e-6 {
            *other = -to.unit() * other.length();
        }
    }
}

impl From<[f32; 2]> for Knot {
    fn from(at: [f32; 2]) -> Self {
        Self::from(Vec2::from(at))
    }
}

impl From<Vec2> for Knot {
    fn from(at: Vec2) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }
}

impl ToJson for Knot {
    fn to_json(&self) -> Value {
        let ([x, y], [u, v], [r, s]) = (self.at.into(), self.ahead.into(), self.behind.into());
        if !self.is_round() {
            json!([x, y])
        } else if self.behind == -self.ahead {
            json!([x, y, u, v])
        } else {
            json!([x, y, u, v, r, s])
        }
    }
}

impl FromJson for Knot {
    fn from_json(value: Value) -> Result<Self, JsonError> {
        let numbers = Vec::<f32>::from_json(value)?;
        let finite = numbers.iter().all(|v| v.is_finite() && v.abs() < 1e5);
        match numbers[..] {
            [x, y] if finite => Ok(Self::from(vec2(x, y))),
            [x, y, u, v] if finite => Ok(Self::round(vec2(x, y), vec2(u, v))),
            [x, y, u, v, r, s] if finite => Ok(Self {
                at: vec2(x, y),
                ahead: vec2(u, v),
                behind: vec2(r, s),
            }),
            _ => Err(JsonError::new(
                "a point is [x, y], or [x, y, handle x, handle y]",
            )),
        }
    }
}

fn size_of(ring: &[Knot]) -> f32 {
    let far = |k: usize| {
        let all = || ring.iter().map(|p| <[f32; 2]>::from(p.at)[k]);
        all().fold(f32::NEG_INFINITY, f32::max) - all().fold(f32::INFINITY, f32::min)
    };
    far(0).max(far(1)).max(0.0)
}

fn bend([a, b, c, d]: [Vec2; 4], t: f32) -> Vec2 {
    let (p, q, r) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
    p.lerp(q, t).lerp(q.lerp(r, t), t)
}

fn arms(a: &Knot, b: &Knot) -> [Vec2; 4] {
    [a.at, a.at + a.ahead, b.at + b.behind, b.at]
}

/// The line from one point to the next one, without the last point.
pub fn side(a: &Knot, b: &Knot, error: f32) -> Vec<Vec2> {
    let curve = arms(a, b);
    if a.ahead == Vec2::ZERO && b.behind == Vec2::ZERO {
        return vec![curve[0]];
    }
    // The second derivative of the curve limits how far a chord can be away from it.
    let [p, q, r, s] = curve;
    let turn = (p - q * 2.0 + r).length().max((q - r * 2.0 + s).length());
    let count = (0.75 * turn / error).sqrt().ceil().clamp(1.0, 24.0) as usize;
    (0..count)
        .map(|k| bend(curve, k as f32 / count as f32))
        .collect()
}

/// Corners of the outline, close enough together to look round.
pub fn corners(ring: &[Knot]) -> Vec<Vec2> {
    let error = (0.0015 * size_of(ring)).max(0.002);
    (0..ring.len())
        .flat_map(|i| side(&ring[i], &ring[(i + 1) % ring.len()], error))
        .collect()
}

/// The handle that lets a circle through three points pass the middle one.
fn handle(a: Vec2, p: Vec2, b: Vec2) -> Vec2 {
    let (from, to) = (p - a, b - p);
    let (l, m) = (from.length(), to.length());
    let way = (from.unit() * m + to.unit() * l).unit();
    way * (l.min(m) / 3.0)
}

/// A round line through all points.
pub fn smooth(points: &[Vec2]) -> Ring {
    let n = points.len();
    (0..n)
        .map(|i| {
            let [a, p, b] = [i + n - 1, i, i + 1].map(|k| points[k % n]);
            Knot::round(p, handle(a, p, b))
        })
        .collect()
}

/// The same, but the points that are marked keep their own handles.
pub fn rounded(ring: &[Knot], own: &[bool]) -> Ring {
    let points: Vec<Vec2> = ring.iter().map(|k| k.at).collect();
    let mut round = smooth(&points);
    for (k, knot) in round.iter_mut().enumerate() {
        if own[k] {
            *knot = ring[k];
        }
    }
    round
}

/// Makes a corner round, or a round point a corner.
pub fn turn_over(ring: &mut Ring, index: usize) {
    let n = ring.len();
    let [a, p, b] = [index + n - 1, index, index + 1].map(|k| ring[k % n].at);
    let round = ring[index].is_round();
    let new = if round { Vec2::ZERO } else { handle(a, p, b) };
    ring[index] = Knot::round(p, new);
}

/// Puts a point on the side that starts at `index`, without a change of the line (de Casteljau).
pub fn insert(ring: &mut Ring, index: usize, t: f32) -> usize {
    let next = (index + 1) % ring.len();
    let [a, b, c, d] = arms(&ring[index], &ring[next]);
    let new = if b == a && c == d {
        Knot::from(a.lerp(d, t))
    } else {
        let (p, q, r) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
        let (into, out) = (p.lerp(q, t), q.lerp(r, t));
        let at = into.lerp(out, t);
        ring[index].ahead = p - a;
        ring[next].behind = r - d;
        Knot {
            at,
            ahead: out - at,
            behind: into - at,
        }
    };
    ring.insert(index + 1, new);
    index + 1
}

/// The nearest place on the line: its distance, the side and the share of the side.
pub fn nearest(ring: &[Knot], p: Vec2) -> Option<(f32, usize, f32)> {
    let mut best: Option<(f32, usize, f32)> = None;
    for i in 0..ring.len() {
        let points = {
            let (a, b) = (&ring[i], &ring[(i + 1) % ring.len()]);
            let mut line = side(a, b, 0.002 * size_of(ring).max(0.1));
            line.push(b.at);
            line
        };
        let count = (points.len() - 1) as f32;
        for (k, ends) in points.windows(2).enumerate() {
            let e = ends[1] - ends[0];
            let t = ((p - ends[0]).dot(e) / e.dot(e).max(1e-12)).clamp(0.0, 1.0);
            let far = (p - ends[0].lerp(ends[1], t)).length();
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, i, (k as f32 + t) / count));
            }
        }
    }
    best
}

pub fn rectangle(a: Vec2, b: Vec2) -> Ring {
    let (low, high) = (a.min(b), a.max(b));
    [low, vec2(high.x, low.y), high, vec2(low.x, high.y)]
        .map(Knot::from)
        .to_vec()
}

/// Four round points. The curve is at most 0.03 % away from the ellipse.
pub fn ellipse(center: Vec2, half: Vec2) -> Ring {
    const K: f32 = 0.552_285;
    [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
        .map(|(x, y)| {
            let at = center + vec2(x * half.x, y * half.y);
            Knot::round(at, vec2(-y * half.x, x * half.y) * K)
        })
        .to_vec()
}

fn area(points: &[Vec2]) -> f32 {
    let n = points.len();
    let twice: f32 = (0..n).map(|i| points[i].cross(points[(i + 1) % n])).sum();
    0.5 * twice
}

/// A hand that draws often crosses its own line near the end. The largest loop is what was meant.
fn largest_loop(line: Vec<Vec2>) -> Vec<Vec2> {
    let n = line.len();
    let mut best: Option<(f32, Vec<Vec2>)> = None;
    for i in 0..n.saturating_sub(1) {
        let (a, b) = (line[i], line[i + 1]);
        for j in i + 2..n - 1 {
            let (c, d) = (line[j], line[j + 1]);
            let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).cross(r - p);
            let (s, t) = (side(c, d, a), side(c, d, b));
            if s * t >= 0.0 || side(a, b, c) * side(a, b, d) >= 0.0 {
                continue;
            }
            let mut points = vec![a.lerp(b, s / (s - t))];
            points.extend(&line[i + 1..=j]);
            let size = area(&points).abs();
            if best.as_ref().is_none_or(|b| size > b.0) {
                best = Some((size, points));
            }
        }
    }
    let whole = area(&line).abs();
    match best {
        Some((size, points)) if size > 0.4 * whole => points,
        _ => line,
    }
}

/// Brings both ends together when they are close. A hand often goes on for a while next to its start.
fn meet(line: &mut Vec<Vec2>, reach: f32) {
    let (n, part) = (line.len(), line.len() / 4);
    if part == 0 {
        return;
    }
    let reach = reach.max(0.08 * area(line).abs().sqrt());
    let far = |k: usize| (line[k] - line[0]).length();
    let end = (n - part..n).min_by(|&i, &j| far(i).total_cmp(&far(j)));
    let Some(end) = end.filter(|&k| far(k) < reach) else {
        return;
    };
    line.truncate(end + 1);
    let gap = line[0] - line[end];
    for k in 0..part {
        let shift = gap * (0.5 * (1.0 - k as f32 / part as f32));
        line[k] -= shift;
        line[end - k] += shift;
    }
}

/// What a line drawn by hand becomes: few points, round where the hand went round, and sharp where
/// it turned. `error` is how far the outline may be away from the line, in meters.
pub fn freehand(line: &[Vec2], error: f32) -> Ring {
    let mut line = largest_loop(line.to_vec());
    meet(&mut line, 3.0 * error);
    let same = |line: &[Vec2]| {
        let (a, b) = (line[0], line[line.len() - 1]);
        line.len() > 3 && (a - b).length() < 2.0 * error
    };
    while same(&line) {
        line.pop();
    }
    let n = line.len();
    if n < 3 {
        return line.into_iter().map(Knot::from).collect();
    }
    // Lengths along the closed line, to look ahead and back by a way and not by a number of points.
    let step = |i: usize| (line[(i + 1) % n] - line[i % n]).length();
    let look = |from: usize, back: bool| {
        let (mut far, mut i) = (0.0, from);
        for _ in 0..n / 2 {
            let next = if back { (i + n - 1) % n } else { (i + 1) % n };
            far += if back { step(next) } else { step(i) };
            i = next;
            if far > 5.0 * error {
                break;
            }
        }
        line[i]
    };
    let turned = |i: usize| {
        let (a, b) = (line[i] - look(i, true), look(i, false) - line[i]);
        a.unit().dot(b.unit()).clamp(-1.0, 1.0).acos()
    };
    let turns: Vec<f32> = (0..n).map(turned).collect();
    let near = |i: usize, j: usize| {
        let gap = i.abs_diff(j);
        gap.min(n - gap) <= 1 || (line[i] - line[j]).length() < 5.0 * error
    };
    const SHARP: f32 = 0.95;
    let mut sharp: Vec<usize> = (0..n).filter(|&i| turns[i] > SHARP).collect();
    sharp.sort_by(|&a, &b| turns[b].total_cmp(&turns[a]));
    let mut tips: Vec<usize> = Vec::new();
    for i in sharp {
        if !tips.iter().any(|&k| near(i, k)) {
            tips.push(i);
        }
    }
    // A hand shakes. The mean of a few points on both sides is calmer, but no corner may get lost.
    let calm = |i: usize| {
        let (mut sum, mut count) = (line[i], 1.0);
        for d in 1..n / 4 {
            let pair = [(i + n - d) % n, (i + d) % n];
            if tips.contains(&i)
                || pair
                    .iter()
                    .any(|&k| tips.contains(&k) || (line[k] - line[i]).length() > 2.5 * error)
            {
                break;
            }
            sum = sum + line[pair[0]] + line[pair[1]];
            count += 2.0;
        }
        sum * (1.0 / count)
    };
    let line: Vec<Vec2> = (0..n).map(calm).collect();
    // The ends of the line are only a place like any other. Start at a tip, or where it bends most.
    let most = || (0..n).max_by(|&a, &b| turns[a].total_cmp(&turns[b]));
    let start = tips.first().copied().or_else(most).unwrap_or(0);
    let around: Vec<Stop> = (0..=n)
        .map(|k| {
            let i = (start + k) % n;
            let way = (look(i, false) - look(i, true)).unit();
            let tip = tips.contains(&i);
            Stop {
                at: line[i],
                way: if tip { Vec2::ZERO } else { way },
                tip,
            }
        })
        .collect();
    // From each point the curve that goes as far as it can, but not over a tip.
    let mut ring: Ring = vec![around[0].at.into()];
    let mut from = 0;
    while from < n {
        let fits = |to: usize| Some((to, curve(&around[from..=to], error)?));
        let next = (from + 1..=n).find(|&k| around[k].tip).unwrap_or(n);
        let longest = (from + 1..=next).map_while(fits).last();
        let (to, [ahead, behind]) = longest.unwrap_or((from + 1, [0.0; 2]));
        let last = ring.len() - 1;
        ring[last].ahead = around[from].way * ahead;
        let index = if to == n { 0 } else { ring.len() };
        if to < n {
            ring.push(around[to].at.into());
        }
        ring[index].behind = around[to].way * -behind;
        from = to;
    }
    ring
}

/// A point of a line drawn by hand, and where the line goes there.
struct Stop {
    at: Vec2,
    way: Vec2,
    tip: bool,
}

/// The lengths of both handles for one curve along all these points, by least squares as Schneider
/// showed in 1990. `None` if a point is farther away from it than `error`.
fn curve(line: &[Stop], error: f32) -> Option<[f32; 2]> {
    let [first, .., last] = line else {
        return None;
    };
    // More than a quarter of a circle is hard to change by hand later.
    if first.way.dot(last.way) < -0.2 {
        return None;
    }
    let mut places = vec![0.0];
    let mut whole = 0.0;
    for w in line.windows(2) {
        whole += (w[1].at - w[0].at).length();
        places.push(whole);
    }
    places.iter_mut().for_each(|t| *t /= whole.max(1e-9));
    for _ in 0..4 {
        let (mut xx, mut xy, mut yy, mut x, mut y) = (1e-9, 0.0, 1e-9, 0.0, 0.0);
        for (stop, &t) in line.iter().zip(&places) {
            let s = 1.0 - t;
            let rest = stop.at - first.at.lerp(last.at, t * t * (3.0 - 2.0 * t));
            let (a, b) = (first.way * (3.0 * s * s * t), last.way * (-3.0 * s * t * t));
            xx += a.dot(a);
            xy += a.dot(b);
            yy += b.dot(b);
            x += a.dot(rest);
            y += b.dot(rest);
        }
        let free = xx * yy - xy * xy;
        let mut lengths = [(x * yy - y * xy) / free, (y * xx - x * xy) / free];
        let straight = (last.at - first.at).length();
        for length in &mut lengths {
            if !(0.1 * straight..0.8 * whole).contains(length) {
                *length = straight / 3.0;
            }
        }
        let [a, b, c, d] = [
            first.at,
            first.at + first.way * lengths[0],
            last.at - last.way * lengths[1],
            last.at,
        ];
        // The nearest place on the curve is a better guess than the way along the line.
        let mut far: f32 = 0.0;
        for (stop, t) in line.iter().zip(&mut places) {
            let gap = bend([a, b, c, d], *t) - stop.at;
            far = far.max(gap.length());
            let speed = (b - a).lerp(c - b, *t).lerp((c - b).lerp(d - c, *t), *t) * 3.0;
            *t = (*t - gap.dot(speed) / speed.dot(speed).max(1e-9)).clamp(0.0, 1.0);
        }
        if far < error {
            return Some(lengths);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use physics::flat::{Shape, outline};
    use std::f32::consts::TAU;

    #[test]
    fn a_shaky_circle_becomes_round_and_a_square_keeps_its_corners() {
        let shake = |i: usize| 0.012 * ((i * 7919 % 13) as f32 / 6.0 - 1.0);
        // It goes a little too far, as a hand does.
        let circle: Vec<Vec2> = (0..210)
            .map(|i| {
                let (sin, cos) = (i as f32 / 200.0 * TAU).sin_cos();
                vec2(cos, sin) * (1.0 + shake(i) + 0.0004 * i as f32)
            })
            .collect();
        let ring = freehand(&circle, 0.03);
        assert!((4..8).contains(&ring.len()), "{} points", ring.len());
        assert!(ring.iter().all(Knot::is_round), "{ring:?}");
        let round = Shape::Polygon {
            points: outline(&corners(&ring)).unwrap(),
        };
        let area = round.moments().area / (0.5 * TAU);
        assert!((0.98..1.12).contains(&area), "{area}");

        let square: Vec<Vec2> = (0..160)
            .map(|i| {
                let (k, t) = (i / 40, i as f32 / 40.0 % 1.0);
                let ends = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [0.0, 0.0]];
                Vec2::from(ends[k]).lerp(ends[k + 1].into(), t) + vec2(shake(i), shake(i + 5))
            })
            .collect();
        let ring = freehand(&square, 0.04);
        let sharp = ring.iter().filter(|k| !k.is_round());
        for (corner, at) in sharp.zip([[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]) {
            let far = (corner.at - at.into()).length();
            assert!(far < 0.1, "{corner:?} is not at {at:?}");
        }
        assert_eq!(ring.iter().filter(|k| !k.is_round()).count(), 4, "{ring:?}");
    }

    #[test]
    fn a_new_point_leaves_the_line_where_it_is() {
        let mut ring = ellipse(vec2(1.0, 2.0), vec2(2.0, 1.0));
        let before = Shape::Polygon {
            points: corners(&ring),
        };
        let (far, side, t) = nearest(&ring, vec2(1.0 + 1.5, 2.0 + 0.8)).unwrap();
        assert!(far < 0.15);
        assert_eq!(insert(&mut ring, side, t), side + 1);
        let gaps = corners(&ring).into_iter().map(|p| before.distance(p).abs());
        assert!(gaps.fold(0.0, f32::max) < 0.01);
    }
}
