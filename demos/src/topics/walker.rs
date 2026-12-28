//! Bindings of `algorithms::gradients::walker` for the page about a creature that learns to walk.

use algorithms::gradients::tape::Step;
use algorithms::gradients::walker::{Creature, Luck, State, TICK, Training, Trip};
use algorithms::more_statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// Steps of time on one piece of the tape.
const PIECE: usize = 20;
/// Longest run in steps of time: 10 seconds.
const LONGEST: usize = 2000;

/// The creature, and the size of its steps of learning. This is about the change of each number.
fn creature_of(name: &str) -> Result<(Creature, f64), String> {
    match name {
        "legs" => Ok((Creature::four_legs(), 0.02)),
        // The worm is slow and calm, so it can take longer steps.
        "worm" => Ok((Creature::worm(), 0.1)),
        _ => Err(format!("unknown creature {name}")),
    }
}

fn steps_of(steps: usize) -> Result<usize, String> {
    if (1..=LONGEST).contains(&steps) {
        Ok(steps)
    } else {
        Err(format!("a run has 1 to {LONGEST} steps"))
    }
}

/// Seconds for one step of time.
#[wasm_bindgen(js_name = walkerTick)]
pub fn walker_tick() -> f64 {
    TICK
}

/// Two equal creatures: one learns from slopes, and the other tries its luck.
#[wasm_bindgen]
pub struct WalkerSchool {
    creature: Creature,
    rate: f64,
    steps: usize,
    training: Training,
    trip: Trip,
    /// The gait with the longest way, and this way.
    best: (f64, Vec<f64>),
    luck: Luck,
    learned: usize,
}

#[wasm_bindgen]
impl WalkerSchool {
    /// `name` is `legs` or `worm`, and `steps` the length of the runs for learning.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, steps: usize, seed: u32) -> Result<Self, String> {
        let (creature, rate) = creature_of(name)?;
        let steps = steps_of(steps)?;
        let gait = creature.newborn(&mut Pcg32::new(u64::from(seed)));
        let trip = Trip::new(&creature, &gait, steps, PIECE);
        Ok(Self {
            best: (trip.lesson.distance, gait.clone()),
            luck: Luck::new(&creature, gait.clone(), steps, u64::from(seed) + 100),
            training: Training::new(gait),
            trip,
            creature,
            rate,
            steps,
            learned: 0,
        })
    }

    /// Goes back through one piece of time. When the start is reached, the creature learns from it
    /// and runs again. Returns whether this happened.
    #[wasm_bindgen(js_name = learnPiece)]
    pub fn learn_piece(&mut self) -> bool {
        if self.trip.back(&self.creature) {
            return false;
        }
        self.training.step(&self.trip.lesson.slope, self.rate);
        self.trip = Trip::new(&self.creature, &self.training.gait, self.steps, PIECE);
        self.learned += 1;
        let distance = self.trip.lesson.distance;
        if distance > self.best.0 {
            self.best = (distance, self.training.gait.clone());
        }
        true
    }

    /// The other creature tries this number of random changes.
    #[wasm_bindgen(js_name = tryLuck)]
    pub fn try_luck(&mut self, count: usize) {
        for _ in 0..count.min(1000) {
            self.luck.attempt(&self.creature, self.steps);
        }
    }

    /// Steps of learning so far.
    #[wasm_bindgen(getter)]
    pub fn learned(&self) -> usize {
        self.learned
    }

    /// Way of the gait that learns now, the best way so far, and the best way by luck, in meters.
    pub fn distances(&self) -> Vec<f64> {
        vec![self.trip.lesson.distance, self.best.0, self.luck.distance]
    }

    /// Unknown numbers in the gait.
    #[wasm_bindgen(getter)]
    pub fn unknowns(&self) -> usize {
        self.training.gait.len()
    }

    /// Both points and the number of the muscle, or −1, for each spring.
    pub fn springs(&self) -> Vec<i32> {
        let springs = self.creature.springs.iter();
        springs
            .flat_map(|spring| {
                let [a, b] = spring.ends.map(|end| end as i32);
                [a, b, spring.muscle.map_or(-1, |m| m as i32)]
            })
            .collect()
    }

    /// Length of each spring without load.
    #[wasm_bindgen(js_name = restLengths)]
    pub fn rest_lengths(&self) -> Vec<f64> {
        self.creature.springs.iter().map(|s| s.length).collect()
    }

    /// Places of all points before the first and after each step. `who` is `best`, `now` or `luck`.
    pub fn run(&self, who: &str, steps: usize) -> Result<Vec<f32>, String> {
        let gait = match who {
            "best" => &self.best.1,
            "now" => &self.training.gait,
            "luck" => &self.luck.gait,
            _ => return Err(format!("unknown creature {who}")),
        };
        let states = self.creature.run(gait, steps_of(steps)?);
        let places = |state: &State| state.places.clone().into_flattened();
        Ok(states.iter().flat_map(places).map(|v| v as f32).collect())
    }
}

/// The gait of the four legs after 100 lessons of 2 seconds, rounded. One row for each muscle.
const LEARNED: [[f64; 5]; 12] = [
    [0.02, 0.65, -0.18, -0.8, 0.01],
    [-0.35, 0.21, 0.71, -1.34, 0.28],
    [0.07, 0.0, 0.22, -0.17, -0.22],
    [0.13, 0.46, -0.53, -0.62, 0.36],
    [0.02, -0.27, -1.45, -1.25, 0.3],
    [0.05, 0.0, -0.11, 0.05, -0.37],
    [0.86, -0.02, -0.1, 0.73, 0.51],
    [-0.15, 0.0, -0.69, -1.17, 0.09],
    [-0.06, -0.19, 0.99, 0.22, 0.45],
    [0.46, 0.48, 0.35, 0.73, -0.37],
    [-0.33, 0.04, -0.96, -0.68, 0.25],
    [-0.66, 0.06, 0.56, -0.06, 0.26],
];

/// The gait of a new creature with four legs, or the one after many lessons.
fn gait_of(learned: bool) -> Vec<f64> {
    if learned {
        LEARNED.as_flattened().to_vec()
    } else {
        Creature::four_legs().newborn(&mut Pcg32::new(0))
    }
}

/// Distance of the four legs if one number of the gait changes by `change`.
#[wasm_bindgen(js_name = walkerDistance)]
pub fn walker_distance(
    learned: bool,
    number: usize,
    change: f64,
    steps: usize,
) -> Result<f64, String> {
    let mut gait = gait_of(learned);
    *gait.get_mut(number).ok_or("there is no such number")? += change;
    Ok(Creature::four_legs().distance(&gait, steps_of(steps)?))
}

/// The way back through one run of the four legs, piece by piece.
#[wasm_bindgen]
pub struct WalkerTrip {
    creature: Creature,
    trip: Trip,
}

#[wasm_bindgen]
impl WalkerTrip {
    /// Runs forwards and keeps one state for each `piece` steps.
    #[wasm_bindgen(constructor)]
    pub fn new(learned: bool, steps: usize, piece: usize) -> Result<Self, String> {
        if piece == 0 {
            return Err("a piece needs at least one step".into());
        }
        let creature = Creature::four_legs();
        let trip = Trip::new(&creature, &gait_of(learned), steps_of(steps)?, piece);
        Ok(Self { creature, trip })
    }

    /// Goes back through one more piece. Returns `false` at the start.
    pub fn back(&mut self) -> bool {
        self.trip.back(&self.creature)
    }

    /// Pieces that are still to do.
    #[wasm_bindgen(getter)]
    pub fn left(&self) -> usize {
        self.trip.pieces_left()
    }

    /// Places of the points where the way back has arrived, and then for each point how many
    /// meters further the creature gets for each m/s that the point is faster here.
    pub fn moment(&self) -> Vec<f64> {
        let places = self.trip.state.places.iter().flatten();
        let slopes = self.trip.weight.speeds.iter().flatten();
        places.chain(slopes).copied().collect()
    }

    /// How strongly the distance depends on the speeds in each step. 0 where the way back has
    /// not been yet.
    pub fn echo(&self) -> Vec<f64> {
        self.trip.lesson.echo.clone()
    }

    /// The slope of the distance for each number of the gait, up to here.
    pub fn slope(&self) -> Vec<f64> {
        self.trip.lesson.slope.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn distance(&self) -> f64 {
        self.trip.lesson.distance
    }

    /// Bytes of the longest tape so far, and of all states that were kept at the start.
    pub fn memory(&self) -> Vec<f64> {
        let state = 6 * self.creature.points.len() * size_of::<f64>();
        let pieces = self.trip.lesson.echo.len().div_ceil(self.trip.piece());
        let tape = self.trip.lesson.longest_tape * size_of::<Step>();
        vec![tape as f64, (state * pieces) as f64]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_school_teaches_and_shows_its_creatures() {
        let mut school = WalkerSchool::new("legs", 100, 1).unwrap();
        let first = school.distances()[0];
        while !school.learn_piece() {}
        school.try_luck(3);
        assert_eq!(school.learned(), 1);
        assert_eq!(school.unknowns(), 60);
        assert_eq!(school.rest_lengths().len() * 3, school.springs().len());
        for who in ["best", "now", "luck"] {
            assert_eq!(school.run(who, 50).unwrap().len(), 51 * 12 * 3);
        }
        // The best of each side never gets worse.
        assert!(school.distances()[1..].iter().all(|far| *far >= first));
    }

    #[test]
    fn the_stored_gait_walks() {
        let new = walker_distance(false, 0, 0.0, 400).unwrap();
        let learned = walker_distance(true, 0, 0.0, 400).unwrap();
        assert!(new.abs() < 1.0 && learned > 6.0, "{new} {learned}");
    }

    #[test]
    fn the_numbers_in_the_text_of_the_page_are_right() {
        let whole = |steps: usize, piece: usize| {
            let mut trip = WalkerTrip::new(true, steps, piece).unwrap();
            while trip.back() {}
            let length = trip.slope().iter().map(|s| s * s).sum::<f64>().sqrt();
            (length, trip.memory())
        };
        for (steps, length) in [(400, 4.0), (800, 640.0), (1600, 360_000.0)] {
            let (found, _) = whole(steps, 20);
            assert!((found / length - 1.0).abs() < 0.03, "{steps}: {found}");
        }
        let (tape, kept) = (whole(400, 400).1[0], whole(400, 20).1);
        // 630,816 lines of 24 bytes.
        assert!((tape - 15.14e6).abs() < 0.05e6, "{tape}");
        assert!((kept[0] - 0.77e6).abs() < 0.02e6, "{kept:?}");
        assert!((kept[1] - 11.5e3).abs() < 0.1e3, "{kept:?}");
    }

    #[test]
    fn a_trip_ends_at_the_start() {
        let mut trip = WalkerTrip::new(true, 95, 10).unwrap();
        assert_eq!(trip.left(), 10);
        while trip.back() {}
        assert_eq!(trip.left(), 0);
        assert!(trip.echo().iter().all(|e| *e > 0.0));
        assert_eq!(trip.moment().len(), 72);
        // At the start, the creature stands.
        assert_eq!(
            trip.moment()[..36],
            *Creature::four_legs().points.as_flattened()
        );
        assert!(trip.memory()[0] > trip.memory()[1]);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(WalkerSchool::new("fish", 100, 1).is_err());
        assert!(WalkerSchool::new("worm", 0, 1).is_err());
        assert!(WalkerSchool::new("worm", 100_000, 1).is_err());
        assert!(WalkerTrip::new(true, 100, 0).is_err());
        assert!(walker_distance(true, 60, 0.0, 100).is_err());
    }
}
