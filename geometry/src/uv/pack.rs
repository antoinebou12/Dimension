//! Turns flat charts to their smallest box, and packs the boxes into a square.

use super::{square, P2};

/// Where a box went, and whether it was turned by a quarter.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub at: P2,
    pub turned: bool,
}

fn turn(o: P2, a: P2, b: P2) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Corners of the smallest convex outline, counterclockwise (Andrew, 1979).
fn outline(points: &[P2]) -> Vec<P2> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let half = |points: &mut dyn Iterator<Item = &P2>| {
        let mut line: Vec<P2> = Vec::new();
        for p in points {
            while line.len() > 1 && turn(line[line.len() - 2], line[line.len() - 1], *p) <= 0.0 {
                line.pop();
            }
            line.push(*p);
        }
        line.pop();
        line
    };
    let mut hull = half(&mut sorted.iter());
    hull.extend(half(&mut sorted.iter().rev()));
    hull
}

/// Turns the points so that the box around them has the smallest area, moves the box to the origin
/// and returns its size. One side of that box always lies on a side of the outline.
pub(super) fn smallest_box(points: &mut [P2]) -> P2 {
    let hull = outline(points);
    let around = |[c, s]: P2, points: &[P2]| {
        let empty = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        points.iter().fold(empty, |[x0, y0, x1, y1], p| {
            let (x, y) = (c * p[0] + s * p[1], c * p[1] - s * p[0]);
            [x0.min(x), y0.min(y), x1.max(x), y1.max(y)]
        })
    };
    let mut best = (f64::MAX, [1.0, 0.0]);
    for (i, a) in hull.iter().enumerate() {
        let b = hull[(i + 1) % hull.len()];
        let side = [b[0] - a[0], b[1] - a[1]];
        let size = square(side).sqrt();
        if size > 0.0 {
            let direction = side.map(|v| v / size);
            let [x0, y0, x1, y1] = around(direction, &hull);
            // Better only by rounding does not count, or equal charts would turn differently.
            if (x1 - x0) * (y1 - y0) < best.0 * (1.0 - 1e-9) {
                best = ((x1 - x0) * (y1 - y0), direction);
            }
        }
    }
    let [c, s] = best.1;
    let [x0, y0, x1, y1] = around(best.1, points);
    for p in points {
        *p = [c * p[0] + s * p[1] - x0, c * p[1] - s * p[0] - y0];
    }
    [x1 - x0, y1 - y0]
}

/// Puts boxes into a strip in the given order, each where it ends lowest. The line along the top of
/// all boxes so far is the skyline. Returns the places and the height, or `None` if a box is wider
/// than the strip.
fn skyline(boxes: &[P2], order: &[usize], width: f64) -> Option<(Vec<Place>, f64)> {
    // Steps from left to right: where each starts and how high it is.
    let mut line = vec![[0.0, 0.0]];
    let nowhere = Place {
        at: [0.0; 2],
        turned: false,
    };
    let mut places = vec![nowhere; boxes.len()];
    let mut top: f64 = 0.0;
    for &i in order {
        let mut best: Option<(f64, Place)> = None;
        for turned in [false, true] {
            let [w, h] = [
                boxes[i][usize::from(turned)],
                boxes[i][usize::from(!turned)],
            ];
            for (k, [x, _]) in line.iter().enumerate() {
                if x + w > width * (1.0 + 1e-12) {
                    break;
                }
                let under = line[k..].iter().take_while(|step| step[0] < x + w);
                let y = under.fold(0.0, |y: f64, step| y.max(step[1]));
                if best.is_none_or(|(end, place)| (y + h, *x) < (end, place.at[0])) {
                    best = Some((
                        y + h,
                        Place {
                            at: [*x, y],
                            turned,
                        },
                    ));
                }
            }
        }
        let (end, place) = best?;
        let left = place.at[0];
        let right = left + boxes[i][usize::from(place.turned)];
        let behind = line.iter().rfind(|step| step[0] <= right).map(|s| s[1]);
        line.retain(|step| step[0] < left || step[0] > right);
        let at = line.partition_point(|step| step[0] < left);
        line.insert(at, [left, end]);
        if right < width * (1.0 - 1e-12) {
            line.insert(at + 1, [right, behind.unwrap_or(0.0)]);
        }
        places[i] = place;
        top = top.max(end);
    }
    Some((places, top))
}

/// Finds the smallest square that takes all boxes, each with a margin of `margin` times the side of
/// the square around it. Returns the places of the boxes without their margin, and the side.
pub(super) fn pack(boxes: &[P2], margin: f64) -> Option<(Vec<Place>, f64)> {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    let tall = |i: usize| boxes[i][0].max(boxes[i][1]);
    order.sort_by(|a, b| tall(*b).total_cmp(&tall(*a)).then(a.cmp(b)));
    let attempt = |side: f64| {
        let with_margin = |b: &P2| b.map(|v| v + 2.0 * margin * side);
        let wide: Vec<P2> = boxes.iter().map(with_margin).collect();
        let (places, height) = skyline(&wide, &order, side)?;
        (height <= side * (1.0 + 1e-12)).then_some(places)
    };
    let area: f64 = boxes.iter().map(|b| b[0] * b[1]).sum();
    let longest = order.first().map_or(0.0, |i| tall(*i));
    let mut low = area.sqrt().max(longest);
    let mut high = low;
    let mut places = attempt(high);
    // With many charts, the margins alone may need more room than any square has.
    for _ in 0..200 {
        if places.is_some() {
            break;
        }
        low = high;
        high *= 1.05;
        places = attempt(high);
    }
    let mut places = places?;
    for _ in 0..8 {
        let middle = 0.5 * (low + high);
        match attempt(middle) {
            Some(better) => (places, high) = (better, middle),
            None => low = middle,
        }
    }
    for place in &mut places {
        place.at = place.at.map(|v| v + margin * high);
    }
    Some((places, high))
}
