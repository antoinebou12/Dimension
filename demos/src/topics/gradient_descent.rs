//! Bindings of `algorithms::optimization::descent` for the page about gradient descent.

use super::newton::landscape;
use algorithms::optimization::adam::Adam;
use algorithms::optimization::descent::{Momentum, best_momentum, best_rate, descend};
use algorithms::optimization::landscape::Landscape;
use wasm_bindgen::prelude::*;

/// A runner that is farther away than this has flown off and stops.
const AWAY: f64 = 1e6;

/// Positions of plain gradient descent on the parabola `curvature · x² / 2`.
#[wasm_bindgen(js_name = descentOnParabola)]
pub fn parabola(curvature: f64, rate: f64, start: f64, steps: usize) -> Vec<f64> {
    let mut place = [start];
    let mut places = vec![start];
    for _ in 0..steps.min(1000) {
        let slope = [curvature * place[0]];
        descend(&mut place, &slope, rate);
        if place[0].is_nan() || place[0].abs() > AWAY {
            break;
        }
        places.push(place[0]);
    }
    places
}

/// The limit of the rate for a valley, the best rate and its factor per step, and then the best
/// rate with momentum, the part that it keeps, and its factor per step.
#[wasm_bindgen(js_name = descentRates)]
pub fn rates(narrow: f64) -> Vec<f64> {
    let (rate, factor) = best_rate(1.0, narrow);
    let (heavy, keep, with) = best_momentum(1.0, narrow);
    vec![2.0 / narrow, rate, factor, heavy, keep, with]
}

enum Method {
    Plain,
    Momentum(Momentum),
    Adam(Adam),
}

struct Runner {
    method: Method,
    rate: f64,
    place: [f64; 2],
    away: bool,
}

/// Runners with different methods who start at the same place.
#[wasm_bindgen]
pub struct DescentRace {
    landscape: Landscape,
    runners: Vec<Runner>,
    start: [f64; 2],
}

#[wasm_bindgen]
impl DescentRace {
    /// `narrow` only matters for the landscape `valley`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, narrow: f64, x: f64, y: f64) -> Result<Self, String> {
        if !(x.is_finite() && y.is_finite()) {
            return Err("the start must be a number".into());
        }
        Ok(Self {
            landscape: landscape(name, narrow)?,
            runners: Vec::new(),
            start: [x, y],
        })
    }

    /// Adds a runner. `method` is `plain`, `momentum` or `adam`. Only momentum uses `keep`.
    pub fn add(&mut self, method: &str, rate: f64, keep: f64) -> Result<(), String> {
        if !(0.0..=1e3).contains(&rate) || !(0.0..1.0).contains(&keep) {
            return Err("the rate must not be negative, and the kept part must be below 1".into());
        }
        let method = match method {
            "plain" => Method::Plain,
            "momentum" => Method::Momentum(Momentum::new(2, keep)),
            "adam" => Method::Adam(Adam::new(2)),
            _ => return Err(format!("unknown method {method}")),
        };
        self.runners.push(Runner {
            method,
            rate,
            place: self.start,
            away: false,
        });
        Ok(())
    }

    /// Everybody takes one step.
    pub fn step(&mut self) {
        for runner in self.runners.iter_mut().filter(|runner| !runner.away) {
            let slope = self.landscape.at(runner.place).slope;
            let before = runner.place;
            match &mut runner.method {
                Method::Plain => descend(&mut runner.place, &slope, runner.rate),
                Method::Momentum(ball) => ball.step(&mut runner.place, &slope, runner.rate),
                Method::Adam(adam) => adam.step(&mut runner.place, &slope, runner.rate),
            }
            let far = runner.place[0].hypot(runner.place[1]);
            if far.is_nan() || far > AWAY {
                runner.away = true;
                runner.place = before;
            }
        }
    }

    /// For each runner: x, y, height, and 1 if it flew away.
    pub fn runners(&self) -> Vec<f64> {
        let numbers = self.runners.iter().flat_map(|runner| {
            let [x, y] = runner.place;
            let height = self.landscape.at(runner.place).value;
            [x, y, height, f64::from(u8::from(runner.away))]
        });
        numbers.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_rate_of_the_page_gives_something_else_than_numbers() {
        for name in ["valley", "banana", "hills"] {
            for narrow in [1.0, 100.0] {
                let mut race = DescentRace::new(name, narrow, -2.0, 2.0).unwrap();
                for method in ["plain", "momentum", "adam"] {
                    for rate in [0.0, 1e-3, 0.1, 2.0, 1000.0] {
                        race.add(method, rate, 0.99).unwrap();
                    }
                }
                for _ in 0..3000 {
                    race.step();
                }
                assert!(race.runners().iter().all(|v| v.is_finite()), "{name}");
            }
        }
        for rate in [0.0, 1.0, 2.0, 2.2, 50.0] {
            assert!(parabola(1.0, rate, 3.0, 1000).iter().all(|x| x.is_finite()));
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(DescentRace::new("moon", 1.0, 0.0, 0.0).is_err());
        assert!(DescentRace::new("valley", 0.0, 0.0, 0.0).is_err());
        let mut race = DescentRace::new("hills", 1.0, 0.0, 0.0).unwrap();
        assert!(race.add("plain", f64::NAN, 0.0).is_err());
        assert!(race.add("momentum", 0.1, 1.0).is_err() && race.add("jump", 0.1, 0.0).is_err());
    }
}
