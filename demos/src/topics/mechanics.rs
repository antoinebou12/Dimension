//! Bindings of `algorithms::mechanics` for its pages.

use algorithms::mechanics::integrators::{DormandPrince, Method, compare_stiff_integrators};
use algorithms::mechanics::orbits::{Orbit, SUN};
use algorithms::mechanics::truss::{
    Bridge, Cause, Forces, Support, Truss, TrussError, bridge, weight_on_deck,
};
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

/// A truss with its loads and, after `solve`, its forces. Lengths are in meters.
#[wasm_bindgen]
pub struct TrussModel {
    truss: Truss,
    loads: Vec<[f64; 2]>,
    forces: Forces,
}

#[wasm_bindgen]
impl TrussModel {
    /// Takes two numbers for each joint and each bar, and the joints with the pin and the roller.
    #[wasm_bindgen(constructor)]
    pub fn new(joints: &[f64], bars: &[u32], pin: usize, roller: usize) -> Self {
        let bars = bars.as_chunks::<2>().0.iter();
        Self::from(Truss {
            joints: joints.as_chunks::<2>().0.to_vec(),
            bars: bars.map(|b| b.map(|j| j as usize)).collect(),
            supports: vec![(pin, Support::Pin), (roller, Support::Roller)],
        })
    }

    /// A bridge: `warren`, `pratt` or `howe`. The joints of the deck come first.
    pub fn bridge(kind: &str, panels: usize, panel: f64, height: f64) -> Result<Self, String> {
        let kind = match kind {
            "warren" => Bridge::Warren,
            "pratt" => Bridge::Pratt,
            "howe" => Bridge::Howe,
            _ => return Err(format!("unknown bridge {kind}")),
        };
        if panels < 2 || panels % 2 == 1 || panels > 40 {
            return Err(format!("a bridge cannot have {panels} panels"));
        }
        Ok(Self::from(bridge(kind, panels, panel, height)))
    }

    pub fn joints(&self) -> Vec<f64> {
        self.truss.joints.concat()
    }

    pub fn bars(&self) -> Vec<u32> {
        let ends = self.truss.bars.iter().flatten();
        ends.map(|j| *j as u32).collect()
    }

    #[wasm_bindgen(js_name = moveJoint)]
    pub fn move_joint(&mut self, joint: usize, x: f64, y: f64) {
        if let Some(place) = self.truss.joints.get_mut(joint) {
            *place = [x, y];
        }
    }

    #[wasm_bindgen(js_name = addBar)]
    pub fn add_bar(&mut self, a: usize, b: usize) {
        self.truss.bars.push([a, b]);
    }

    #[wasm_bindgen(js_name = removeBar)]
    pub fn remove_bar(&mut self, bar: usize) {
        if bar < self.truss.bars.len() {
            self.truss.bars.remove(bar);
        }
    }

    /// Sets the load on one joint.
    #[wasm_bindgen(js_name = setLoad)]
    pub fn set_load(&mut self, joint: usize, x: f64, y: f64) {
        if let Some(load) = self.loads.get_mut(joint) {
            *load = [x, y];
        }
    }

    /// Puts one weight on the deck, which is the first `deck` joints.
    #[wasm_bindgen(js_name = setWeight)]
    pub fn set_weight(&mut self, deck: usize, x: f64, weight: f64) -> Result<(), String> {
        if deck < 2 || deck > self.truss.joints.len() {
            return Err(format!("the deck cannot have {deck} joints"));
        }
        self.loads = weight_on_deck(&self.truss.joints, deck, x, weight);
        Ok(())
    }

    /// Finds all forces. Returns `stands`, `loose`, `unstable` or `overdetermined`.
    pub fn solve(&mut self) -> Result<String, String> {
        let state = match self.truss.solve(&self.loads) {
            Ok(forces) => {
                self.forces = forces;
                return Ok("stands".into());
            }
            Err(TrussError::Loose { .. }) => "loose",
            Err(TrussError::Unstable) => "unstable",
            Err(TrussError::Overdetermined { .. }) => "overdetermined",
            Err(error) => return Err(error.to_string()),
        };
        self.forces = Forces::default();
        Ok(state.into())
    }

    /// Force in each bar. Positive means pulled.
    #[wasm_bindgen(js_name = barForces)]
    pub fn bar_forces(&self) -> Vec<f64> {
        self.forces.bars.clone()
    }

    /// Force of the pin and of the roller, two numbers each.
    pub fn reactions(&self) -> Vec<f64> {
        self.forces.reactions.concat()
    }

    /// Two numbers for each joint: how it starts to move. Empty if nothing moves.
    pub fn collapse(&self) -> Result<Vec<f64>, String> {
        let steps = self.truss.collapse(&self.loads);
        let steps = steps.map_err(|error| error.to_string())?;
        Ok(steps.unwrap_or_default().concat())
    }

    /// All forces on one joint, three numbers each: −1 for the load, −2 for the ground or the index
    /// of the bar, and then the force.
    #[wasm_bindgen(js_name = forcesAt)]
    pub fn forces_at(&self, joint: usize) -> Vec<f64> {
        let forces = self.truss.forces_at(joint, &self.loads, &self.forces);
        let flat = |(cause, [x, y]): (Cause, [f64; 2])| match cause {
            Cause::Load => [-1.0, x, y],
            Cause::Support => [-2.0, x, y],
            Cause::Bar(bar) => [bar as f64, x, y],
        };
        forces.into_iter().flat_map(flat).collect()
    }
}

impl From<Truss> for TrussModel {
    fn from(truss: Truss) -> Self {
        Self {
            loads: vec![[0.0; 2]; truss.joints.len()],
            truss,
            forces: Forces::default(),
        }
    }
}

fn method(name: &str) -> Result<Method, String> {
    Ok(match name {
        "euler" => Method::Euler,
        "symplectic" => Method::SymplecticEuler,
        "leapfrog" => Method::Leapfrog,
        "rk4" => Method::RungeKutta4,
        _ => return Err(format!("unknown method {name}")),
    })
}

/// Pull of the sun, for lengths in astronomical units and times in years.
fn sun(_t: f64, s: &[f64], out: &mut [f64]) {
    let pull = -TAU * TAU / s[0].hypot(s[1]).powi(3);
    out.copy_from_slice(&[s[2], s[3], pull * s[0], pull * s[1]]);
}

fn orbit_energy(s: &[f64]) -> f64 {
    0.5 * (s[2] * s[2] + s[3] * s[3]) - TAU * TAU / s[0].hypot(s[1])
}

/// The two ends of an orbit whose longer half axis is `size`: next to the sun, and far away.
fn ends(eccentricity: f64, size: f64) -> Result<[[f64; 4]; 2], String> {
    if !(0.0..1.0).contains(&eccentricity) {
        return Err(format!(
            "the eccentricity must be from 0 to 1, got {eccentricity}"
        ));
    }
    let ends = Orbit::on_ellipse(SUN, eccentricity, size);
    Ok(ends.map(|end| [end.place[0], end.place[1], end.velocity[0], end.velocity[1]]))
}

fn check_steps(steps: usize) -> Result<usize, String> {
    if (1..=1_000_000).contains(&steps) {
        Ok(steps)
    } else {
        Err(format!("{steps} steps are not possible"))
    }
}

/// A planet that needs one year for its orbit, with equal steps. Three numbers for each step: the
/// place, and by how much the energy is wrong, as a part of the energy at the start.
#[wasm_bindgen(js_name = orbitRun)]
pub fn orbit_run(
    name: &str,
    eccentricity: f64,
    steps_per_orbit: usize,
    orbits: usize,
) -> Result<Vec<f64>, String> {
    let method = method(name)?;
    let steps = check_steps(steps_per_orbit.saturating_mul(orbits))?;
    let [mut state, _] = ends(eccentricity, 1.0)?;
    let start = orbit_energy(&state);
    let step = 1.0 / steps_per_orbit as f64;
    let mut scratch = Vec::new();
    let mut out = Vec::with_capacity(3 * (steps + 1));
    out.extend([state[0], state[1], 0.0]);
    for i in 0..steps {
        method.step(sun, i as f64 * step, step, &mut state, &mut scratch);
        out.extend([state[0], state[1], orbit_energy(&state) / start - 1.0]);
    }
    Ok(out)
}

/// A ring of pendulums that start with slightly different angles and speeds, and the area inside.
#[wasm_bindgen]
pub struct PendulumCloud {
    method: Method,
    step: f64,
    /// Angle and speed of each pendulum. The first and the last are neighbors.
    states: Vec<[f64; 2]>,
    scratch: Vec<f64>,
}

#[wasm_bindgen]
impl PendulumCloud {
    /// The ring has its middle at an angle and speed. Times are in units of √(length / gravity).
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, step: f64, angle: f64, speed: f64, radius: f64) -> Result<Self, String> {
        const COUNT: usize = 600;
        let place = |i: usize| {
            let (sin, cos) = (TAU * i as f64 / COUNT as f64).sin_cos();
            [angle + radius * cos, speed + radius * sin]
        };
        Ok(Self {
            method: method(name)?,
            step,
            states: (0..COUNT).map(place).collect(),
            scratch: Vec::new(),
        })
    }

    pub fn advance(&mut self) {
        let pendulum = |_t: f64, s: &[f64], out: &mut [f64]| {
            out[0] = s[1];
            out[1] = -s[0].sin();
        };
        for state in &mut self.states {
            self.method
                .step(pendulum, 0.0, self.step, state, &mut self.scratch);
        }
    }

    /// Angle and speed of each pendulum.
    pub fn states(&self) -> Vec<f64> {
        self.states.concat()
    }

    /// Area inside the ring.
    pub fn area(&self) -> f64 {
        let next = self.states.iter().cycle().skip(1);
        let parts = self.states.iter().zip(next);
        let sum: f64 = parts.map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        0.5 * sum.abs()
    }
}

/// Energy of a pendulum, to draw the paths that it may take.
#[wasm_bindgen(js_name = pendulumSpeed)]
pub fn pendulum_speed(angle: f64, energy: f64) -> f64 {
    (2.0 * (energy + angle.cos())).max(0.0).sqrt()
}

/// One orbit of a comet, with steps that fit to its speed and with equal steps.
#[wasm_bindgen]
pub struct CometOrbit {
    adaptive: Vec<f64>,
    equal: Vec<f64>,
    rejected: usize,
    evaluations: usize,
    start: [f64; 2],
}

#[wasm_bindgen]
impl CometOrbit {
    /// Follows a comet from the far end of its orbit until it is there again. Half of the orbit is
    /// `size` astronomical units long. The equal steps ask for the pull of the sun as often as the
    /// adaptive ones.
    #[wasm_bindgen(constructor)]
    pub fn new(eccentricity: f64, size: f64, tolerance: f64) -> Result<Self, String> {
        if !(1e-13..=1.0).contains(&tolerance) {
            return Err(format!("the tolerance {tolerance} is out of range"));
        }
        let [_, start] = ends(eccentricity, size)?;
        let period = size.powf(1.5);
        let mut solver = DormandPrince::new(0.0, &start, 0.01 * period, tolerance);
        let mut adaptive = vec![0.0, start[0], start[1]];
        while solver.time() < period {
            solver.step(sun, period).map_err(|e| e.to_string())?;
            adaptive.extend([solver.time(), solver.state()[0], solver.state()[1]]);
        }
        let steps = adaptive.len() / 3 - 1;
        let evaluations = 6 * (steps + solver.rejected()) + 1;

        let count = evaluations / Method::RungeKutta4.evaluations();
        let step = period / count as f64;
        let (mut state, mut scratch) = (start, Vec::new());
        let mut equal = vec![0.0, start[0], start[1]];
        for i in 1..=count {
            Method::RungeKutta4.step(sun, 0.0, step, &mut state, &mut scratch);
            equal.extend([i as f64 * step, state[0], state[1]]);
        }
        Ok(Self {
            adaptive,
            equal,
            rejected: solver.rejected(),
            evaluations,
            start: [start[0], start[1]],
        })
    }

    /// Time in years and place after each adaptive step.
    pub fn adaptive(&self) -> Vec<f64> {
        self.adaptive.clone()
    }

    /// Time in years and place after each equal step of the classic Runge-Kutta method.
    pub fn equal(&self) -> Vec<f64> {
        self.equal.clone()
    }

    /// How many steps were too long and had to be done again.
    #[wasm_bindgen(getter)]
    pub fn rejected(&self) -> usize {
        self.rejected
    }

    /// How often each of the two asked for the pull of the sun.
    #[wasm_bindgen(getter)]
    pub fn evaluations(&self) -> usize {
        self.evaluations
    }

    /// How far each of the two is away from the start after a whole orbit.
    pub fn misses(&self) -> Vec<f64> {
        let miss = |path: &[f64]| match path {
            [.., x, y] => (x - self.start[0]).hypot(y - self.start[1]),
            _ => 0.0,
        };
        vec![miss(&self.adaptive), miss(&self.equal)]
    }
}

/// Compares explicit (Euler, RK4) vs implicit (BDF1, Trapezoidal, BDF2) on a stiff test ODE (JSON).
#[wasm_bindgen(js_name = stiffCompareJson)]
#[must_use]
pub fn stiff_compare_json(lambda: f64, dt: f64, steps: usize) -> String {
    use std::fmt::Write as _;
    let cmp = compare_stiff_integrators(lambda, dt, steps);
    let mut out = String::with_capacity(8192);
    let write_arr = |buf: &mut String, xs: &[f64]| {
        buf.push('[');
        for (i, &v) in xs.iter().enumerate() {
            if i > 0 {
                buf.push(',');
            }
            let _ = write!(buf, "{v:.5}");
        }
        buf.push(']');
    };
    let write_trace =
        |buf: &mut String, name: &str, tr: &algorithms::mechanics::integrators::StiffTrace| {
            let _ = write!(buf, ",\"{name}\":{{\"max_err\":");
            if tr.max_error.is_finite() {
                let _ = write!(buf, "{:.6}", tr.max_error);
            } else {
                buf.push_str("null");
            }
            let _ = write!(buf, ",\"exploded\":{},\"values\":", tr.exploded);
            write_arr(buf, &tr.values);
            buf.push('}');
        };
    out.push_str("{\"times\":");
    write_arr(&mut out, &cmp.times);
    out.push_str(",\"exact\":");
    write_arr(&mut out, &cmp.exact);
    write_trace(&mut out, "euler", &cmp.euler);
    write_trace(&mut out, "rk4", &cmp.rk4);
    write_trace(&mut out, "bdf1", &cmp.bdf1);
    write_trace(&mut out, "trap", &cmp.trapezoidal);
    write_trace(&mut out, "bdf2", &cmp.bdf2);
    out.push('}');
    out
}
