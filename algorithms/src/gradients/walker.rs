//! A creature of springs that learns to walk, by the slope of a whole simulation.
//!
//! Some springs of the creature are muscles: they change their length in a rhythm. Each muscle has
//! five numbers that shape its rhythm. The simulation runs for a few seconds, and then one pass
//! backwards through all of its steps tells how the distance changes with every one of these
//! numbers. A walk that goes a little further is one small change away.
//!
//! A tape of the whole run is large. So the run is cut into pieces: the first time, it only keeps
//! the state at the start of each piece. On the way back, it repeats one piece at a time on a small
//! tape. That costs one more run, and with √n pieces of √n steps the memory is as small as it gets.
//!
//! Sources:
//! - Y. Hu and others, "DiffTaichi: Differentiable Programming for Physical Simulation", 2020,
//!   appendix E.5 for robots of springs, and appendix D for the pieces.
//! - A. Griewank and A. Walther, "Algorithm 799: revolve", 2000, for even better ways to place the
//!   stored states.

use super::simulation::GRAVITY;
use super::tape::{Tape, Var};
use crate::more_statistic::Pcg32;
use crate::more_statistic::distributions::normal;
use crate::optimization::descent::Adam;
use std::f64::consts::TAU;

/// Seconds between two steps.
pub const TICK: f64 = 0.005;
/// Numbers for the rhythm of each muscle: a wave, one that is twice as fast, and the middle length.
pub const PER_MUSCLE: usize = 5;

/// Pull of a spring in newtons per meter that it is too long. Each point has a mass of 1 kg.
const STIFFNESS: f64 = 2500.0;
/// Friction inside of the springs, in newtons per m/s.
const DAMPING: f64 = 30.0;
/// Push of the ground in newtons per meter that a point sinks in.
const GROUND: f64 = 2000.0;
/// How much of the push gets lost on the way up, in s/m.
const LOSS: f64 = 1.0;
/// Friction on the ground, compared to its push.
const FRICTION: f64 = 0.9;
/// Below this speed in m/s, friction fades out, so that it has a slope everywhere.
const CREEP: f64 = 0.2;
/// The largest change of the length of a muscle.
const REACH: f64 = 0.12;
/// Longer slopes are shortened to this length before a step of learning.
const LONGEST_SLOPE: f64 = 5.0;

/// A spring between two points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// Its points.
    pub ends: [usize; 2],
    /// Length without a load.
    pub length: f64,
    /// The number of the muscle, or `None` for a plain spring.
    pub muscle: Option<usize>,
}

/// Points and springs at rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Creature {
    /// Where the points start. `y` points up, and the ground is at 0.
    pub points: Vec<[f64; 3]>,
    /// All springs.
    pub springs: Vec<Spring>,
    /// Seconds for one round of the rhythm.
    pub round: f64,
}

/// Places and speeds of all points at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// Places in meters.
    pub places: Vec<[f64; 3]>,
    /// Speeds in m/s.
    pub speeds: Vec<[f64; 3]>,
}

/// The same, on a tape.
#[derive(Clone)]
struct Moving<'t> {
    places: Vec<[Var<'t>; 3]>,
    speeds: Vec<[Var<'t>; 3]>,
}

/// What one pass backwards finds out.
#[derive(Debug, Clone, PartialEq)]
pub struct Lesson {
    /// How far the creature came, in meters.
    pub distance: f64,
    /// The slope of the distance for each number of the muscles.
    pub slope: Vec<f64>,
    /// How strongly the distance depends on the speeds in each step, from the first to the last.
    pub echo: Vec<f64>,
    /// The largest number of lines on the tape.
    pub longest_tape: usize,
}

impl Creature {
    /// Connects points by springs, as long as they are at rest.
    fn new(points: Vec<[f64; 3]>, plain: &[[usize; 2]], muscles: &[[usize; 2]]) -> Self {
        let length = |[a, b]: [usize; 2]| {
            let [p, q] = [points[a], points[b]];
            (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt()
        };
        let springs = plain.iter().map(|&ends| Spring {
            ends,
            length: length(ends),
            muscle: None,
        });
        let muscles = muscles.iter().enumerate().map(|(i, &ends)| Spring {
            ends,
            length: length(ends),
            muscle: Some(i),
        });
        Self {
            springs: springs.chain(muscles).collect(),
            points,
            round: 0.5,
        }
    }

    /// A stiff box on four legs. Three muscles hold each foot.
    #[must_use]
    pub fn four_legs() -> Self {
        let mut points = Vec::new();
        for y in [0.45, 0.8] {
            for x in [-0.5, 0.5] {
                for z in [-0.3, 0.3] {
                    points.push([x, y, z]);
                }
            }
        }
        let mut plain = Vec::new();
        for a in 0..8 {
            for b in a + 1..8 {
                plain.push([a, b]);
            }
        }
        let mut muscles = Vec::new();
        for corner in 0..4 {
            let [x, _, z] = points[corner];
            let foot = points.len();
            points.push([x, 0.0, z]);
            // To the corner above, and to its neighbors along the body and across.
            muscles.extend([[foot, corner], [foot, corner ^ 2], [foot, corner ^ 1]]);
        }
        Self::new(points, &plain, &muscles)
    }

    /// Four square frames in a row. The muscles are the long edges between them.
    #[must_use]
    pub fn worm() -> Self {
        let mut points = Vec::new();
        for ring in 0..4 {
            for corner in 0..4 {
                let x = 0.45 * f64::from(ring) - 0.675;
                points.push([
                    x,
                    0.4 * f64::from(corner / 2),
                    0.4 * f64::from(corner % 2) - 0.2,
                ]);
            }
        }
        let (mut plain, mut muscles) = (Vec::new(), Vec::new());
        for ring in 0..4 {
            let first = 4 * ring;
            for a in 0..4 {
                for b in a + 1..4 {
                    plain.push([first + a, first + b]);
                }
                if ring < 3 {
                    muscles.push([first + a, first + 4 + a]);
                    plain.push([first + a, first + 4 + (a ^ 1)]);
                    plain.push([first + a, first + 4 + (a ^ 2)]);
                }
            }
        }
        Self::new(points, &plain, &muscles)
    }

    /// Number of muscles.
    #[must_use]
    pub fn muscles(&self) -> usize {
        self.springs.iter().filter(|s| s.muscle.is_some()).count()
    }

    /// Small random numbers for all muscles: a creature that shivers a little.
    #[must_use]
    pub fn newborn(&self, random: &mut Pcg32) -> Vec<f64> {
        (0..self.muscles() * PER_MUSCLE)
            .map(|_| normal(random, 0.0, 0.1))
            .collect()
    }

    /// The creature at rest.
    #[must_use]
    pub fn at_rest(&self) -> State {
        State {
            places: self.points.clone(),
            speeds: vec![[0.0; 3]; self.points.len()],
        }
    }

    /// The factor for the length of each muscle at one step.
    fn lengths<'t>(&self, gait: &[Var<'t>], step: usize) -> Vec<Var<'t>> {
        let phase = TAU * step as f64 * TICK / self.round;
        let (sin, cos) = phase.sin_cos();
        let (sin2, cos2) = (2.0 * phase).sin_cos();
        let wave =
            |w: &[Var<'t>; PER_MUSCLE]| w[0] * sin + w[1] * cos + w[2] * sin2 + w[3] * cos2 + w[4];
        let muscles = gait.as_chunks::<PER_MUSCLE>().0.iter();
        muscles.map(|w| wave(w).tanh() * REACH + 1.0).collect()
    }

    /// One step of time. First the forces change the speeds, then the speeds move the points.
    fn step<'t>(&self, state: &mut Moving<'t>, gait: &[Var<'t>], step: usize) {
        let lengths = self.lengths(gait, step);
        let before = state.speeds.clone();
        for spring in &self.springs {
            let [a, b] = spring.ends;
            let away: [Var; 3] = std::array::from_fn(|i| state.places[b][i] - state.places[a][i]);
            let apart: [Var; 3] = std::array::from_fn(|i| before[b][i] - before[a][i]);
            let length = dot(away, away).sqrt();
            let stretch = match spring.muscle {
                Some(m) => length - lengths[m] * spring.length,
                None => length - spring.length,
            };
            let growing = dot(away, apart) / length;
            let pull = (stretch * STIFFNESS + growing * DAMPING) * TICK / length;
            for i in 0..3 {
                let change = away[i] * pull;
                state.speeds[a][i] = state.speeds[a][i] + change;
                state.speeds[b][i] = state.speeds[b][i] - change;
            }
        }
        for (place, speed) in state.places.iter_mut().zip(&mut state.speeds) {
            speed[1] = speed[1] - GRAVITY * TICK;
            if place[1].value < 0.0 {
                let push = place[1] * -GROUND * (-speed[1] * LOSS + 1.0).at_least(0.0);
                speed[1] = speed[1] + push * TICK;
                // Friction can stop a point, but never turn it around.
                let slide = (speed[0].square() + speed[2].square() + CREEP * CREEP).sqrt();
                let rest = slide / (slide + push * (FRICTION * TICK));
                speed[0] = speed[0] * rest;
                speed[2] = speed[2] * rest;
            }
            for i in 0..3 {
                place[i] = place[i] + speed[i] * TICK;
            }
        }
    }

    /// Runs the simulation and returns the state at the start and after each step.
    #[must_use]
    pub fn run(&self, gait: &[f64], steps: usize) -> Vec<State> {
        let tape = Tape::silent();
        let gait: Vec<Var> = gait.iter().map(|w| tape.input(*w)).collect();
        let mut state = on_tape(&tape, &self.at_rest());
        let mut states = vec![self.at_rest()];
        for step in 0..steps {
            self.step(&mut state, &gait, step);
            states.push(values(&state));
        }
        states
    }

    /// How far the middle of the creature moves along `x`, without the way.
    #[must_use]
    pub fn distance(&self, gait: &[f64], steps: usize) -> f64 {
        let tape = Tape::silent();
        let gait: Vec<Var> = gait.iter().map(|w| tape.input(*w)).collect();
        let mut state = on_tape(&tape, &self.at_rest());
        for step in 0..steps {
            self.step(&mut state, &gait, step);
        }
        middle(&values(&state)) - middle(&self.at_rest())
    }

    /// Runs the simulation forwards and backwards, in pieces of `piece` steps.
    ///
    /// The result is the same for every size of the pieces. Only the memory changes.
    ///
    /// # Panics
    ///
    /// If `piece` is 0.
    #[must_use]
    pub fn learn(&self, gait: &[f64], steps: usize, piece: usize) -> Lesson {
        let mut trip = Trip::new(self, gait, steps, piece);
        while trip.back(self) {}
        trip.lesson
    }
}

/// One run forwards, and the way back through it, which can stop after each piece.
#[derive(Debug, Clone)]
pub struct Trip {
    /// What is known so far. The slope is complete when the way back has reached the start.
    pub lesson: Lesson,
    gait: Vec<f64>,
    steps: usize,
    piece: usize,
    /// States at the start of the pieces that are still to do.
    kept: Vec<State>,
    /// The state that the way back has reached.
    pub state: State,
    /// The slope of the distance for each number of this state.
    pub weight: State,
    tape: Tape,
}

impl Trip {
    /// Runs forwards without a tape, and keeps only the state at the start of each piece.
    ///
    /// # Panics
    ///
    /// If `piece` is 0.
    #[must_use]
    pub fn new(creature: &Creature, gait: &[f64], steps: usize, piece: usize) -> Self {
        assert!(piece > 0, "a piece needs at least one step");
        let silent = Tape::silent();
        let numbers: Vec<Var> = gait.iter().map(|w| silent.input(*w)).collect();
        let start = creature.at_rest();
        let mut state = on_tape(&silent, &start);
        let mut kept = Vec::with_capacity(steps / piece + 1);
        for step in 0..steps {
            if step % piece == 0 {
                kept.push(values(&state));
            }
            creature.step(&mut state, &numbers, step);
        }
        // The distance is the mean of all `x`, so at the end each of them has the same weight.
        let count = creature.points.len();
        Self {
            lesson: Lesson {
                distance: middle(&values(&state)) - middle(&start),
                slope: vec![0.0; gait.len()],
                echo: vec![0.0; steps],
                longest_tape: 0,
            },
            gait: gait.to_vec(),
            steps,
            piece,
            kept,
            state: values(&state),
            weight: State {
                places: vec![[1.0 / count as f64, 0.0, 0.0]; count],
                speeds: vec![[0.0; 3]; count],
            },
            tape: Tape::new(),
        }
    }

    /// Steps of time in each piece.
    #[must_use]
    pub fn piece(&self) -> usize {
        self.piece
    }

    /// Number of pieces that are still to do.
    #[must_use]
    pub fn pieces_left(&self) -> usize {
        self.kept.len()
    }

    /// Repeats the last piece that is left on the tape, and goes backwards through it.
    ///
    /// Returns `false` if there is no piece left.
    pub fn back(&mut self, creature: &Creature) -> bool {
        let Some(start) = self.kept.pop() else {
            return false;
        };
        self.state.clone_from(&start);
        let (tape, lesson) = (&mut self.tape, &mut self.lesson);
        tape.clear();
        let first = self.kept.len() * self.piece;
        let last = (first + self.piece).min(self.steps);
        let gait: Vec<Var> = self.gait.iter().map(|w| tape.input(*w)).collect();
        let start = on_tape(tape, &start);
        let mut state = start.clone();
        let mut speeds = Vec::with_capacity(self.piece);
        for step in first..last {
            creature.step(&mut state, &gait, step);
            speeds.push(state.speeds.clone());
        }

        // How each number at the end of the piece moves the distance is known. The tape turns this
        // into the same knowledge for the start of the piece.
        let ends = state.places.iter().chain(&state.speeds).flatten();
        let weights = self.weight.places.iter().chain(&self.weight.speeds);
        let results: Vec<_> = ends.copied().zip(weights.flatten().copied()).collect();
        let slopes = tape.backward_from(&results);
        let slope_of = |numbers: &[Var; 3]| numbers.map(|v| slopes.of(v));
        self.weight = State {
            places: start.places.iter().map(slope_of).collect(),
            speeds: start.speeds.iter().map(slope_of).collect(),
        };

        // Every piece uses the same numbers for the muscles, so their slopes add up.
        for (total, number) in lesson.slope.iter_mut().zip(&gait) {
            *total += slopes.of(*number);
        }
        for (echo, speeds) in lesson.echo[first..last].iter_mut().zip(&speeds) {
            let squares = speeds.iter().flatten().map(|v| slopes.of(*v).powi(2));
            *echo = squares.sum::<f64>().sqrt();
        }
        lesson.longest_tape = lesson.longest_tape.max(tape.len());
        true
    }
}

/// Makes the walk better, step by step, along the slope.
#[derive(Debug, Clone)]
pub struct Training {
    /// The numbers of the muscles now.
    pub gait: Vec<f64>,
    descent: Adam,
}

impl Training {
    /// Starts with a gait.
    #[must_use]
    pub fn new(gait: Vec<f64>) -> Self {
        Self {
            descent: Adam::new(gait.len()),
            gait,
        }
    }

    /// One step uphill, towards a longer way.
    ///
    /// A very long slope gets shorter first. It comes from a moment where the walk is on a knife's
    /// edge, and it says little about the walk a bit further away.
    pub fn step(&mut self, slope: &[f64], rate: f64) {
        let length = slope.iter().map(|s| s * s).sum::<f64>().sqrt();
        let part = (LONGEST_SLOPE / length).min(1.0);
        let down: Vec<f64> = slope.iter().map(|s| -s * part).collect();
        self.descent.step(&mut self.gait, &down, rate);
    }
}

/// The search without slopes: change the best walk by chance, and keep what goes further.
#[derive(Debug, Clone)]
pub struct Luck {
    /// The best numbers so far.
    pub gait: Vec<f64>,
    /// How far this walk goes.
    pub distance: f64,
    size: f64,
    random: Pcg32,
}

impl Luck {
    /// Starts with a gait.
    #[must_use]
    pub fn new(creature: &Creature, gait: Vec<f64>, steps: usize, seed: u64) -> Self {
        Self {
            distance: creature.distance(&gait, steps),
            gait,
            size: 0.1,
            random: Pcg32::new(seed),
        }
    }

    /// One run with a random change. Lucky changes make the next ones larger.
    pub fn attempt(&mut self, creature: &Creature, steps: usize) {
        let old = self.gait.iter();
        let gait: Vec<f64> = old
            .map(|w| normal(&mut self.random, *w, self.size))
            .collect();
        let distance = creature.distance(&gait, steps);
        if distance > self.distance {
            (self.gait, self.distance) = (gait, distance);
            self.size *= 1.5;
        } else {
            self.size *= 0.97;
        }
    }
}

fn dot<'t>(a: [Var<'t>; 3], b: [Var<'t>; 3]) -> Var<'t> {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn on_tape<'t>(tape: &'t Tape, state: &State) -> Moving<'t> {
    let all = |list: &[[f64; 3]]| list.iter().map(|p| tape.inputs(*p)).collect();
    Moving {
        places: all(&state.places),
        speeds: all(&state.speeds),
    }
}

fn values(state: &Moving) -> State {
    let all = |list: &[[Var; 3]]| list.iter().map(|p| p.map(|v| v.value)).collect();
    State {
        places: all(&state.places),
        speeds: all(&state.speeds),
    }
}

/// The mean `x` of all points.
#[must_use]
pub fn middle(state: &State) -> f64 {
    state.places.iter().map(|p| p[0]).sum::<f64>() / state.places.len() as f64
}
