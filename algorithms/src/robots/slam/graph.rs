//! Pose graph: many places that are linked by measured motions, and all of them a bit wrong.
//!
//! Each link is a spring that wants its two places to be apart as measured. A chain of links has no
//! tension, whatever its errors are. But if the last place is linked to the first one, the chain is
//! too long or too short, and [`Graph::relax`] lets go: it finds the places with the least tension
//! in all springs, and the error of the loop is shared by all links, more by those that are unsure.
//!
//! The angles make the tension uneven, so Gauss and Newton replace it by a bowl again and again. The
//! bottom of the bowl comes from [conjugate gradient](crate::optimization::conjugate_gradient),
//! which only needs one walk over the links per step.
//!
//! Source: G. Grisetti, R. Kümmerle, C. Stachniss and W. Burgard, "A Tutorial on Graph-Based SLAM",
//! IEEE Intelligent Transportation Systems Magazine 2, 2010, algorithm 1.

use super::{Matrix, Pose2, carrying};
use crate::optimization::conjugate_gradient::ConjugateGradient;
use crate::robots::pose::{product, transposed};

/// A measured motion between two places.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// Index of the place where the motion starts.
    pub from: usize,
    /// Index of the place where it ends.
    pub to: usize,
    /// Where `to` is, seen from `from`.
    pub motion: Pose2,
    /// How sure the measurement is: the inverse of its covariance.
    pub weight: Matrix,
    /// Whether the link goes back to a place that was known already.
    pub closes: bool,
}

/// Places and links.
///
/// # Examples
///
/// ```
/// use algorithms::robots::slam::{Pose2, graph::{Graph, Link}};
///
/// // Two measurements of the same way, and the first counts three times as much.
/// let link = |x: f64, sure: f64| Link {
///     from: 0,
///     to: 1,
///     motion: Pose2::new(x, 0.0, 0.0),
///     weight: [[sure, 0.0, 0.0], [0.0, sure, 0.0], [0.0, 0.0, sure]],
///     closes: false,
/// };
/// let mut graph = Graph {
///     poses: vec![Pose2::default(); 2],
///     links: vec![link(1.0, 3.0), link(2.0, 1.0)],
/// };
/// graph.relax(5);
/// assert!((graph.poses[1].x - 1.25).abs() < 1e-9);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graph {
    /// The places. The first one never moves.
    pub poses: Vec<Pose2>,
    /// The motions between them.
    pub links: Vec<Link>,
}

impl Graph {
    /// The motion that is left if a link is taken back: nothing, if both places fit to it.
    fn error(&self, link: &Link) -> Pose2 {
        let is = self.poses[link.from].to(&self.poses[link.to]);
        link.motion.to(&is)
    }

    /// The tension in one link: the square of its error, counted in standard deviations.
    #[must_use]
    pub fn tension(&self, link: &Link) -> f64 {
        let error = list(self.error(link));
        dot(error, times(&link.weight, error))
    }

    /// The tension of all links together.
    #[must_use]
    pub fn total_tension(&self) -> f64 {
        self.links.iter().map(|link| self.tension(link)).sum()
    }

    /// Moves all places but the first until the tension is as low as it gets, or for `rounds`.
    /// Returns how far the farthest place moved, in meters.
    pub fn relax(&mut self, rounds: usize) -> f64 {
        let before = self.poses.clone();
        for _ in 0..rounds {
            if self.round() < 1e-6 {
                break;
            }
        }
        let ways = before.iter().zip(&self.poses);
        ways.map(|(a, b)| a.to(b).length()).fold(0.0, f64::max)
    }

    /// One round of Gauss and Newton. Returns the largest change.
    pub fn round(&mut self) -> f64 {
        let size = 3 * self.poses.len();
        // How the error of each link changes if one of its ends moves.
        let slopes: Vec<[Matrix; 2]> = self.links.iter().map(|link| self.slopes(link)).collect();
        let mut goal = vec![0.0; size];
        let mut diagonal = vec![0.0; size];
        for (link, slopes) in self.links.iter().zip(&slopes) {
            let force = times(&link.weight, list(self.error(link)));
            for (end, slope) in [link.from, link.to].into_iter().zip(slopes) {
                let back = transposed(slope);
                let push = times(&back, force);
                let bowl = product(&product(&back, &link.weight), slope);
                for k in 0..3 {
                    goal[3 * end + k] -= push[k];
                    diagonal[3 * end + k] += bowl[k][k];
                }
            }
        }
        // A place without links stays where it is, and so does the first one.
        for k in 0..size {
            if k < 3 || diagonal[k] <= 0.0 {
                (goal[k], diagonal[k]) = (0.0, 1.0);
            }
        }
        let map = |x: &[f64], out: &mut [f64]| {
            out.fill(0.0);
            for (link, slopes) in self.links.iter().zip(&slopes) {
                let ends = [link.from, link.to];
                let mut change = [0.0; 3];
                for (end, slope) in ends.into_iter().zip(slopes) {
                    let part = times(slope, [x[3 * end], x[3 * end + 1], x[3 * end + 2]]);
                    change = [0, 1, 2].map(|k| change[k] + part[k]);
                }
                let force = times(&link.weight, change);
                for (end, slope) in ends.into_iter().zip(slopes) {
                    let push = times(&transposed(slope), force);
                    for k in 0..3 {
                        out[3 * end + k] += push[k];
                    }
                }
            }
            out[..3].copy_from_slice(&x[..3]);
        };
        if self.poses.len() < 2 || self.links.is_empty() {
            return 0.0;
        }
        let mut search = ConjugateGradient::scaled(map, &goal, vec![0.0; size], &diagonal);
        let enough = 1e-9 * search.error();
        for _ in 0..4 * size {
            if search.error() <= enough || search.step(map).is_err() {
                break;
            }
        }
        let change = search.place();
        for (pose, by) in self.poses.iter_mut().zip(change.as_chunks::<3>().0) {
            *pose = pose.then(&Pose2::new(by[0], by[1], by[2]));
        }
        change.iter().fold(0.0, |most, by| by.abs().max(most))
    }

    fn slopes(&self, link: &Link) -> [Matrix; 2] {
        let is = self.poses[link.from].to(&self.poses[link.to]);
        let (sin, cos) = self.error(link).angle.sin_cos();
        let end = [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]];
        let start = product(&end, &carrying(&is));
        [start.map(|row| row.map(|v| -v)), end]
    }
}

fn list(pose: Pose2) -> [f64; 3] {
    [pose.x, pose.y, pose.angle]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn times(m: &Matrix, v: [f64; 3]) -> [f64; 3] {
    m.map(|row| dot(row, v))
}
