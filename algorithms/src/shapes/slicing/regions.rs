//! Areas inside of closed lines: larger, smaller, one without the other, or cut by a line.
//!
//! Everything here rests on one number, the [`winding`] number of a place: how many times the
//! loops go around it, counterclockwise. The border of a part gives 1 inside and 0 outside. The
//! loop around a hole runs the other way, so it takes the 1 back.
//!
//! To make an area smaller, all its sides move inward. Where the area is too narrow for that,
//! the moved lines cross and make extra loops. But those loops run the wrong way around, so the
//! number there is not positive. Keeping only what has a positive number, as [`covered`] does,
//! removes them. The same trick takes one area away from another: turn its loops around, and they
//! count as −1.
//!
//! Source: X. Chen and S. McMains, *Polygon Offsetting by Computing Winding Numbers*, ASME
//! Design Automation Conference, 2005.

use std::collections::HashMap;
use std::hash::Hash;

/// Corners of a closed line. The last one connects to the first. The area is on the left.
pub type Loop = Vec<[f64; 2]>;

/// Points that are closer together are the same point, in millimeters.
const SAME: f64 = 1e-7;
/// A corner that is closer than this to the line between its neighbors is no corner.
const STRAIGHT: f64 = 1e-6;
/// Cosine of the sharpest corner that keeps its tip when the sides move away from it.
const TIP: f64 = -0.5;

fn minus_vector(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Positive if `b` points to the left of `a`.
fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// The point at the share `t` of the way from `a` to `b`.
#[must_use]
pub fn between(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}

/// Distance between two points.
#[must_use]
pub fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// All sides of all loops, each from one corner to the next.
pub fn sides(loops: &[Loop]) -> impl Iterator<Item = [[f64; 2]; 2]> {
    loops.iter().flat_map(|points| {
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).map(|(&a, &b)| [a, b])
    })
}

/// Area inside of the loops. Holes count as negative.
///
/// ```
/// use algorithms::shapes::slicing::regions::area;
///
/// let square = vec![[0.0, 0.0], [3.0, 0.0], [3.0, 3.0], [0.0, 3.0]];
/// let hole = vec![[1.0, 1.0], [1.0, 2.0], [2.0, 2.0], [2.0, 1.0]];
/// assert_eq!(area(&[square, hole]), 8.0);
/// ```
#[must_use]
pub fn area(loops: &[Loop]) -> f64 {
    0.5 * sides(loops).map(|[a, b]| cross(a, b)).sum::<f64>()
}

/// How many times the loops go around a place. Counterclockwise counts as positive.
///
/// It looks to the right and counts the sides that cross its view: +1 for a side that goes up,
/// and −1 for a side that goes down.
#[must_use]
pub fn winding(loops: &[Loop], place: [f64; 2]) -> i32 {
    sides(loops).map(|side| step(side, place)).sum()
}

/// What one side adds to the winding number of a place.
fn step([a, b]: [[f64; 2]; 2], place: [f64; 2]) -> i32 {
    let above = [a, b].map(|p| p[1] >= place[1]);
    // A place is on the left of a side if the triangle that they form turns left.
    let left = cross(minus_vector(b, a), minus_vector(place, a)) > 0.0;
    match above {
        [false, true] if left => 1,
        [true, false] if !left => -1,
        _ => 0,
    }
}

/// A place where a straight line meets the border of an area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// How far along the line, as a multiple of its direction.
    pub at: f64,
    /// The winding number of the line behind the crossing.
    pub winding: i32,
}

/// All crossings of an endless line with the loops, in order. The winding number starts at 0.
///
/// A corner exactly on the line counts as left of it, so a line through a corner is not counted
/// twice.
#[must_use]
pub fn crossings(start: [f64; 2], direction: [f64; 2], loops: &[Loop]) -> Vec<Crossing> {
    let left = |p| cross(direction, minus_vector(p, start));
    let mut found: Vec<Crossing> = sides(loops)
        .filter_map(|[a, b]| {
            let (from, to) = (left(a), left(b));
            if (from >= 0.0) == (to >= 0.0) {
                return None;
            }
            let point = between(a, b, from / (from - to));
            Some(Crossing {
                at: dot(minus_vector(point, start), direction) / dot(direction, direction),
                winding: if from >= 0.0 { 1 } else { -1 },
            })
        })
        .collect();
    found.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut winding = 0;
    for crossing in &mut found {
        winding += crossing.winding;
        crossing.winding = winding;
    }
    found
}

/// The pieces of the line from `a` to `b` that lie inside, as shares of the way: 0 is at `a` and
/// 1 at `b`.
#[must_use]
pub fn spans_inside(a: [f64; 2], b: [f64; 2], loops: &[Loop]) -> Vec<[f64; 2]> {
    let found = crossings(a, minus_vector(b, a), loops);
    let mut spans: Vec<[f64; 2]> = Vec::new();
    for pair in found.windows(2) {
        let [from, to] = [pair[0].at.max(0.0), pair[1].at.min(1.0)];
        if pair[0].winding <= 0 || from >= to {
            continue;
        }
        match spans.last_mut() {
            Some(last) if last[1] == from => last[1] = to,
            _ => spans.push([from, to]),
        }
    }
    spans
}

/// Leaves out corners that do not change the shape.
#[must_use]
pub fn without_needless_points(points: &[[f64; 2]]) -> Loop {
    let needless = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        let whole = distance(a, c);
        whole < SAME || cross(minus_vector(c, a), minus_vector(b, a)).abs() < STRAIGHT * whole
    };
    let mut out = Loop::with_capacity(points.len());
    for &p in points {
        while out.len() >= 2 && needless(out[out.len() - 2], out[out.len() - 1], p) {
            out.pop();
        }
        if out.last().is_none_or(|&last| distance(last, p) >= SAME) {
            out.push(p);
        }
    }
    // The first corners have only been compared with corners after them.
    loop {
        let n = out.len();
        if n < 3 {
            return out;
        }
        if needless(out[n - 2], out[n - 1], out[0]) {
            out.pop();
        } else if needless(out[n - 1], out[0], out[1]) {
            out.remove(0);
        } else {
            return out;
        }
    }
}

/// Lines that follow each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chain {
    /// Numbers of the lines, in order.
    pub lines: Vec<usize>,
    /// Whether the last line ends where the first one starts.
    pub closed: bool,
}

/// Finds the order in which lines follow each other. Each line has a name for the place where it
/// starts and for the place where it ends. A line goes on where another one starts at its end.
#[must_use]
pub fn chains<Name: Copy + Eq + Hash>(lines: &[[Name; 2]]) -> Vec<Chain> {
    let mut starts: HashMap<Name, Vec<usize>> = HashMap::new();
    let mut open: HashMap<Name, i32> = HashMap::new();
    for (i, [start, end]) in lines.iter().enumerate() {
        starts.entry(*start).or_default().push(i);
        *open.entry(*start).or_default() += 1;
        *open.entry(*end).or_default() -= 1;
    }
    // Lines that nothing leads to come first, or an open chain would be found in two pieces.
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|&i| open[&lines[i][0]] <= 0);

    let mut found = Vec::new();
    for first in order {
        while let Some(chain) = follow(lines, &mut starts, lines[first][0]) {
            found.push(chain);
        }
    }
    found
}

/// Takes lines out of `starts`, one after the other, until they come back or end.
fn follow<Name: Copy + Eq + Hash>(
    lines: &[[Name; 2]],
    starts: &mut HashMap<Name, Vec<usize>>,
    first: Name,
) -> Option<Chain> {
    let mut take = |name| starts.get_mut(&name).and_then(Vec::pop);
    let mut at = take(first)?;
    let mut chain = Chain {
        lines: vec![at],
        closed: false,
    };
    loop {
        let end = lines[at][1];
        if end == first {
            chain.closed = true;
            return Some(chain);
        }
        let Some(next) = take(end) else {
            return Some(chain);
        };
        at = next;
        chain.lines.push(at);
    }
}

/// Gives numbers to points, and the same number to points that are the same up to rounding.
#[derive(Default)]
pub(super) struct Points {
    /// Which points lie in a square of a fine grid.
    cells: HashMap<[i64; 2], Vec<usize>>,
    pub(super) list: Vec<[f64; 2]>,
}

impl Points {
    pub(super) fn number(&mut self, p: [f64; 2]) -> usize {
        let cell = |p: [f64; 2]| p.map(|x| (x / (4.0 * SAME)).floor() as i64);
        // Near the border of a square, the same point can lie in the next one.
        let [low, high] = [-SAME, SAME].map(|d| cell(p.map(|x| x + d)));
        for near in [low, [high[0], low[1]], [low[0], high[1]], high] {
            let here = self.cells.get(&near).into_iter().flatten();
            if let Some(&i) = here
                .into_iter()
                .find(|&&i| distance(self.list[i], p) <= SAME)
            {
                return i;
            }
        }
        self.list.push(p);
        self.cells
            .entry(cell(p))
            .or_default()
            .push(self.list.len() - 1);
        self.list.len() - 1
    }
}

/// The border of all places with a positive [`winding`] number.
///
/// 1. Split all sides where they cross each other.
/// 2. Keep the pieces with a positive number on their left side only.
/// 3. Join the pieces to loops.
#[must_use]
pub fn covered(loops: &[Loop]) -> Vec<Loop> {
    let mut points = Points::default();
    let pieces = split(&sides(loops).collect::<Vec<_>>(), &mut points);
    let border: Vec<[usize; 2]> = pieces
        .into_iter()
        .filter(|piece| {
            let [a, b] = piece.map(|i| points.list[i]);
            let [dx, dy] = minus_vector(b, a);
            // Look across the piece, from its middle to the left. The sides that it is a part of
            // are at 0, and the numbers just before and after them are those of its two sides.
            let found = crossings(between(a, b, 0.5), [-dy, dx], loops);
            let near = 2.0 * SAME / distance(a, b);
            let number = |up_to: f64| {
                let passed = found.partition_point(|crossing| crossing.at <= up_to);
                passed.checked_sub(1).map_or(0, |i| found[i].winding)
            };
            number(near) > 0 && number(-near) <= 0
        })
        .collect();
    chains(&border)
        .into_iter()
        .filter(|chain| chain.closed)
        .map(|chain| {
            let corners: Loop = chain
                .lines
                .iter()
                .map(|&i| points.list[border[i][0]])
                .collect();
            without_needless_points(&corners)
        })
        .filter(|corners| corners.len() >= 3)
        .collect()
}

/// Splits sides where they touch, so that the pieces only meet at their ends. Two pieces at the
/// same place in the same direction become one.
fn split(sides: &[[[f64; 2]; 2]], points: &mut Points) -> Vec<[usize; 2]> {
    let mut marks: Vec<Vec<(f64, usize)>> = sides
        .iter()
        .map(|&[a, b]| vec![(0.0, points.number(a)), (1.0, points.number(b))])
        .collect();
    let boxes: Vec<[f64; 4]> = sides.iter().map(bounds).collect();
    for i in 0..sides.len() {
        for j in 0..i {
            let [a, b] = [boxes[i], boxes[j]];
            if a[0] > b[2] || b[0] > a[2] || a[1] > b[3] || b[1] > a[3] {
                continue;
            }
            for place in touching(sides[i], sides[j]).into_iter().flatten() {
                let number = points.number(place);
                for k in [i, j] {
                    marks[k].push((share(sides[k], place), number));
                }
            }
        }
    }
    let mut pieces = Vec::with_capacity(2 * sides.len());
    for mut marks in marks {
        marks.sort_by(|a, b| a.0.total_cmp(&b.0));
        pieces.extend(marks.windows(2).map(|pair| [pair[0].1, pair[1].1]));
    }
    pieces.retain(|[a, b]| a != b);
    pieces.sort_unstable();
    pieces.dedup();
    pieces
}

/// Smallest x and y, then largest x and y, with a little room for rounding.
fn bounds(&[a, b]: &[[f64; 2]; 2]) -> [f64; 4] {
    let [low, high] = [
        [0, 1].map(|k| a[k].min(b[k]) - SAME),
        [0, 1].map(|k| a[k].max(b[k]) + SAME),
    ];
    [low[0], low[1], high[0], high[1]]
}

/// How far along a side a place is, as a share of its length.
fn share([a, b]: [[f64; 2]; 2], place: [f64; 2]) -> f64 {
    let along = minus_vector(b, a);
    dot(minus_vector(place, a), along) / dot(along, along)
}

/// Where two sides cross or touch. Sides on the same line touch in up to two ends.
fn touching(one: [[f64; 2]; 2], two: [[f64; 2]; 2]) -> [Option<[f64; 2]>; 4] {
    let [u, v] = [one, two].map(|[a, b]| minus_vector(b, a));
    let [long, other] = [u, v].map(|d| d[0].hypot(d[1]));
    let turn = cross(u, v);
    if turn.abs() <= 1e-9 * long * other {
        let on = |side: [[f64; 2]; 2], p: [f64; 2]| {
            let t = share(side, p).clamp(0.0, 1.0);
            (distance(between(side[0], side[1], t), p) <= SAME).then_some(p)
        };
        return [
            on(two, one[0]),
            on(two, one[1]),
            on(one, two[0]),
            on(one, two[1]),
        ];
    }
    let apart = minus_vector(two[0], one[0]);
    let (t, s) = (cross(apart, v) / turn, cross(apart, u) / turn);
    let on = |share: f64, long: f64| (-SAME..=long + SAME).contains(&(share * long));
    let hit = on(t, long) && on(s, other);
    [hit.then(|| between(one[0], one[1], t)), None, None, None]
}

/// The area with all its sides moved outward by `by` millimeters, or inward if it is negative.
///
/// Corners stay sharp. Only the tips of corners below 60 degrees are cut off.
///
/// # Examples
///
/// ```
/// use algorithms::shapes::slicing::regions::{area, grow};
///
/// // A square of 10 mm with two halves that hang together by a bridge of 1 mm.
/// let square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
/// assert!((area(&grow(&[square.clone()], 1.0)) - 144.0).abs() < 1e-9);
/// assert!((area(&grow(&[square.clone()], -1.0)) - 64.0).abs() < 1e-9);
/// // Nothing is left if the sides meet.
/// assert!(grow(&[square], -5.5).is_empty());
/// ```
#[must_use]
pub fn grow(loops: &[Loop], by: f64) -> Vec<Loop> {
    let moved: Vec<Loop> = loops.iter().map(|points| moved_sides(points, by)).collect();
    covered(&moved)
}

/// Moves each side of a loop, and connects the sides again. The result may cross itself.
fn moved_sides(points: &[[f64; 2]], by: f64) -> Loop {
    let n = points.len();
    let mut out = Loop::with_capacity(3 * n);
    let unit = |a, b| minus_vector(b, a).map(|d| d / distance(a, b));
    for i in 0..n {
        let [before, here, after] = [points[(i + n - 1) % n], points[i], points[(i + 1) % n]];
        let [arriving, leaving] = [unit(before, here), unit(here, after)];
        // Outward is to the right of each side.
        let [first, second] = [arriving, leaving].map(|[x, y]| [y, -x]);
        let at = |[x, y]: [f64; 2], far: f64| [here[0] + far * x, here[1] + far * y];
        let (cosine, sine) = (dot(arriving, leaving), cross(arriving, leaving));
        let inward = sine * by < 0.0;
        // What both sides lose at their ends if they meet in a new corner.
        let lost = (sine * by).abs() / (1.0 + cosine);
        let room = 0.1 * distance(before, here).min(distance(here, after));
        if cosine > TIP && (!inward || lost < room) {
            let middle = [first[0] + second[0], first[1] + second[1]];
            out.push(at(middle, by / (1.0 + cosine)));
        } else if inward {
            // The sides cross, or one of them vanishes. The way over the old corner makes sure
            // that the extra loop runs in the wrong direction.
            out.extend([at(first, by), here, at(second, by)]);
        } else {
            // Cut the tip off, but not nearer to the old corner than the sides are.
            let more = by.abs() * (0.25 * cosine.clamp(-1.0, 1.0).acos()).tan();
            let ([a, b], [c, d]) = (at(first, by), at(second, by));
            out.push([a + more * arriving[0], b + more * arriving[1]]);
            out.push([c - more * leaving[0], d - more * leaving[1]]);
        }
    }
    out
}

/// What is in the first area, but not in the second. Both must be free of overlaps, as they are
/// after [`covered`] or [`grow`].
#[must_use]
pub fn minus(area: &[Loop], other: &[Loop]) -> Vec<Loop> {
    let mut loops = area.to_vec();
    loops.extend(
        other
            .iter()
            .map(|points| points.iter().rev().copied().collect()),
    );
    covered(&loops)
}
