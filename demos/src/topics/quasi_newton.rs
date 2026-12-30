//! Bindings of `algorithms::optimization::quasi_newton` for the page about BFGS.

use super::newton::landscape;
use algorithms::optimization::landscape::{HangingChain, Landscape};
use algorithms::optimization::newton::{Visit, flat_place, safe_newton};
use algorithms::optimization::quasi_newton::{
    Memory, Search, Trial, Wolfe, agreement, correct, line_search,
};
use wasm_bindgen::prelude::*;

type Table = [[f64; 2]; 2];

/// What a search remembers, by its name. `pairs` only matters for `few`.
fn memory(name: &str, pairs: usize) -> Result<Memory, String> {
    match name {
        "downhill" => Ok(Memory::Nothing),
        "bfgs" => Ok(Memory::Table),
        "few" => Ok(Memory::Pairs(pairs.clamp(1, 1000))),
        _ => Err(format!("unknown method {name}")),
    }
}

/// The inverse of a table with two rows, or nothing.
fn inverse(table: Table) -> Option<Table> {
    let columns = [
        flat_place([-1.0, 0.0], table)?,
        flat_place([0.0, -1.0], table)?,
    ];
    Some([0, 1].map(|row| [0, 1].map(|column: usize| columns[column][row])))
}

/// The three different numbers of a symmetric table.
fn three(table: Option<Table>) -> [f64; 3] {
    table.map_or([f64::NAN; 3], |[[a, b], [_, c]]| [a, b, c])
}

/// Numbers in one height with its slope, and different numbers in a table of curvatures.
const fn sizes(unknowns: usize) -> [usize; 2] {
    [1 + unknowns, unknowns * (unknowns + 1) / 2]
}

/// For each stop of Newton's method: how often it asked for a height with its slope so far, and for
/// a table of curvatures.
fn asked<const N: usize>(visits: &[Visit<N>]) -> impl Iterator<Item = [usize; 2]> + '_ {
    let mut asked = 1;
    visits.iter().enumerate().map(move |(tables, visit)| {
        let now = [asked, tables];
        if visit.part > 0.0 {
            // Each halving of a jump asks for one more height.
            asked += 1 + (1.0 / visit.part).log2().round() as usize;
        }
        now
    })
}

struct Stop {
    place: [f64; 2],
    height: f64,
    steep: f64,
    asked: usize,
    tables: usize,
    /// What the method believes to be the inverse of the curvature.
    learned: Option<Table>,
    direction: [f64; 2],
    trials: Vec<Trial>,
}

/// A walk in a landscape that learns the curvature.
#[wasm_bindgen]
pub struct LearnWalk {
    landscape: Landscape,
    stops: Vec<Stop>,
}

#[wasm_bindgen]
impl LearnWalk {
    /// `method` is `bfgs`, `few`, `downhill` or `newton`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, method: &str, x: f64, y: f64, most: usize) -> Result<Self, String> {
        if !(x.is_finite() && y.is_finite()) {
            return Err("the start must be a number".into());
        }
        let landscape = landscape(name, 1.0)?;
        let ground = |place: &[f64], slope: &mut [f64]| {
            let at = landscape.at([place[0], place[1]]);
            slope.copy_from_slice(&at.slope);
            at.value
        };
        if method == "newton" {
            let visits = safe_newton(&|place| landscape.at(place), [x, y], most.min(1000));
            let stop = |(visit, [asked, tables]): (&Visit<2>, [usize; 2])| Stop {
                place: visit.place,
                height: visit.at.value,
                steep: visit.at.slope[0].hypot(visit.at.slope[1]),
                asked,
                tables,
                learned: None,
                direction: visit.jump,
                trials: Vec::new(),
            };
            let stops = visits.iter().zip(asked(&visits)).map(stop).collect();
            return Ok(Self { landscape, stops });
        }
        let mut search = Search::new(ground, vec![x, y], memory(method, 5)?);
        let mut stops = Vec::new();
        loop {
            let mut stop = Stop {
                place: [search.place()[0], search.place()[1]],
                height: search.height(),
                steep: search.steepness(),
                asked: search.evaluations(),
                tables: 0,
                learned: search.table().map(|t| [[t[0], t[1]], [t[2], t[3]]]),
                direction: [0.0; 2],
                trials: Vec::new(),
            };
            let far = stops.len() < most.min(20_000) && stop.steep > 1e-9;
            let Some(step) = far.then(|| search.step()).flatten() else {
                stops.push(stop);
                return Ok(Self { landscape, stops });
            };
            stop.direction = [step.direction[0], step.direction[1]];
            stop.trials = step.trials;
            stops.push(stop);
        }
    }

    /// For each stop: x, y, height, length of the slope, distance to the closest valley, how often
    /// the search has asked for a height and slope so far, the direction along x and y, the part of
    /// it that was taken, and how many numbers were computed so far.
    pub fn stops(&self) -> Vec<f64> {
        let [slope, table] = sizes(2);
        let numbers = self.stops.iter().flat_map(|stop| {
            [
                stop.place[0],
                stop.place[1],
                stop.height,
                stop.steep,
                self.landscape.distance(stop.place),
                stop.asked as f64,
                stop.direction[0],
                stop.direction[1],
                stop.trials.last().map_or(0.0, |trial| trial.part),
                (stop.asked * slope + stop.tables * table) as f64,
            ]
        });
        numbers.collect()
    }

    /// For each stop: three numbers of the learned curvature, three of the true one, and the least
    /// and the largest part of the true curvature that the learned one has. What does not exist is no
    /// number.
    pub fn curvatures(&self) -> Vec<f64> {
        let numbers = self.stops.iter().flat_map(|stop| {
            let truth = self.landscape.at(stop.place).curvature;
            let [a, b, c] = three(stop.learned.and_then(inverse));
            let [d, e, f] = three(Some(truth));
            let parts = stop.learned.and_then(|learned| agreement(learned, truth));
            let [least, most] = parts.unwrap_or([f64::NAN; 2]);
            [a, b, c, d, e, f, least, most]
        });
        numbers.collect()
    }

    /// Parts of the direction that the line search tried at a stop. The last one was taken.
    pub fn trials(&self, stop: usize) -> Vec<f64> {
        let trials = self.stops.get(stop).map_or(&[][..], |stop| &stop.trials);
        trials.iter().map(|trial| trial.part).collect()
    }
}

/// One line search from a place in a landscape straight downhill.
#[wasm_bindgen]
pub struct WolfeLine {
    landscape: Landscape,
    place: [f64; 2],
    way: [f64; 2],
}

#[wasm_bindgen]
impl WolfeLine {
    /// The line goes from (x, y) in the direction `angle`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, x: f64, y: f64, angle: f64) -> Result<Self, String> {
        if ![x, y, angle].iter().all(|v| v.is_finite()) {
            return Err("the start must be a number".into());
        }
        Ok(Self {
            landscape: landscape(name, 1.0)?,
            place: [x, y],
            way: [angle.cos(), angle.sin()],
        })
    }

    fn at(&self, part: f64) -> Trial {
        let place = [0, 1].map(|i| self.place[i] + part * self.way[i]);
        let at = self.landscape.at(place);
        Trial {
            part,
            height: at.value,
            slope: at.slope[0] * self.way[0] + at.slope[1] * self.way[1],
        }
    }

    /// `count` places on the line up to the length `far`. For each: length, height, slope along the
    /// line, and 1 for each of both conditions that it fulfills.
    pub fn line(&self, far: f64, count: usize, fall: f64, flatten: f64) -> Vec<f64> {
        let rules = Wolfe { fall, flatten };
        let start = self.at(0.0);
        let last = (count.clamp(2, 5000) - 1) as f64;
        let ends = (0..=last as usize).map(|i| self.at(far * i as f64 / last));
        ends.flat_map(|end| {
            let falls = f64::from(u8::from(rules.falls(&start, &end)));
            let flattens = f64::from(u8::from(rules.flattens(&start, &end)));
            [end.part, end.height, end.slope, falls, flattens]
        })
        .collect()
    }

    /// Lengths that the search tries, if it begins with `first`. The last one is the answer.
    pub fn search(&self, first: f64, fall: f64, flatten: f64) -> Vec<f64> {
        let at = |part: f64| {
            let trial = self.at(part);
            (trial.height, trial.slope)
        };
        let trials = line_search(at, self.at(0.0), first.max(1e-6), Wolfe { fall, flatten });
        trials.iter().map(|trial| trial.part).collect()
    }

    /// What BFGS learns from a step of this length, if it believed in the curvature 1 everywhere
    /// before: three numbers of the learned curvature, and the change of the slope times the step.
    /// If that is not above zero, nothing is learned and the curvature stays 1.
    pub fn learn(&self, length: f64) -> Vec<f64> {
        let end = [0, 1].map(|i| self.place[i] + length * self.way[i]);
        let [from, to] = [self.place, end].map(|place| self.landscape.at(place).slope);
        let step = self.way.map(|w| length * w);
        let change = [0, 1].map(|i| to[i] - from[i]);
        let mut table = [1.0, 0.0, 0.0, 1.0];
        correct(&mut table, &step, &change);
        let learned = inverse([[table[0], table[1]], [table[2], table[3]]]);
        let along = step[0] * change[0] + step[1] * change[1];
        three(learned).into_iter().chain([along]).collect()
    }
}

/// Unknowns of the chain in the race.
const UNKNOWNS: usize = 40;
const CHAIN: HangingChain = HangingChain {
    beads: UNKNOWNS / 2,
    length: 1.2,
    stiffness: 40.0,
    weight: 1.0,
};

/// One method that lets a chain with 20 beads fall into its lowest place.
#[wasm_bindgen]
pub struct ChainRun {
    /// For each stop: the places of the beads, the height, how often it asked for height and slope,
    /// and for a table of curvatures.
    stops: Vec<(Vec<f64>, f64, usize, usize)>,
    remembered: usize,
}

#[wasm_bindgen]
impl ChainRun {
    /// `method` is `bfgs`, `few`, `downhill` or `newton`, and only `few` uses `pairs`.
    #[wasm_bindgen(constructor)]
    pub fn new(method: &str, pairs: usize, most: usize) -> Result<Self, String> {
        let start = CHAIN.start();
        if method == "newton" {
            let start: [f64; UNKNOWNS] = start.try_into().map_err(|_| "the chain does not fit")?;
            let visits = safe_newton(&|x| CHAIN.at::<UNKNOWNS>(x), start, most.min(200));
            return Ok(Self::from_newton(&visits));
        }
        let ground = |x: &[f64], slope: &mut [f64]| CHAIN.energy(x, slope);
        let mut search = Search::new(ground, start, memory(method, pairs)?);
        let mut stops = Vec::new();
        let mut remembered = 0;
        loop {
            stops.push((
                search.place().to_vec(),
                search.height(),
                search.evaluations(),
                0,
            ));
            remembered = remembered.max(search.remembered());
            let done = stops.len() > most.min(20_000) || search.steepness() < 1e-7;
            if done || search.step().is_none() {
                return Ok(Self { stops, remembered });
            }
        }
    }

    fn from_newton(visits: &[Visit<UNKNOWNS>]) -> Self {
        let stop = |(visit, [asked, tables]): (&Visit<UNKNOWNS>, [usize; 2])| {
            (visit.place.to_vec(), visit.at.value, asked, tables)
        };
        Self {
            stops: visits.iter().zip(asked(visits)).map(stop).collect(),
            remembered: UNKNOWNS * UNKNOWNS,
        }
    }

    /// For each stop: height, how often the method asked for height and slope, for a table of
    /// curvatures, and how many numbers were computed for all of that.
    pub fn stops(&self) -> Vec<f64> {
        let [slope, table] = sizes(UNKNOWNS);
        let numbers = self.stops.iter().flat_map(|(_, height, asked, tables)| {
            let numbers = asked * slope + tables * table;
            [*height, *asked as f64, *tables as f64, numbers as f64]
        });
        numbers.collect()
    }

    /// Numbers about the curvature that the method keeps.
    #[wasm_bindgen(getter)]
    pub fn remembered(&self) -> usize {
        self.remembered
    }

    /// Places of the beads at a stop, as x and y.
    pub fn beads(&self, stop: usize) -> Vec<f64> {
        self.stops
            .get(stop)
            .map_or_else(Vec::new, |stop| stop.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_start_of_the_page_arrives() {
        for name in ["banana", "rosenbrock", "four", "hills"] {
            for x in [-1.8, -0.4, 0.0, 1.3] {
                for y in [-0.3, 0.0, 1.1, 2.4] {
                    let walk = LearnWalk::new(name, "bfgs", x, y, 200).unwrap();
                    let stops = walk.stops();
                    assert!(stops.iter().all(|v| v.is_finite()));
                    assert!(stops[stops.len() - 6] < 1e-6, "{name} {x} {y}");
                    let curvatures = walk.curvatures();
                    assert_eq!(curvatures.len() / 8, stops.len() / 10);
                    assert!(
                        curvatures[0].is_nan() && curvatures[8..].iter().all(|v| !v.is_infinite())
                    );
                    assert!(!walk.trials(0).is_empty() && walk.trials(9999).is_empty());
                }
            }
        }
    }

    #[test]
    fn close_to_the_goal_the_ellipses_agree() {
        for name in ["banana", "rosenbrock"] {
            let walk = LearnWalk::new(name, "bfgs", -1.2, 1.0, 200).unwrap();
            let curvatures = walk.curvatures();
            let [least, most] = [curvatures.len() - 2, curvatures.len() - 1].map(|i| curvatures[i]);
            assert!(least > 0.8 && most < 1.2, "{name}: {least} {most}");
        }
    }

    #[test]
    fn newton_pays_for_each_table() {
        let walk = LearnWalk::new("banana", "newton", -1.2, 1.0, 200).unwrap();
        for (tables, stop) in walk.stops().as_chunks::<10>().0.iter().enumerate() {
            assert!(stop[5] >= 1.0 + tables as f64);
            assert_eq!(stop[9], 3.0 * stop[5] + 3.0 * tables as f64);
        }
    }

    #[test]
    fn a_step_that_bends_down_teaches_nothing() {
        let line = WolfeLine::new("hills", -0.2, 0.9, 0.0).unwrap();
        let samples = line.line(3.0, 200, 1e-4, 0.9);
        for sample in samples.as_chunks::<5>().0.iter().skip(1) {
            let learned = line.learn(sample[0]);
            // The second condition is what makes the change of the slope positive.
            assert!(sample[4] == 0.0 || learned[3] > 0.0);
            assert_eq!(learned[..3] == [1.0, 0.0, 1.0], learned[3] <= 0.0);
        }
        let tried = line.search(0.1, 1e-4, 0.1);
        let end = line.line(2.0 * tried[tried.len() - 1], 3, 1e-4, 0.1);
        assert_eq!(end[8..10], [1.0, 1.0]);
    }

    #[test]
    fn all_methods_let_the_chain_fall_to_the_same_place() {
        let run = |method| ChainRun::new(method, 5, 20_000).unwrap();
        let ends = ["newton", "bfgs", "few", "downhill"].map(|method| {
            let run = run(method);
            let stops = run.stops();
            stops[stops.len() - 4]
        });
        assert!(
            ends.iter().all(|end| (end - ends[0]).abs() < 1e-9),
            "{ends:?}"
        );
        assert_eq!(run("few").remembered(), 400);
        assert_eq!(run("bfgs").beads(3).len(), UNKNOWNS);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(LearnWalk::new("moon", "bfgs", 0.0, 0.0, 9).is_err());
        assert!(LearnWalk::new("hills", "guess", 0.0, 0.0, 9).is_err());
        assert!(LearnWalk::new("hills", "bfgs", f64::NAN, 0.0, 9).is_err());
        assert!(WolfeLine::new("hills", 0.0, 0.0, f64::INFINITY).is_err());
        assert!(ChainRun::new("guess", 5, 9).is_err());
    }
}
