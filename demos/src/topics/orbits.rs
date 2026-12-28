//! Bindings of `algorithms::mechanics::orbits`.

use algorithms::mechanics::orbits::{self, Body, Orbit, SUN, Transfer};
use wasm_bindgen::prelude::*;

/// A planet around the sun, in astronomical units and years.
#[wasm_bindgen]
pub struct OrbitLab {
    orbit: Orbit,
}

#[wasm_bindgen]
impl OrbitLab {
    /// A planet at `x`, `y` with a velocity.
    #[wasm_bindgen(constructor)]
    pub fn new(x: f64, y: f64, vx: f64, vy: f64) -> Result<Self, String> {
        let numbers = [x, y, vx, vy];
        if !numbers.iter().all(|v| v.is_finite()) || x.hypot(y) < 1e-3 {
            return Err("the planet needs a place outside of the sun".into());
        }
        let orbit = Orbit {
            pull: SUN,
            place: [x, y],
            velocity: [vx, vy],
        };
        Ok(Self { orbit })
    }

    /// Length of the eccentricity.
    #[wasm_bindgen(getter)]
    pub fn stretch(&self) -> f64 {
        let [x, y] = self.orbit.stretch();
        x.hypot(y)
    }

    /// Smallest distance from the sun.
    #[wasm_bindgen(getter)]
    pub fn closest(&self) -> f64 {
        self.orbit.ends()[0]
    }

    /// Largest distance from the sun, or infinity.
    #[wasm_bindgen(getter)]
    pub fn farthest(&self) -> f64 {
        self.orbit.ends()[1]
    }

    /// Years for one round, or infinity.
    #[wasm_bindgen(getter)]
    pub fn period(&self) -> f64 {
        self.orbit.period()
    }

    /// Place and velocity after some years.
    pub fn after(&self, years: f64) -> Vec<f64> {
        let now = self.orbit.after(years);
        [now.place, now.velocity].concat()
    }

    /// `x` and `y` at `count` equal steps of time between two times, with both ends.
    pub fn way(&self, from: f64, to: f64, count: usize) -> Vec<f64> {
        let count = count.clamp(1, 5000);
        let step = (to - from) / count as f64;
        (0..=count)
            .flat_map(|i| self.orbit.after(from + step * i as f64).place)
            .collect()
    }

    /// Area between the sun and the way of the planet, added up from many thin triangles.
    pub fn area(&self, from: f64, to: f64) -> f64 {
        let way = self.way(from, to, 400);
        let sum: f64 = way
            .windows(4)
            .step_by(2)
            .map(|p| p[0] * p[3] - p[1] * p[2])
            .sum();
        0.5 * sum.abs()
    }
}

/// Hohmann's way between two circles around the sun: change of the speed at the start and at the
/// goal, years in between, angle by which the goal has to be ahead, and years until the next chance.
#[wasm_bindgen(js_name = orbitTransfer)]
pub fn orbit_transfer(from: f64, to: f64) -> Vec<f64> {
    let way = Transfer::new(SUN, from, to);
    vec![way.first, way.second, way.time, way.lead, way.wait]
}

/// Places of three bodies: `x` and `y` of each one, for the start and `frames` more times. `name` is
/// `eight` or `triangle`. The first body starts `nudge` farther to the right.
#[wasm_bindgen(js_name = threeBodies)]
pub fn three_bodies(name: &str, nudge: f64, time: f64, frames: usize) -> Result<Vec<f64>, String> {
    let mut bodies: [Body; 3] = match name {
        "eight" => orbits::figure_eight(),
        "triangle" => orbits::triangle(),
        _ => return Err(format!("no start is called {name}")),
    };
    if !(0.0..=1.0).contains(&nudge) || !(0.0..=200.0).contains(&time) || frames > 10_000 {
        return Err("a number is out of range".into());
    }
    bodies[0].place[0] += nudge;
    let all = orbits::track(&bodies, time, frames, 1e-12).map_err(|e| e.to_string())?;
    Ok(all.iter().flatten().flat_map(|body| body.place).collect())
}
