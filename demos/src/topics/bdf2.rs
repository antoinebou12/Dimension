//! Implicit steps of time: a foil below a lamp, and balls on stiff springs.

use algorithms::mechanics::bdf2::{Foil, Law, Rule, Solver, Step, Swing, order};
use algorithms::mechanics::integrators::{DormandPrince, Method};
use wasm_bindgen::prelude::*;

/// Seconds after which the errors are compared.
const END: f64 = 2.0;

fn check(name: &str, value: f64, range: std::ops::RangeInclusive<f64>) -> Result<f64, String> {
    if range.contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{name} must be from {} to {}, but it is {value}",
            range.start(),
            range.end()
        ))
    }
}

fn foil(micrometers: f64) -> Result<Foil, String> {
    let thickness = check("the thickness", micrometers, 0.1..=1000.0)?;
    Ok(Foil::new(1e-6 * thickness))
}

fn rule(name: &str) -> Option<Rule> {
    match name {
        "bdf1" => Some(Rule::Bdf1),
        "trapezoid" => Some(Rule::Trapezoid),
        "bdf2" => Some(Rule::Bdf2),
        _ => None,
    }
}

/// The states after each step. A solver that fails gives numbers that are not finite.
fn path(foil: Foil, start: f64, method: &str, step: f64, count: usize) -> Result<Vec<f64>, String> {
    let mut out = vec![start];
    let slope = |t: f64, y: &[f64], out: &mut [f64]| out.copy_from_slice(&foil.slope(t, &[y[0]]));
    if let Some(rule) = rule(method) {
        let mut solver = Solver::new(rule, 0.0, [start]);
        for _ in 0..count {
            let done = solver.step(&foil, step).is_ok();
            out.push(if done { solver.state[0] } else { f64::NAN });
        }
    } else if method == "exact" {
        let mut solver = DormandPrince::new(0.0, &[start], 1e-5, 1e-12);
        for i in 1..=count {
            let end = step * i as f64;
            while solver.time() < end {
                solver.step(slope, end).map_err(|e| e.to_string())?;
            }
            out.push(solver.state()[0]);
        }
    } else {
        let explicit = match method {
            "euler" => Method::Euler,
            "rk4" => Method::RungeKutta4,
            _ => return Err(format!("there is no method called {method}")),
        };
        let (mut state, mut scratch) = ([start], Vec::new());
        for i in 0..count {
            explicit.step(slope, step * i as f64, step, &mut state, &mut scratch);
            out.push(state[0]);
        }
    }
    Ok(out)
}

/// The temperature of the foil after each step, in units of 1000 K, with "exact", "euler", "rk4",
/// "bdf1", "trapezoid" or "bdf2".
#[wasm_bindgen(js_name = foilPath)]
pub fn foil_path(
    micrometers: f64,
    start: f64,
    method: &str,
    step: f64,
    count: usize,
) -> Result<Vec<f64>, String> {
    let step = check("the step", step, 1e-4..=10.0)?;
    let start = check("the temperature", start, 0.0..=5.0)?;
    path(foil(micrometers)?, start, method, step, count.min(20_000))
}

/// The error in kelvins after 2 seconds, for each number of steps.
#[wasm_bindgen(js_name = foilErrors)]
pub fn foil_errors(micrometers: f64, method: &str, counts: &[u32]) -> Result<Vec<f64>, String> {
    let foil = foil(micrometers)?;
    let last = |method: &str, count: usize| {
        let all = path(foil, 0.6, method, END / count as f64, count)?;
        Ok::<_, String>(all[count])
    };
    let right = last("exact", 1)?;
    let error = |count: &u32| {
        let count = (*count).clamp(1, 20_000) as usize;
        Ok(1000.0 * (last(method, count)? - right).abs())
    };
    counts.iter().map(error).collect()
}

/// The power of the step with which the errors fall.
#[wasm_bindgen(js_name = fittedOrder)]
pub fn fitted_order(steps: &[f64], errors: &[f64]) -> f64 {
    order(steps, errors)
}

/// One implicit step after the other.
#[wasm_bindgen]
pub struct FoilLab {
    foil: Foil,
    solver: Solver<1>,
    last: Option<Step<1>>,
}

#[wasm_bindgen]
impl FoilLab {
    /// Starts with a thickness in micrometers, a temperature in units of 1000 K, and "bdf1" or
    /// "bdf2".
    #[wasm_bindgen(constructor)]
    pub fn new(micrometers: f64, start: f64, method: &str) -> Result<FoilLab, String> {
        let rule = rule(method).ok_or_else(|| format!("there is no rule called {method}"))?;
        Ok(Self {
            foil: foil(micrometers)?,
            solver: Solver::new(rule, 0.0, [check("the temperature", start, 0.0..=5.0)?]),
            last: None,
        })
    }

    /// Does a step. Returns the share of the last state and of the one before, what follows from both
    /// of them, the reach in seconds, and then all guesses. The last guess is the new state.
    pub fn take(&mut self, step: f64) -> Result<Vec<f64>, String> {
        let step = check("the step", step, 1e-4..=10.0)?;
        let done = self
            .solver
            .step(&self.foil, step)
            .map_err(|e| e.to_string())?;
        let mut out = vec![done.shares[0], done.shares[1], done.known[0], done.reach];
        out.extend(done.guesses.iter().map(|guess| guess[0]));
        self.last = Some(done);
        Ok(out)
    }

    /// What is left of the equation of the last step, for some temperatures.
    pub fn rest(&self, temperatures: &[f64]) -> Vec<f64> {
        let Some(step) = &self.last else {
            return Vec::new();
        };
        let rest = |t: &f64| step.rest(&self.foil, self.solver.time, &[*t])[0];
        temperatures.iter().map(rest).collect()
    }
}

/// The same ball on a stiff spring, moved with BDF1, BDF2, Runge-Kutta 4, and with tiny steps.
#[wasm_bindgen]
pub struct SwingLab {
    swing: Swing,
    implicit: [Solver<6>; 2],
    explicit: [f64; 6],
    exact: [f64; 6],
    start: [f64; 6],
    scratch: Vec<f64>,
}

#[wasm_bindgen]
impl SwingLab {
    /// A spring of 1 m that swings this many times per second.
    #[wasm_bindgen(constructor)]
    pub fn new(frequency: f64) -> Result<SwingLab, String> {
        let frequency = check("the frequency", frequency, 0.5..=100.0)?;
        let start = [0.8, -0.6, 0.0, 0.0, 0.0, 1.2];
        Ok(Self {
            swing: Swing {
                stiffness: (std::f64::consts::TAU * frequency).powi(2),
                length: 1.0,
            },
            implicit: [Rule::Bdf1, Rule::Bdf2].map(|rule| Solver::new(rule, 0.0, start)),
            explicit: start,
            exact: start,
            start,
            scratch: Vec::new(),
        })
    }

    /// Moves all balls by one step in seconds.
    pub fn step(&mut self, step: f64) -> Result<(), String> {
        let step = check("the step", step, 1e-4..=0.2)?;
        for solver in &mut self.implicit {
            solver.step(&self.swing, step).map_err(|e| e.to_string())?;
        }
        let swing = self.swing;
        let slope = |t: f64, y: &[f64], out: &mut [f64]| {
            if let Ok(state) = y.try_into() {
                out.copy_from_slice(&swing.slope(t, state));
            }
        };
        let method = Method::RungeKutta4;
        method.step(slope, 0.0, step, &mut self.explicit, &mut self.scratch);
        let parts = (step * swing.stiffness.sqrt() / 0.05).ceil();
        for _ in 0..parts as usize {
            method.step(slope, 0.0, step / parts, &mut self.exact, &mut self.scratch);
        }
        Ok(())
    }

    fn states(&self) -> [[f64; 6]; 4] {
        let [one, two] = &self.implicit;
        [one.state, two.state, self.explicit, self.exact]
    }

    /// Where the four balls are, three numbers each: BDF1, BDF2, Runge-Kutta 4, and the exact one.
    pub fn places(&self) -> Vec<f64> {
        self.states().iter().flat_map(|s| s[..3].to_vec()).collect()
    }

    /// The energy of the four balls, compared to the start.
    pub fn energies(&self) -> Vec<f64> {
        let whole = self.swing.energy(&self.start);
        let part = |state: &[f64; 6]| self.swing.energy(state) / whole;
        self.states().iter().map(part).collect()
    }
}
