//! Scan matching: shifts and turns a scan until it lies on walls that are known already.
//!
//! Each point of the scan looks for the closest known wall. Then one small shift and turn is
//! computed that brings all points as close to their walls as possible. Points and walls are paired
//! again, and so on. This is *iterative closest point* (ICP), and the distance only counts across
//! the wall: a point may slide along it, because the beams never hit the same spots twice.
//!
//! The sum of squares also tells how sure the answer is. Its curvature is a matrix with three rows,
//! large where the walls hold the scan, and near zero where it can slide ([`Fit::weight`]).
//!
//! An iteration costs the points of the scan times the points of the walls.
//!
//! Sources:
//! - Y. Chen and G. Medioni, "Object Modelling by Registration of Multiple Range Images", 1992, for
//!   the distance across the surface.
//! - A. Censi, "An ICP Variant Using a Point-to-Line Metric", 2008.

use super::{Beam, Matrix, Pose2, inverse, sum};
use crate::linear::solve_in_place;

/// A point where the laser hit a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// The place, seen from the robot.
    pub at: [f64; 2],
    /// Across the wall, towards the robot. It has the length 1.
    pub normal: [f64; 2],
    /// How far the next mark may be away on the same wall.
    pub width: f64,
}

impl Mark {
    /// The same mark, for someone who sees the robot at `pose`.
    #[must_use]
    pub fn seen_from(&self, pose: &Pose2) -> Self {
        Self {
            at: pose.point(self.at),
            normal: pose.direction(self.normal),
            width: self.width,
        }
    }
}

/// Half the length of the piece of wall from which a direction is computed, in meters.
const PIECE: f64 = 0.25;

/// The points of a scan that lie on a straight piece of wall, with the direction of the wall.
/// Corners and lonely points are left out.
#[must_use]
pub fn marks(beams: &[Beam]) -> Vec<Mark> {
    let place = |b: &Beam| [b.range * b.angle.cos(), b.range * b.angle.sin()];
    let away = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let step = match beams {
        [a, b, ..] => (b.angle - a.angle).abs(),
        _ => return Vec::new(),
    };
    let mark = |i: usize| {
        let middle = beams[i];
        let at = place(&middle);
        // From here on, two beams next to each other hit two different things.
        let gap = 0.08 + 4.0 * middle.range * step;
        let mut piece = vec![at];
        let sides: [&mut dyn Iterator<Item = &Beam>; 2] =
            [&mut beams[..i].iter().rev(), &mut beams[i + 1..].iter()];
        for side in sides {
            let mut last = at;
            for (count, beam) in side.take(16).enumerate() {
                let next = place(beam);
                let far = count >= 2 && away(next, at) > PIECE;
                if !beam.hit || far || away(next, last) > gap {
                    break;
                }
                piece.push(next);
                last = next;
            }
        }
        let normal = across(&piece)?;
        let sees = normal[0] * at[0] + normal[1] * at[1] < 0.0;
        Some(Mark {
            at,
            normal: if sees { normal } else { normal.map(|v| -v) },
            width: gap,
        })
    };
    let hits = (0..beams.len()).filter(|&i| beams[i].hit);
    hits.filter_map(mark).collect()
}

/// The direction in which some points are spread least, or nothing if they do not form a line.
fn across(points: &[[f64; 2]]) -> Option<[f64; 2]> {
    if points.len() < 4 {
        return None;
    }
    let count = points.len() as f64;
    let mean = [0, 1].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / count);
    let [mut xx, mut xy, mut yy] = [0.0; 3];
    for p in points {
        let [x, y] = [p[0] - mean[0], p[1] - mean[1]];
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    let apart = (xx - yy).hypot(2.0 * xy);
    let (long, short) = (xx + yy + apart, xx + yy - apart);
    let along = 0.5 * (2.0 * xy).atan2(xx - yy);
    (short < 0.12 * long).then(|| [-along.sin(), along.cos()])
}

/// How well a scan lies on the walls, and where it has to be for that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// The place of the scan.
    pub pose: Pose2,
    /// The inverse of the covariance of this place, for x, y and angle in the directions of the
    /// robot.
    pub weight: Matrix,
    /// Share of the points that found a wall, from 0 to 1.
    pub share: f64,
    /// Mean distance to these walls, in meters.
    pub error: f64,
}

impl Fit {
    /// How far off the place may be, as a covariance, or nothing if the walls leave a direction
    /// open.
    #[must_use]
    pub fn covariance(&self) -> Option<Matrix> {
        inverse(&self.weight)
    }
}

/// Finds the wall for a point that is closer than `reach`.
#[must_use]
pub fn wall_for<'a>(mark: &Mark, walls: &'a [Mark], reach: f64) -> Option<&'a Mark> {
    let square = |wall: &Mark| {
        let [x, y] = [mark.at[0] - wall.at[0], mark.at[1] - wall.at[1]];
        x * x + y * y
    };
    let mut best = None;
    let mut least = f64::INFINITY;
    for wall in walls {
        let distance = square(wall);
        // The other side of the wall is another wall.
        let same_side = wall.normal[0] * mark.normal[0] + wall.normal[1] * mark.normal[1] > 0.7;
        if distance < least && same_side {
            (best, least) = (Some(wall), distance);
        }
    }
    let wall = best?;
    let across = distance_across(mark, wall).abs();
    let along = (least - across * across).max(0.0).sqrt();
    (across < reach && along < wall.width.max(reach)).then_some(wall)
}

fn distance_across(mark: &Mark, wall: &Mark) -> f64 {
    wall.normal[0] * (mark.at[0] - wall.at[0]) + wall.normal[1] * (mark.at[1] - wall.at[1])
}

/// All points together count as many as these. The points of one wall share most of their error, so
/// more of them do not make the answer much better.
const INDEPENDENT: f64 = 30.0;

/// One iteration: pairs the points with walls, and moves the scan once.
///
/// `guess` is a place that is known from elsewhere, and its weight. The answer stays close to it
/// where the walls say nothing. Returns nothing if there are too few walls.
#[must_use]
pub fn improve(
    scan: &[Mark],
    walls: &[Mark],
    pose: Pose2,
    guess: Option<(&Pose2, &Matrix)>,
    reach: f64,
    noise: f64,
) -> Option<Fit> {
    let deviation = noise + 0.005;
    let trust = (INDEPENDENT / scan.len() as f64).min(1.0) / (deviation * deviation);
    let mut weight = [[0.0; 3]; 3];
    let mut pull = [0.0; 3];
    let (mut found, mut error) = (0, 0.0);
    for mark in scan {
        let there = mark.seen_from(&pose);
        let Some(wall) = wall_for(&there, walls, reach) else {
            continue;
        };
        let distance = distance_across(&there, wall);
        // How the distance changes if the robot moves ahead, to the left, or turns.
        let [nx, ny] = Pose2::new(0.0, 0.0, -pose.angle).direction(wall.normal);
        let slope = [nx, ny, ny * mark.at[0] - nx * mark.at[1]];
        // Things that moved are far from all walls. They should not pull with full force.
        let calm = trust / (1.0 + (distance / (4.0 * deviation)).powi(2));
        for i in 0..3 {
            pull[i] -= calm * slope[i] * distance;
            for k in 0..3 {
                weight[i][k] += calm * slope[i] * slope[k];
            }
        }
        found += 1;
        error += distance.abs();
    }
    if found < 8 {
        return None;
    }
    if let Some((guess, sure)) = guess {
        let off = pose.to(guess);
        let off = [off.x, off.y, off.angle];
        for i in 0..3 {
            pull[i] += (0..3).map(|k| sure[i][k] * off[k]).sum::<f64>();
        }
        weight = sum(&weight, sure);
    }
    let mut system: [f64; 9] = std::array::from_fn(|i| weight[i / 3][i % 3]);
    // Along a corridor nothing holds the scan. A touch of friction keeps it where it is.
    for i in 0..3 {
        system[4 * i] += 1e-3 * trust;
    }
    solve_in_place(&mut system, &mut pull).ok()?;
    Some(Fit {
        pose: pose.then(&Pose2::new(pull[0], pull[1], pull[2])),
        weight,
        share: f64::from(found) / scan.len() as f64,
        error: error / f64::from(found),
    })
}

/// Matches a scan with [`improve`] until it rests. Points look for walls up to `reach` first, and
/// closer and closer from then on.
#[must_use]
pub fn align(
    scan: &[Mark],
    walls: &[Mark],
    start: Pose2,
    guess: Option<(&Pose2, &Matrix)>,
    reach: f64,
    noise: f64,
) -> Option<Fit> {
    let close = 0.06 + 3.0 * noise;
    let mut fit = improve(scan, walls, start, guess, reach, noise)?;
    let mut reach = reach;
    for _ in 0..20 {
        reach = (0.7 * reach).max(close);
        let next = improve(scan, walls, fit.pose, guess, reach, noise)?;
        let moved = fit.pose.to(&next.pose);
        fit = next;
        if reach == close && moved.length() < 1e-4 && moved.angle.abs() < 1e-4 {
            break;
        }
    }
    Some(fit)
}
