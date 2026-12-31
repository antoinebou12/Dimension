//! Which places a hand can reach, and from how many sides.
//!
//! The *reachable* workspace holds all places that the hand can get to in some way. The *dexterous*
//! workspace is the part of it where the hand can also point in every direction. For a flat arm,
//! both are rings, and [`FlatArm`] has the formulas. For other arms, [`ReachMap`] tries random angles
//! of all joints and counts for each small cube from how many directions the hand has come.
//!
//! Sources: A. Kumar and K. Waldron, "The Workspaces of a Mechanical Manipulator", 1981, for the
//! two kinds of workspace; F. Zacharias, C. Borst and G. Hirzinger, "Capturing Robot Workspace
//! Structure: Representing Robot Capabilities", 2007, for the map.

use super::chain::Chain;
use super::pose::dot;
use crate::statistic::Pcg32;

/// Different directions that a [`ReachMap`] tells apart.
pub const DIRECTIONS: usize = 32;

/// Cubes that remember from which directions a hand has reached them.
#[derive(Debug, Clone)]
pub struct ReachMap {
    side: usize,
    half: f64,
    middle: [f64; 3],
    /// One bit for each direction.
    seen: Vec<u32>,
    directions: [[f64; 3]; DIRECTIONS],
    random: Pcg32,
    samples: u64,
}

impl ReachMap {
    /// A cube around `middle` that reaches `half` meters to every side, cut into `side` cubes along
    /// each edge.
    #[must_use]
    pub fn new(middle: [f64; 3], half: f64, side: usize, seed: u64) -> Self {
        // Points on a ball at the golden angle from each other are spread evenly.
        let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
        let directions = std::array::from_fn(|i| {
            let z = 1.0 - (2 * i + 1) as f64 / DIRECTIONS as f64;
            let (sin, cos) = (golden * i as f64).sin_cos();
            let flat = (1.0 - z * z).sqrt();
            [flat * cos, flat * sin, z]
        });
        Self {
            side,
            half,
            middle,
            seen: vec![0; side * side * side],
            directions,
            random: Pcg32::new(seed),
            samples: 0,
        }
    }

    /// Tries `count` random poses of an arm. Every joint takes any position of its range with the
    /// same chance. The hand points along the z axis of its frame.
    pub fn add(&mut self, chain: &Chain, count: usize) {
        let mut positions = vec![0.0; chain.links.len()];
        for _ in 0..count {
            for (position, link) in positions.iter_mut().zip(&chain.links) {
                let [low, high] = link.range;
                *position = low + (high - low) * self.random.unit();
            }
            let hand = chain.hand(&positions);
            self.samples += 1;
            let Some(cell) = self.cell(hand.place) else {
                continue;
            };
            let points = hand.direction([0.0, 0.0, 1.0]);
            let mut best = (0, f64::NEG_INFINITY);
            for (i, direction) in self.directions.iter().enumerate() {
                let along = dot(*direction, points);
                if along > best.1 {
                    best = (i, along);
                }
            }
            self.seen[cell] |= 1 << best.0;
        }
    }

    /// Poses that were tried.
    #[must_use]
    pub fn samples(&self) -> u64 {
        self.samples
    }

    /// Length of the edge of a small cube in meters.
    #[must_use]
    pub fn size(&self) -> f64 {
        2.0 * self.half / self.side as f64
    }

    /// Share of the directions from which the hand has reached the cube around a point, from 0 to 1.
    #[must_use]
    pub fn share(&self, point: [f64; 3]) -> f64 {
        let seen = self.cell(point).map_or(0, |cell| self.seen[cell]);
        f64::from(seen.count_ones()) / DIRECTIONS as f64
    }

    /// Middle of each cube that the hand has reached, with its share of the directions.
    pub fn reached(&self) -> impl Iterator<Item = ([f64; 3], f64)> + '_ {
        let cells = self.seen.iter().enumerate().filter(|(_, seen)| **seen != 0);
        cells.map(|(cell, seen)| {
            let at = [
                cell % self.side,
                cell / self.side % self.side,
                cell / self.side / self.side,
            ];
            let place = std::array::from_fn(|k| {
                self.middle[k] - self.half + (at[k] as f64 + 0.5) * self.size()
            });
            (place, f64::from(seen.count_ones()) / DIRECTIONS as f64)
        })
    }

    fn cell(&self, point: [f64; 3]) -> Option<usize> {
        let mut cell = 0;
        for k in [2, 1, 0] {
            let at = ((point[k] - self.middle[k] + self.half) / self.size()).floor();
            if at < 0.0 || at >= self.side as f64 {
                return None;
            }
            cell = cell * self.side + at as usize;
        }
        Some(cell)
    }
}

/// A flat arm with three links and hinges that turn all the way around.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatArm {
    /// Lengths of the links in meters. The last one is the hand.
    pub lengths: [f64; 3],
}

impl FlatArm {
    /// Smallest and largest distance from the base at which the wrist can be.
    fn wrist(&self) -> [f64; 2] {
        let [a, b, _] = self.lengths;
        [(a - b).abs(), a + b]
    }

    /// Smallest and largest distance from the base that the tip of the hand can have.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::workspace::FlatArm;
    ///
    /// let arm = FlatArm { lengths: [3.0, 2.0, 0.5] };
    /// assert_eq!(arm.reachable(), [0.5, 5.5]);
    /// // The hand can point everywhere if its wrist stays between 1 m and 5 m.
    /// assert_eq!(arm.dexterous(), vec![[1.5, 4.5]]);
    /// ```
    #[must_use]
    pub fn reachable(&self) -> [f64; 2] {
        let [low, high] = self.wrist();
        let hand = self.lengths[2];
        [(low - hand).max(hand - high).max(0.0), high + hand]
    }

    /// Distances at which the hand can point in every direction: a disk around the base, a ring,
    /// both or nothing.
    #[must_use]
    pub fn dexterous(&self) -> Vec<[f64; 2]> {
        let [low, high] = self.wrist();
        let hand = self.lengths[2];
        // The wrist goes around the tip on a circle. All of it has to be in the ring of the wrist.
        let far = high - hand;
        let mut rings = Vec::new();
        if hand >= low && far >= 0.0 {
            rings.push([0.0, (hand - low).min(far)]);
        }
        if far > hand + low {
            rings.push([hand + low, far]);
        }
        rings
    }

    /// Angles that the hand can have with the line from the base to its tip, if the tip is at this
    /// distance. The same angles are possible on the other side. `None` if there is no such angle.
    #[must_use]
    pub fn directions(&self, distance: f64) -> Option<[f64; 2]> {
        let [low, high] = self.wrist();
        let hand = self.lengths[2];
        let around = 2.0 * distance * hand;
        if around < 1e-12 {
            return (hand >= low && hand <= high).then_some([0.0, std::f64::consts::PI]);
        }
        // The distance of the wrist by the law of cosines, solved for the angle.
        let cos = |wrist: f64| (distance * distance + hand * hand - wrist * wrist) / around;
        let [most, least] = [cos(low), cos(high)];
        (least <= 1.0 && most >= -1.0)
            .then(|| [most.clamp(-1.0, 1.0).acos(), least.clamp(-1.0, 1.0).acos()])
    }

    /// Angles of the hinges that bring the tip to `tip` with the hand pointing in `direction`, an
    /// angle from the x axis. `side` is 1 or −1 for the two ways to bend the elbow.
    #[must_use]
    pub fn pose(&self, tip: [f64; 2], direction: f64, side: f64) -> Option<[f64; 3]> {
        let [a, b, hand] = self.lengths;
        let (sin, cos) = direction.sin_cos();
        let [x, y] = [tip[0] - hand * cos, tip[1] - hand * sin];
        let bend = (x * x + y * y - a * a - b * b) / (2.0 * a * b);
        // A little more than 1 comes from rounding at the edge of the ring.
        if bend.abs() > 1.0 + 1e-9 {
            return None;
        }
        let elbow = side * bend.clamp(-1.0, 1.0).acos();
        let shoulder = y.atan2(x) - (b * elbow.sin()).atan2(a + b * elbow.cos());
        Some([shoulder, elbow, direction - shoulder - elbow])
    }
}
