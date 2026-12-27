//! Masses on springs, with four ways to move them.

use super::{check, check_index};
use algorithms::simulation::springs::{Method, Oscillator, SpringNet};
use wasm_bindgen::prelude::*;

fn method(name: &str) -> Result<Method, String> {
    Ok(match name {
        "explicit" => Method::ExplicitEuler,
        "symplectic" => Method::SymplecticEuler,
        "implicit" => Method::ImplicitEuler,
        "xpbd" => Method::Xpbd,
        _ => return Err(format!("unknown method {name}")),
    })
}

fn oscillator(mass: f64, stiffness: f64, damping: f64) -> Result<Oscillator, String> {
    Ok(Oscillator {
        mass: check("the mass", mass, 1e-3..=1e6)?,
        stiffness: check("the stiffness", stiffness, 1e-3..=1e9)?,
        damping: check("the damping", damping, 0.0..=1e6)?,
    })
}

/// The place of a mass on a spring after each of `steps` time steps. It starts at 1, at rest.
#[wasm_bindgen(js_name = springTrace)]
pub fn spring_trace(
    name: &str,
    mass: f64,
    stiffness: f64,
    damping: f64,
    step: f64,
    steps: usize,
) -> Result<Vec<f64>, String> {
    let spring = oscillator(mass, stiffness, damping)?;
    let method = method(name)?;
    check("the time step", step, 1e-6..=10.0)?;
    let (mut place, mut speed) = (1.0, 0.0);
    let mut trace = vec![place];
    for _ in 0..steps.min(1_000_000) {
        (place, speed) = spring.step(method, place, speed, step);
        trace.push(place);
    }
    Ok(trace)
}

/// The exact places of the same mass at `count` + 1 times that are `step` apart.
#[wasm_bindgen(js_name = springExact)]
pub fn spring_exact(
    mass: f64,
    stiffness: f64,
    damping: f64,
    step: f64,
    count: usize,
) -> Result<Vec<f64>, String> {
    let spring = oscillator(mass, stiffness, damping)?;
    let times = (0..=count.min(1_000_000)).map(|i| i as f64 * step);
    Ok(times.map(|time| spring.exact(1.0, 0.0, time).0).collect())
}

/// The largest time step that does not explode. It is infinite for methods without a limit.
#[wasm_bindgen(js_name = springStepLimit)]
pub fn spring_step_limit(
    name: &str,
    mass: f64,
    stiffness: f64,
    damping: f64,
) -> Result<f64, String> {
    Ok(oscillator(mass, stiffness, damping)?.step_limit(method(name)?))
}

/// A net of springs that the pointer can pull.
#[wasm_bindgen]
pub struct SpringLab {
    net: SpringNet,
    /// The mass in the hand, where it should go, and its inverse mass.
    held: Option<(usize, [f64; 3], f64)>,
}

#[wasm_bindgen]
impl SpringLab {
    /// A net with `columns` × `rows` masses, or a block with several `layers` of them.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        layers: usize,
        spacing: f64,
        mass: f64,
        stiffness: f64,
        damping: f64,
    ) -> Result<SpringLab, String> {
        check("the number of columns", columns as f64, 2.0..=200.0)?;
        check("the number of rows", rows as f64, 1.0..=200.0)?;
        check("the number of layers", layers as f64, 1.0..=20.0)?;
        check("the spacing", spacing, 1e-3..=100.0)?;
        let Oscillator {
            mass,
            stiffness,
            damping,
        } = oscillator(mass, stiffness, damping)?;
        let net = SpringNet::block([columns, rows, layers], spacing, mass, stiffness, damping);
        Ok(Self { net, held: None })
    }

    /// Holds a mass where it is.
    pub fn pin(&mut self, index: usize) -> Result<(), String> {
        self.net
            .pin(check_index("mass", index, self.net.positions.len())?);
        Ok(())
    }

    /// Puts a floor at a height. `friction` tells how well it holds the masses.
    #[wasm_bindgen(js_name = setFloor)]
    pub fn set_floor(&mut self, height: f64, friction: f64) {
        self.net.floor = Some(height);
        self.net.friction = friction.clamp(0.0, 10.0);
    }

    /// Moves the middle of the masses to a height above (0, 0), and turns them around the X axis
    /// and then around the Z axis. The angles are in radians.
    pub fn place(&mut self, height: f64, around_x: f64, around_z: f64) {
        let places = &mut self.net.positions;
        let count = places.len() as f64;
        let middle = [0, 1, 2].map(|k| places.iter().map(|x| x[k]).sum::<f64>() / count);
        let ((sx, cx), (sz, cz)) = (around_x.sin_cos(), around_z.sin_cos());
        for x in places {
            let [a, b, c] = [0, 1, 2].map(|k| x[k] - middle[k]);
            let (b, c) = (cx * b - sx * c, sx * b + cx * c);
            *x = [cz * a - sz * b, height + sz * a + cz * b, c];
        }
    }

    /// Takes a mass in the hand, which goes to (x, y, z).
    pub fn grab(&mut self, index: usize, x: f64, y: f64, z: f64) -> Result<(), String> {
        check_index("mass", index, self.net.positions.len())?;
        if self.held.is_none_or(|(held, ..)| held != index) {
            self.release();
            self.held = Some((index, [x, y, z], self.net.inverse_masses[index]));
            self.net.pin(index);
        }
        if let Some((_, target, _)) = &mut self.held {
            *target = [x, y, z];
        }
        Ok(())
    }

    /// Lets go of the mass in the hand.
    pub fn release(&mut self) {
        if let Some((index, _, inverse_mass)) = self.held.take() {
            self.net.inverse_masses[index] = inverse_mass;
        }
    }

    /// Moves the net by `time` in `steps` equal steps. Returns how many times it went over all
    /// springs.
    pub fn step(&mut self, name: &str, time: f64, steps: usize) -> Result<usize, String> {
        let method = method(name)?;
        let steps = steps.clamp(1, 10_000);
        let mut passes = 0;
        for i in 0..steps {
            if let Some((index, target, _)) = self.held {
                // The hand moves evenly, so that the springs do not feel a jump.
                let place = &mut self.net.positions[index];
                let part = 1.0 / (steps - i) as f64;
                for (x, to) in place.iter_mut().zip(target) {
                    *x += part * (to - *x);
                }
            }
            passes += self.net.step(method, time / steps as f64);
        }
        Ok(passes)
    }

    /// Whether the numbers became so large that the picture makes no sense anymore.
    #[wasm_bindgen(getter)]
    pub fn exploded(&self) -> bool {
        let sane = |x: &[f64; 3]| x.iter().all(|x| x.abs() < 1e3);
        !self.net.positions.iter().all(sane)
    }

    /// Three numbers for each mass.
    pub fn positions(&self) -> Vec<f64> {
        self.net.positions.iter().flatten().copied().collect()
    }

    /// Two masses for each spring.
    pub fn springs(&self) -> Vec<u32> {
        let ends = self.net.springs.iter().flat_map(|s| s.ends);
        ends.map(|i| i as u32).collect()
    }

    /// How much longer each spring is than at rest, as a part of its length.
    pub fn stretch(&self) -> Vec<f64> {
        let x = &self.net.positions;
        let part = |s: &algorithms::simulation::springs::Spring| {
            let [a, b] = s.ends.map(|i| x[i]);
            let way = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            way.iter().map(|d| d * d).sum::<f64>().sqrt() / s.rest - 1.0
        };
        self.net.springs.iter().map(part).collect()
    }

    /// The largest time step for symplectic Euler.
    #[wasm_bindgen(js_name = stepLimit)]
    pub fn step_limit(&self) -> f64 {
        self.net.step_limit()
    }

    /// Energy of the motion, the height and the springs.
    pub fn energy(&self) -> f64 {
        self.net.energy()
    }
}
