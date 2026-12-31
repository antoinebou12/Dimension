//! Bindings of `algorithms::robots::slam` for the page about SLAM.

use algorithms::robots::slam::graph::{Graph, Link};
use algorithms::robots::slam::matching::{Fit, Mark, improve, marks, wall_for};
use algorithms::robots::slam::practice::{Laser, World, feel, steer};
use algorithms::robots::slam::{Beam, Method, Pose2, Settings, Slam};
use algorithms::statistic::Pcg32;
use algorithms::statistic::distributions::normal;
use algorithms::statistic::gaussian::Ellipse;
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

/// Way per scan, in meters.
const STEP: f64 = 0.12;
/// Half the side of a crate.
const CRATE: f64 = 0.35;
const START: Pose2 = Pose2::new(1.3, 1.3, 0.0);
const ROUTE: [[f64; 2]; 4] = [[12.7, 1.3], [12.7, 7.7], [1.3, 7.7], [1.3, 1.3]];

/// An office: a corridor around two rooms with doors, and cupboards.
fn office() -> World {
    let mut world = World::default();
    world.add_box([0.0, 0.0], [14.0, 9.0]);
    let (left, right, low, high, middle) = (2.6, 11.4, 2.6, 6.4, 7.2);
    world.walls.extend([
        [[left, low], [4.6, low]],
        [[5.8, low], [right, low]],
        [[left, high], [8.0, high]],
        [[9.2, high], [right, high]],
        [[left, low], [left, high]],
        [[right, low], [right, high]],
        [[middle, low], [middle, 3.8]],
        [[middle, 5.0], [middle, high]],
    ]);
    world.add_box([7.6, 0.0], [9.0, 0.45]);
    world.add_box([13.5, 3.6], [14.0, 5.2]);
    world.add_box([4.0, 8.5], [5.6, 9.0]);
    world.add_box([0.0, 4.2], [0.45, 5.4]);
    world
}

fn flat(poses: &[Pose2]) -> Vec<f64> {
    poses.iter().flat_map(|p| [p.x, p.y, p.angle]).collect()
}

/// A robot that drives through an office, and what it thinks about it.
#[wasm_bindgen]
pub struct SlamDrive {
    crates: Vec<[f64; 2]>,
    laser: Laser,
    truth: Pose2,
    wheels: Pose2,
    slam: Slam,
    beams: Vec<Beam>,
    random: Pcg32,
    goal: usize,
    error: f64,
    recognized: usize,
    corrected: f64,
    waits: bool,
}

#[wasm_bindgen]
impl SlamDrive {
    /// `method` is `wheels`, `matching` or `loops`, and `error` the one of the wheels.
    #[wasm_bindgen(constructor)]
    pub fn new(method: &str, error: f64, seed: u32) -> Result<Self, String> {
        let method = match method {
            "wheels" => Method::Wheels,
            "matching" => Method::Matching,
            "loops" => Method::Loops,
            other => return Err(format!("unknown method: {other}")),
        };
        let settings = Settings {
            method,
            ..Settings::default()
        };
        let mut drive = Self {
            crates: vec![[4.4, 4.7], [9.6, 3.6], [9.9, 5.6]],
            laser: Laser::default(),
            truth: START,
            wheels: START,
            slam: Slam::new(settings, START),
            beams: Vec::new(),
            random: Pcg32::new(u64::from(seed)),
            goal: 0,
            error: error.clamp(0.0, 0.3),
            recognized: 0,
            corrected: 0.0,
            waits: false,
        };
        drive.look(Pose2::default());
        Ok(drive)
    }

    #[wasm_bindgen(js_name = setError)]
    pub fn set_error(&mut self, error: f64) {
        self.error = error.clamp(0.0, 0.3);
    }

    fn world(&self) -> World {
        let mut world = office();
        for [x, y] in &self.crates {
            world.add_box([x - CRATE, y - CRATE], [x + CRATE, y + CRATE]);
        }
        world
    }

    fn look(&mut self, felt: Pose2) {
        self.beams = self
            .laser
            .scan(&self.world(), &self.truth, &mut self.random);
        let progress = self.slam.step(felt, &self.beams);
        self.recognized += usize::from(progress.recognized.is_some());
        self.corrected = self.corrected.max(progress.corrected);
    }

    /// Drives on for some scans.
    pub fn drive(&mut self, scans: u32) {
        for _ in 0..scans.min(2000) {
            let world = self.world();
            let ahead = [-0.4, -0.2, 0.0, 0.2, 0.4]
                .map(|side| world.ray([self.truth.x, self.truth.y], self.truth.angle + side));
            self.waits = ahead.into_iter().flatten().any(|way| way < 0.55);
            let [forward, turn] = steer(&self.truth, ROUTE[self.goal]);
            let forward = if self.waits { 0.0 } else { forward };
            let motion = Pose2::new(STEP * forward, 0.0, 0.14 * turn);
            self.truth = self.truth.then(&motion);
            let felt = feel(&motion, self.error, &mut self.random);
            self.wheels = self.wheels.then(&felt);
            self.look(felt);
            let [x, y] = ROUTE[self.goal];
            if (x - self.truth.x).hypot(y - self.truth.y) < 0.35 {
                self.goal = (self.goal + 1) % ROUTE.len();
            }
        }
    }

    /// The truth, what the wheels say, and what the robot thinks: x, y and angle of each.
    pub fn poses(&self) -> Vec<f64> {
        flat(&[self.truth, self.wheels, self.slam.pose()])
    }

    /// Where each beam ends, and 1 if it hit something there.
    pub fn beams(&self) -> Vec<f64> {
        let ends = self.beams.iter().flat_map(|beam| {
            let (sin, cos) = beam.angle.sin_cos();
            let [x, y] = self.truth.point([beam.range * cos, beam.range * sin]);
            [x, y, f64::from(u8::from(beam.hit))]
        });
        ends.collect()
    }

    /// Both ends of each wall. The crates are not among them.
    pub fn walls(&self) -> Vec<f64> {
        office().walls.into_iter().flatten().flatten().collect()
    }

    /// The middle of each crate.
    pub fn crates(&self) -> Vec<f64> {
        self.crates.iter().flatten().copied().collect()
    }

    #[wasm_bindgen(js_name = moveCrate)]
    pub fn move_crate(&mut self, number: usize, x: f64, y: f64) {
        let far = (x - self.truth.x).hypot(y - self.truth.y) > 0.9;
        if let Some(place) = self.crates.get_mut(number)
            && far
        {
            *place = [x.clamp(CRATE, 14.0 - CRATE), y.clamp(CRATE, 9.0 - CRATE)];
        }
    }

    /// The log odds of the cells, row by row from the bottom.
    pub fn map(&self) -> Vec<f32> {
        self.slam.map().odds().to_vec()
    }

    /// The lower left corner of the map, the side of a cell, cells per row, and rows.
    #[wasm_bindgen(js_name = mapFrame)]
    pub fn map_frame(&self) -> Vec<f64> {
        let map = self.slam.map();
        let ([x, y], [width, height]) = (map.corner(), map.size());
        vec![x, y, map.cell(), width as f64, height as f64]
    }

    /// Both ends of each link, and 1 if it closes a loop.
    pub fn links(&self) -> Vec<f64> {
        links(self.slam.graph(), |_, link| {
            f64::from(u8::from(link.closes))
        })
    }

    /// Distance from the truth for the guess and for the wheels, number of key frames, how often a
    /// place was recognized, the largest correction, share of the scan on known walls, and 1 if
    /// something is in the way.
    pub fn stats(&self) -> Vec<f64> {
        vec![
            self.truth.to(&self.slam.pose()).length(),
            self.truth.to(&self.wheels).length(),
            self.slam.graph().poses.len() as f64,
            self.recognized as f64,
            self.corrected,
            self.slam.fit(),
            f64::from(u8::from(self.waits)),
        ]
    }
}

fn links(graph: &Graph, about: impl Fn(&Graph, &Link) -> f64) -> Vec<f64> {
    let ends = graph.links.iter().flat_map(|link| {
        let (a, b) = (graph.poses[link.from], graph.poses[link.to]);
        [a.x, a.y, b.x, b.y, about(graph, link)]
    });
    ends.collect()
}

/// A scan that looks for its walls.
#[wasm_bindgen]
pub struct SlamMatch {
    walls: Vec<Mark>,
    scan: Vec<Mark>,
    pose: Pose2,
    fit: Option<Fit>,
    reach: f64,
}

const NOISE: f64 = 0.02;

#[wasm_bindgen]
impl SlamMatch {
    /// `place` is `room` or `corridor`.
    #[wasm_bindgen(constructor)]
    pub fn new(place: &str) -> Result<Self, String> {
        let mut world = World::default();
        match place {
            "room" => {
                world.add_box([-3.4, -2.0], [3.4, 2.0]);
                world.add_box([1.6, -2.0], [2.6, -1.1]);
                world.add_box([-3.4, 0.9], [-2.3, 2.0]);
            }
            "corridor" => world
                .walls
                .extend([[[-30.0, 1.2], [30.0, 1.2]], [[-30.0, -1.2], [30.0, -1.2]]]),
            other => return Err(format!("unknown place: {other}")),
        }
        let laser = Laser {
            beams: 120,
            range: 4.5,
            noise: NOISE,
            ..Laser::default()
        };
        let mut random = Pcg32::new(4);
        // The second scan is taken from somewhere else. This is what the robot has to find out.
        let mut look = |pose| marks(&laser.scan(&world, &pose, &mut random));
        Ok(Self {
            walls: look(Pose2::default()),
            scan: look(Pose2::new(0.5, 0.2, 0.15)),
            pose: Pose2::default(),
            fit: None,
            reach: 1.0,
        })
    }

    /// Puts the scan somewhere, to start from there.
    pub fn start(&mut self, x: f64, y: f64, angle: f64) {
        self.pose = Pose2::new(x, y, angle);
        self.fit = None;
        self.reach = 1.0;
    }

    /// Pairs the points with walls and moves the scan once. Returns how far it moved, in meters.
    pub fn round(&mut self) -> f64 {
        let fit = improve(&self.scan, &self.walls, self.pose, None, self.reach, NOISE);
        let Some(fit) = fit else {
            return 0.0;
        };
        let way = self.pose.to(&fit.pose).length();
        (self.pose, self.fit) = (fit.pose, Some(fit));
        self.reach = (0.7 * self.reach).max(0.12);
        way
    }

    pub fn pose(&self) -> Vec<f64> {
        flat(&[self.pose])
    }

    /// Place and direction of each piece of wall that the first scan saw.
    pub fn walls(&self) -> Vec<f64> {
        let marks = self.walls.iter();
        marks.flat_map(|m| [m.at, m.normal]).flatten().collect()
    }

    /// Each point of the scan where it is now, the foot of the way to its wall, and 1 if there is
    /// one.
    pub fn pairs(&self) -> Vec<f64> {
        let pairs = self.scan.iter().flat_map(|mark| {
            let there = mark.seen_from(&self.pose);
            let [x, y] = there.at;
            let foot = wall_for(&there, &self.walls, self.reach).map(|wall| {
                let [nx, ny] = wall.normal;
                let across = nx * (x - wall.at[0]) + ny * (y - wall.at[1]);
                [x - across * nx, y - across * ny, 1.0]
            });
            let [a, b, found] = foot.unwrap_or([x, y, 0.0]);
            [x, y, a, b, found]
        });
        pairs.collect()
    }

    /// Mean distance to the walls and the share of points that have one. Then the ellipse of one
    /// standard deviation around the robot: its two radii, and the direction of the first.
    pub fn result(&self) -> Vec<f64> {
        let Some(fit) = self.fit else {
            return vec![f64::NAN; 6];
        };
        let ellipse = fit.covariance().map(|c| {
            let around = Ellipse::of([[c[0][0], c[0][1]], [c[1][0], c[1][1]]]);
            let [x, y] = self.pose.direction(around.direction);
            [around.radii[0], around.radii[1], x, y]
        });
        let mut all = vec![fit.error, fit.share];
        all.extend(ellipse.unwrap_or([f64::NAN; 4]));
        all
    }
}

/// A chain of measured motions around a loop.
#[wasm_bindgen]
pub struct SlamLoop {
    truth: Vec<Pose2>,
    graph: Graph,
    chain: usize,
}

#[wasm_bindgen]
impl SlamLoop {
    /// `turn` is the error of each measured angle, in degrees, and `noise` the random part of all
    /// measurements.
    #[wasm_bindgen(constructor)]
    pub fn new(turn: f64, noise: f64, seed: u32) -> Self {
        let mut random = Pcg32::new(u64::from(seed));
        let count = 24;
        // Around an ellipse, always looking ahead.
        let truth: Vec<Pose2> = (0..count)
            .map(|k| {
                let angle = f64::from(k) / f64::from(count) * TAU;
                let (sin, cos) = angle.sin_cos();
                Pose2::new(4.0 * sin, -2.4 * cos, (2.4 * sin).atan2(4.0 * cos))
            })
            .collect();
        let mut graph = Graph {
            poses: vec![truth[0]],
            links: Vec::new(),
        };
        for k in 1..truth.len() {
            let is = truth[k - 1].to(&truth[k]);
            let motion = Pose2::new(
                is.x + normal(&mut random, 0.0, 0.1 * noise),
                is.y + normal(&mut random, 0.0, 0.1 * noise),
                is.angle + turn.to_radians() + normal(&mut random, 0.0, 0.05 * noise),
            );
            graph.poses.push(graph.poses[k - 1].then(&motion));
            graph.links.push(link(k - 1, k, motion, 1.0));
        }
        Self {
            chain: graph.links.len(),
            truth,
            graph,
        }
    }

    /// Links the last place with the first one. `trust` is how much this link counts, compared to
    /// the others.
    pub fn close(&mut self, trust: f64) {
        self.graph.links.truncate(self.chain);
        let last = self.truth.len() - 1;
        let motion = self.truth[last].to(&self.truth[0]);
        let trust = trust.clamp(1e-6, 1e6);
        self.graph.links.push(link(last, 0, motion, trust));
    }

    /// One round of Gauss and Newton. Returns the largest change.
    pub fn round(&mut self) -> f64 {
        self.graph.round()
    }

    pub fn truth(&self) -> Vec<f64> {
        flat(&self.truth)
    }

    pub fn poses(&self) -> Vec<f64> {
        flat(&self.graph.poses)
    }

    /// Both ends of each link, and its tension.
    pub fn links(&self) -> Vec<f64> {
        links(&self.graph, Graph::tension)
    }

    pub fn tension(&self) -> f64 {
        self.graph.total_tension()
    }

    /// Mean distance of the places from the truth, in meters.
    pub fn error(&self) -> f64 {
        let ways = self.truth.iter().zip(&self.graph.poses);
        ways.map(|(a, b)| a.to(b).length()).sum::<f64>() / self.truth.len() as f64
    }
}

/// A link that is right up to 10 cm and 3 degrees.
fn link(from: usize, to: usize, motion: Pose2, trust: f64) -> Link {
    let (place, turn) = (trust / 0.01, trust / 0.0027);
    Link {
        from,
        to,
        motion,
        weight: [[place, 0.0, 0.0], [0.0, place, 0.0], [0.0, 0.0, turn]],
        closes: to < from,
    }
}
