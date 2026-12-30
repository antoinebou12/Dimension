//! Leaves out the keys of a motion that a player computes anyway.
//!
//! D. Douglas and T. Peucker, *Algorithms for the Reduction of the Number of Points Required to
//! Represent a Digitized Line or its Caricature*, 1973, with time as the way along the line.

use crate::pose::{Quat, quat_dot, sub, unit, wide};

/// Meters. A hundredth of a millimeter.
const PLACE: f64 = 1e-5;
/// Radians.
const TURN: f64 = 1e-4;

/// The keys to keep. `error(a, b, k, t)` tells how wrong key `k` gets between the keys `a` and `b`,
/// at the share `t` of the way, where 1 is as wrong as allowed.
fn keep(
    times: &[f32],
    keys: &[usize],
    error: impl Fn(usize, usize, usize, f64) -> f64,
) -> Vec<usize> {
    let mut kept = vec![false; keys.len()];
    let mut parts = Vec::new();
    if let Some(last) = keys.len().checked_sub(1) {
        (kept[0], kept[last]) = (true, true);
        parts.push((0, last));
    }
    while let Some((a, b)) = parts.pop() {
        let time = |i: usize| f64::from(times[keys[i]]);
        let share = |k: usize| (time(k) - time(a)) / (time(b) - time(a));
        let wrong = |k: usize| error(keys[a], keys[b], keys[k], share(k));
        let worst = (a + 1..b).map(|k| (k, wrong(k)));
        let Some((k, wrong)) = worst.max_by(|x, y| x.1.total_cmp(&y.1)) else {
            continue;
        };
        if wrong > 1.0 {
            kept[k] = true;
            parts.extend([(a, k), (k, b)]);
        }
    }
    let kept = keys.iter().zip(kept).filter(|(_, kept)| *kept);
    let mut kept: Vec<usize> = kept.map(|(&key, _)| key).collect();
    // Nothing happens, so one key is enough.
    if let [a, b] = kept[..]
        && error(a, a, b, 0.0) <= 1.0
    {
        kept.truncate(1);
    }
    kept
}

fn far(a: [f32; 3], b: [f32; 3], k: [f32; 3], t: f64) -> f64 {
    let [a, b, k] = [a, b, k].map(wide);
    let off = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t - k[i]);
    off.iter().fold(0.0, |most: f64, x| most.max(x.abs())) / PLACE
}

pub fn keep_places(times: &[f32], places: &[[f32; 3]]) -> Vec<usize> {
    let all: Vec<usize> = (0..places.len()).collect();
    keep(times, &all, |a, b, k, t| {
        far(places[a], places[b], places[k], t)
    })
}

/// Takes at most `most` shapes at even distances, and then leaves out what lies between others.
pub fn keep_shapes(times: &[f32], shapes: &[Vec<[f32; 3]>], most: usize) -> Vec<usize> {
    let count = shapes.len();
    let picked: Vec<usize> = if count <= most {
        (0..count).collect()
    } else {
        let step = (count - 1) as f64 / (most - 1) as f64;
        (0..most)
            .map(|i| (i as f64 * step).round() as usize)
            .collect()
    };
    keep(times, &picked, |a, b, k, t| {
        let corners = shapes[a].iter().zip(&shapes[b]).zip(&shapes[k]);
        corners.fold(0.0, |most, ((&a, &b), &k)| most.max(far(a, b, k, t)))
    })
}

/// Unit quaternions, each one on the same side as the one before, so that nothing turns the long way.
pub fn short_way(rotations: &[[f32; 4]]) -> Vec<Quat> {
    let mut all: Vec<Quat> = Vec::with_capacity(rotations.len());
    for &q in rotations {
        let q = unit(q);
        let flip = all.last().is_some_and(|&last| quat_dot(last, q) < 0.0);
        all.push(if flip { q.map(|x| -x) } else { q });
    }
    all
}

pub fn keep_turns(times: &[f32], turns: &[Quat]) -> Vec<usize> {
    let all: Vec<usize> = (0..turns.len()).collect();
    keep(times, &all, |a, b, k, t| {
        let cosine = quat_dot(turns[a], turns[b]);
        if cosine < 0.9 {
            // Players do not agree on the way between rotations that are far apart. The error is the
            // largest in the middle, so that both halves get equally long.
            return 2.0 + t * (1.0 - t);
        }
        let angle = cosine.min(1.0).acos();
        let [from, to] = if angle < 1e-6 {
            [1.0 - t, t]
        } else {
            [(1.0 - t) * angle, t * angle].map(|part| part.sin() / angle.sin())
        };
        let between = [0, 1, 2, 3].map(|i| from * turns[a][i] + to * turns[b][i] - turns[k][i]);
        2.0 * quat_dot(between, between).sqrt() / TURN
    })
}

/// Whether two shapes are the same for the eye.
pub fn same_shape(a: &[[f32; 3]], b: &[[f32; 3]]) -> bool {
    a.iter().zip(b).all(|(&a, &b)| {
        let off = sub(wide(a), wide(b));
        off.iter().all(|x| x.abs() <= PLACE)
    })
}

/// The first key, and each one with a new value.
pub fn keep_changes(values: &[bool]) -> Vec<usize> {
    let changes = (0..values.len()).filter(|&i| i == 0 || values[i] != values[i - 1]);
    changes.collect()
}
