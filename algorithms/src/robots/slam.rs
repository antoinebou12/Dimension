//! SLAM: a robot draws a map of an unknown place, and finds itself on this map at the same time.
//!
//! The name means *simultaneous localization and mapping*. The robot knows two things. Its wheels
//! tell how far it drove, but they slip, and the small errors add up. Its laser tells how far away
//! the walls are, but only from where the robot is now. [`Slam`] puts both together:
//!
//! 1. **Drive.** The motion of the wheels moves the guess, and the guess gets less sure.
//! 2. **Match.** The new scan is shifted and turned until it lies on the walls of the scans before
//!    ([`matching`]). In a long corridor the walls say nothing about the direction along it, and
//!    there the wheels keep the last word.
//! 3. **Remember.** After some way, the scan becomes a *key frame*. Its place is linked to the one
//!    before, and it is drawn into the map ([`map`]).
//! 4. **Recognize.** If the scan fits to an old key frame close by, the robot has been here before.
//!    The new link closes a loop, and all places between share the error ([`graph`]).
//!
//! A scan costs its points times those of the walls around it. On known ground no key frames are
//! added, so the memory grows with the size of the place, and not with time.
//!
//! Sources:
//! - F. Lu and E. Milios, "Globally Consistent Range Scan Alignment for Environment Mapping", 1997,
//!   for the links between scans.
//! - G. Grisetti, R. Kümmerle, C. Stachniss and W. Burgard, "A Tutorial on Graph-Based SLAM", 2010.
//! - S. Thrun, W. Burgard and D. Fox, "Probabilistic Robotics", 2005, chapters 5 for wheels and 9
//!   for the map.

pub mod graph;
pub mod map;
pub mod matching;
pub mod practice;

use super::pose::{Matrix, product, transposed};
use graph::{Graph, Link};
use map::Map;
use matching::{Fit, Mark, align, marks};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// A place on the floor, and where the robot looks.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose2 {
    /// Meters to the right.
    pub x: f64,
    /// Meters up.
    pub y: f64,
    /// Turned to the left from the x axis, in radians.
    pub angle: f64,
}

impl Pose2 {
    /// A place and a direction.
    #[must_use]
    pub const fn new(x: f64, y: f64, angle: f64) -> Self {
        Self { x, y, angle }
    }

    /// First this pose, then `next`, which is described from this one.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::slam::Pose2;
    /// use std::f64::consts::FRAC_PI_2;
    ///
    /// // One meter ahead and a quarter turn to the left, four times: a square.
    /// let side = Pose2::new(1.0, 0.0, FRAC_PI_2);
    /// let end = (0..4).fold(Pose2::default(), |pose, _| pose.then(&side));
    /// assert!(end.length() < 1e-12 && end.angle.abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn then(&self, next: &Self) -> Self {
        let [x, y] = self.point([next.x, next.y]);
        Self::new(x, y, wrapped(self.angle + next.angle))
    }

    /// The way back.
    #[must_use]
    pub fn back(&self) -> Self {
        let (sin, cos) = self.angle.sin_cos();
        let (x, y) = (-cos * self.x - sin * self.y, sin * self.x - cos * self.y);
        Self::new(x, y, -self.angle)
    }

    /// How `other` looks from here.
    #[must_use]
    pub fn to(&self, other: &Self) -> Self {
        self.back().then(other)
    }

    /// Where a point is that the robot sees at `point`.
    #[must_use]
    pub fn point(&self, point: [f64; 2]) -> [f64; 2] {
        let [x, y] = self.direction(point);
        [self.x + x, self.y + y]
    }

    /// The same for a direction, where the place does not matter.
    #[must_use]
    pub fn direction(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (sin, cos) = self.angle.sin_cos();
        [cos * x - sin * y, sin * x + cos * y]
    }

    /// Distance to the origin.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.x.hypot(self.y)
    }
}

/// The same angle between -π and π.
#[must_use]
pub fn wrapped(angle: f64) -> f64 {
    let turned = (angle + PI).rem_euclid(TAU) - PI;
    if turned <= -PI { PI } else { turned }
}

/// One beam of the laser, seen from the robot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    /// Direction, to the left of straight ahead.
    pub angle: f64,
    /// How far the beam went, in meters.
    pub range: f64,
    /// Whether it hit something there. Otherwise the way is free up to the range.
    pub hit: bool,
}

/// What the robot does against its errors. Each method also does what the ones before do.
///
/// There is no method that looks for loops without matching. Then the guess is so far off that the
/// robot recognizes the wrong places, and one wrong loop spoils the whole map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Method {
    /// Trusts its wheels. This is called dead reckoning.
    Wheels,
    /// Matches each scan with the walls around.
    Matching,
    /// Also looks for places that it knows.
    #[default]
    Loops,
}

/// What a robot has to know about itself before it starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Side of a cell of the map, in meters.
    pub cell: f64,
    /// Typical error of the laser, in meters.
    pub noise: f64,
    /// Which part of a motion the wheels may get wrong: 0.1 is ten percent.
    pub slip: f64,
    /// Meters between two key frames.
    pub key_distance: f64,
    /// A turn by this angle also makes a key frame.
    pub key_turn: f64,
    /// How close an old key frame has to be, in meters, to be tried for a loop.
    pub loop_radius: f64,
    /// What the robot does against its errors.
    pub method: Method,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            cell: 0.1,
            noise: 0.02,
            slip: 0.1,
            key_distance: 0.6,
            key_turn: 0.6,
            loop_radius: 2.5,
            method: Method::Loops,
        }
    }
}

/// A scan that the robot remembers. Its place is in the graph.
#[derive(Debug, Clone, PartialEq)]
struct Frame {
    beams: Vec<Beam>,
    marks: Vec<Mark>,
}

/// What a scan has changed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Progress {
    /// The scan became a key frame.
    pub key_frame: bool,
    /// The robot recognized this old key frame.
    pub recognized: Option<usize>,
    /// How far the farthest key frame moved because of that, in meters.
    pub corrected: f64,
}

/// A robot that draws a map and finds itself on it. Copies are cheap, because they share the scans
/// and the map.
///
/// # Examples
///
/// ```
/// use algorithms::robots::slam::practice::{Laser, World};
/// use algorithms::robots::slam::{Pose2, Settings, Slam};
/// use algorithms::statistic::Pcg32;
///
/// let mut world = World::default();
/// world.add_box([0.0, 0.0], [5.0, 4.0]);
/// let (laser, mut random) = (Laser::default(), Pcg32::new(1));
/// let mut place = Pose2::new(1.0, 1.0, 0.0);
/// let mut slam = Slam::new(Settings::default(), place);
/// slam.step(Pose2::default(), &laser.scan(&world, &place, &mut random));
///
/// // The robot drives 20 cm, but its wheels count 25.
/// place.x += 0.2;
/// slam.step(Pose2::new(0.25, 0.0, 0.0), &laser.scan(&world, &place, &mut random));
/// assert!((slam.pose().x - 1.2).abs() < 0.02);
/// ```
#[derive(Debug, Clone)]
pub struct Slam {
    settings: Settings,
    start: Pose2,
    frames: Vec<Arc<Frame>>,
    /// The way that the robot had driven when it was at each key frame last.
    visited: Vec<f64>,
    graph: Graph,
    map: Arc<Map>,
    /// The key frame from which the robot counts.
    anchor: usize,
    /// The robot seen from the anchor.
    since: Pose2,
    /// Covariance of the error of `since`, in the directions of the robot.
    doubt: Matrix,
    /// The walls around the anchor, seen from it.
    walls: Arc<Vec<Mark>>,
    driven: f64,
    fit: f64,
}

const NOTHING: Matrix = [[0.0; 3]; 3];

/// Most old key frames that are compared with one scan.
const TRIES: usize = 3;

/// A place counts as recognized if this share of the scan lies on its walls.
const FAMILIAR: f64 = 0.62;

impl Slam {
    /// A robot that knows nothing yet. The map is drawn as seen from outside, where the robot starts
    /// at `start`.
    #[must_use]
    pub fn new(settings: Settings, start: Pose2) -> Self {
        Self {
            settings,
            start,
            frames: Vec::new(),
            visited: Vec::new(),
            graph: Graph::default(),
            map: Arc::new(Map::new(settings.cell)),
            anchor: 0,
            since: Pose2::default(),
            doubt: NOTHING,
            walls: Arc::default(),
            driven: 0.0,
            fit: 0.0,
        }
    }

    /// The robot drove by `motion`, as its wheels felt it, and then saw `beams`.
    pub fn step(&mut self, motion: Pose2, beams: &[Beam]) -> Progress {
        let scan = marks(beams);
        if self.frames.is_empty() {
            self.remember(self.start, beams, scan);
            return Progress {
                key_frame: true,
                ..Progress::default()
            };
        }
        self.driven += motion.length();
        self.since = self.since.then(&motion);
        self.doubt = sum(&carried(&self.doubt, &motion), &self.slip(&motion));
        self.fit = 0.0;
        if self.settings.method >= Method::Matching
            && let Some(sure) = inverse(&self.doubt)
        {
            let wheels = Some((&self.since, &sure));
            let reach = 0.4 + 2.0 * self.settings.noise;
            let noise = self.settings.noise;
            if let Some(fit) = align(&scan, &self.walls, self.since, wheels, reach, noise)
                && let Some(doubt) = fit.covariance()
            {
                (self.since, self.doubt, self.fit) = (fit.pose, doubt, fit.share);
            }
        }
        let near = self.since.length() < self.settings.key_distance;
        if near && self.since.angle.abs() < self.settings.key_turn {
            return Progress::default();
        }
        self.reach_key_frame(beams, scan)
    }

    /// Links the scan to the anchor, and to an old key frame if it fits to one.
    fn reach_key_frame(&mut self, beams: &[Beam], scan: Vec<Mark>) -> Progress {
        let looks = self.settings.method == Method::Loops;
        let known = looks.then(|| self.recognize(&scan)).flatten();
        let mut progress = Progress {
            recognized: known.as_ref().map(|(old, _)| *old),
            ..Progress::default()
        };
        let mut news = false;
        match known.and_then(|(old, fit)| Some((old, fit.covariance()?, fit.pose))) {
            // Close to the old frame, a new one would only repeat it. The robot goes on from there.
            Some((old, doubt, seen)) if self.is_close(&seen) => {
                let both = carried(&sum(&self.doubt, &doubt), &seen.back());
                let motion = self.since.then(&seen.back());
                news = self.link(self.anchor, old, motion, &both, true);
                (self.since, self.doubt) = (seen, doubt);
                self.settle(old);
            }
            known => {
                let (from, since, doubt) = (self.anchor, self.since, self.doubt);
                let new = self.remember(self.pose(), beams, scan);
                self.link(from, new, since, &doubt, false);
                progress.key_frame = true;
                if let Some((old, doubt, seen)) = known {
                    news = self.link(old, new, seen, &doubt, true);
                }
                self.settle(new);
            }
        }
        if news {
            progress.corrected = self.graph.relax(8);
            if progress.corrected > 0.3 * self.settings.cell {
                self.redraw();
            }
            self.settle(self.anchor);
        }
        progress
    }

    fn is_close(&self, seen: &Pose2) -> bool {
        seen.length() < 0.7 * self.settings.key_distance
            && seen.angle.abs() < 0.7 * self.settings.key_turn
    }

    /// Adds a key frame, draws it, and makes it the anchor.
    fn remember(&mut self, pose: Pose2, beams: &[Beam], marks: Vec<Mark>) -> usize {
        Arc::make_mut(&mut self.map).draw(&pose, beams);
        self.graph.poses.push(pose);
        self.visited.push(self.driven);
        self.frames.push(Arc::new(Frame {
            beams: beams.to_vec(),
            marks,
        }));
        (self.since, self.doubt) = (Pose2::default(), NOTHING);
        self.settle(self.frames.len() - 1);
        self.frames.len() - 1
    }

    /// Counts from this key frame from now on.
    fn settle(&mut self, frame: usize) {
        self.anchor = frame;
        self.visited[frame] = self.driven;
        self.walls = Arc::new(self.around(frame));
    }

    /// Returns whether the link is a new one.
    fn link(
        &mut self,
        from: usize,
        to: usize,
        motion: Pose2,
        doubt: &Matrix,
        closes: bool,
    ) -> bool {
        let ends = [from, to];
        let has = |link: &Link| ends.contains(&link.from) && ends.contains(&link.to);
        if from == to || self.graph.links.iter().any(has) {
            return false;
        }
        let Some(weight) = inverse(doubt) else {
            return false;
        };
        self.graph.links.push(Link {
            from,
            to,
            motion,
            weight,
            closes,
        });
        true
    }

    /// The walls of a key frame and of those that are linked to it, seen from this frame.
    fn around(&self, frame: usize) -> Vec<Mark> {
        let mut walls = self.frames[frame].marks.clone();
        let neighbors = self.graph.links.iter().rev().filter_map(|link| {
            let other = [(link.from, link.to), (link.to, link.from)];
            other.into_iter().find(|(a, _)| *a == frame).map(|(_, b)| b)
        });
        for other in neighbors.take(3) {
            let seen = self.graph.poses[frame].to(&self.graph.poses[other]);
            walls.extend(self.frames[other].marks.iter().map(|m| m.seen_from(&seen)));
        }
        walls
    }

    /// Looks for an old key frame whose walls the scan fits.
    fn recognize(&self, scan: &[Mark]) -> Option<(usize, Fit)> {
        let here = self.pose();
        let radius = self.settings.loop_radius;
        let frames = self.visited.iter().zip(&self.graph.poses).enumerate();
        // The robot has to have been away, or it would only recognize where it comes from.
        let mut old: Vec<(usize, Pose2)> = frames
            .filter(|(_, (visited, _))| self.driven - **visited > 2.0 * radius)
            .map(|(i, (_, pose))| (i, pose.to(&here)))
            .filter(|(_, seen)| seen.length() < radius)
            .collect();
        old.sort_by(|a, b| a.1.length().total_cmp(&b.1.length()));
        old.truncate(TRIES);
        let noise = self.settings.noise;
        let tried = old.iter().find_map(|(i, seen)| {
            let fit = align(scan, &self.around(*i), *seen, None, 0.6, noise)?;
            (fit.share > FAMILIAR).then_some((*i, fit))
        });
        tried.or_else(|| {
            let (i, seen) = *old.first()?;
            let fit = search(scan, &self.around(i), seen, 0.5 * radius, noise)?;
            (fit.share > FAMILIAR).then_some((i, fit))
        })
    }

    /// Covariance of the error that the wheels make in one motion.
    fn slip(&self, motion: &Pose2) -> Matrix {
        let way = motion.length();
        let place = (self.settings.slip * way + 1e-3).powi(2);
        let turn = (self.settings.slip * (motion.angle.abs() + 0.5 * way) + 1e-3).powi(2);
        [[place, 0.0, 0.0], [0.0, place, 0.0], [0.0, 0.0, turn]]
    }

    /// Draws the map again, after the key frames have moved.
    fn redraw(&mut self) {
        let mut map = Map::new(self.settings.cell);
        for (frame, pose) in self.frames.iter().zip(&self.graph.poses) {
            map.draw(pose, &frame.beams);
        }
        self.map = Arc::new(map);
    }

    /// Where the robot thinks it is.
    #[must_use]
    pub fn pose(&self) -> Pose2 {
        let anchor = self.graph.poses.get(self.anchor);
        anchor.unwrap_or(&self.start).then(&self.since)
    }

    /// What the robot thinks the place looks like.
    #[must_use]
    pub fn map(&self) -> &Map {
        &self.map
    }

    /// The places of the key frames and the links between them.
    #[must_use]
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The share of the last scan that lies on known walls, from 0 to 1.
    #[must_use]
    pub fn fit(&self) -> f64 {
        self.fit
    }
}

/// Tries many starts around the guess with a part of the scan, and finishes the best one.
fn search(scan: &[Mark], walls: &[Mark], guess: Pose2, reach: f64, noise: f64) -> Option<Fit> {
    let few: Vec<Mark> = scan.iter().step_by(3).copied().collect();
    let places = (0..13).map(|k| {
        let ring = f64::from((k + 5) / 6) / 2.0 * reach;
        let angle = f64::from(k) * TAU / 6.0;
        [ring * angle.cos(), ring * angle.sin()]
    });
    let starts = places.flat_map(|[x, y]| {
        [0.0, -0.2, 0.2].map(|turn| Pose2::new(guess.x + x, guess.y + y, guess.angle + turn))
    });
    let fits = starts.filter_map(|start| align(&few, walls, start, None, 0.7, noise));
    let best = fits.max_by(|a, b| a.share.total_cmp(&b.share))?;
    align(scan, walls, best.pose, None, 0.3, noise)
}

/// How a small error looks after the robot has moved on: as a matrix for (x, y, angle), in the
/// directions of the robot. Books call it the adjoint of the way back.
pub(crate) fn carrying(motion: &Pose2) -> Matrix {
    let (sin, cos) = motion.angle.sin_cos();
    let (x, y) = (-motion.y, motion.x);
    [
        [cos, sin, cos * x + sin * y],
        [-sin, cos, -sin * x + cos * y],
        [0.0, 0.0, 1.0],
    ]
}

/// The covariance after the robot has moved on.
fn carried(doubt: &Matrix, motion: &Pose2) -> Matrix {
    let carry = carrying(motion);
    product(&product(&carry, doubt), &transposed(&carry))
}

fn sum(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|k| a[i][k] + b[i][k]))
}

/// The inverse of a matrix with three rows, by the rule of Cramer.
pub(crate) fn inverse(m: &Matrix) -> Option<Matrix> {
    let minor = |i: usize, k: usize| {
        let (a, b, c, d) = ((i + 1) % 3, (i + 2) % 3, (k + 1) % 3, (k + 2) % 3);
        m[a][c] * m[b][d] - m[a][d] * m[b][c]
    };
    let volume: f64 = (0..3).map(|k| m[0][k] * minor(0, k)).sum();
    let inverse: Matrix = std::array::from_fn(|i| std::array::from_fn(|k| minor(k, i) / volume));
    inverse
        .iter()
        .flatten()
        .all(|v| v.is_finite())
        .then_some(inverse)
}
