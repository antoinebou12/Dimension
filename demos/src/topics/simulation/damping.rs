//! A sheet of jelly that flies, turns and wobbles, with different ways to calm it.

use super::check;
use algorithms::simulation::damping::{Link, Motion, NeighborDamper, drag};
use algorithms::simulation::springs::{Method, SpringNet};
use std::f64::consts::PI;
use wasm_bindgen::prelude::*;

const COLUMNS: usize = 24;
const ROWS: usize = 8;
/// Distance of the masses in meters, and the mass of each one in kilograms.
const SPACING: f64 = 0.04;
const MASS: f64 = 0.01;
/// Pictures in a second, and steps for each of them.
const PICTURES: f64 = 60.0;
const STEPS: usize = 8;
/// Longer films would only fill the memory.
const LONGEST: usize = 1200;

#[derive(Clone, Copy)]
enum Damping {
    Nothing,
    Drag,
    Neighbors,
    Lengths,
}

/// One copy of the sheet. It computes its pictures when somebody asks for them, and keeps them.
#[wasm_bindgen]
pub struct DampingFilm {
    net: SpringNet,
    damping: Damping,
    damper: NeighborDamper,
    rate: f64,
    /// The places at rest, seen from the center.
    rest: Vec<[f64; 3]>,
    /// How the film starts, and the energy that its wobble has then.
    first: Motion,
    energy: f64,
    places: Vec<f32>,
    numbers: Vec<f64>,
}

#[wasm_bindgen]
impl DampingFilm {
    /// `kind` is `none`, `drag`, `neighbors` or `lengths`. The sheet starts with the velocity `flight`
    /// to the right and turns with `spin` radians per second. A ripple of `waves` half waves runs along
    /// it, with the velocity `size` up and down.
    ///
    /// The drag follows from `strength`, so that both calm the wobble equally fast at first.
    #[wasm_bindgen(constructor)]
    pub fn new(
        kind: &str,
        stiffness: f64,
        strength: f64,
        waves: usize,
        size: f64,
        flight: f64,
        spin: f64,
    ) -> Result<DampingFilm, String> {
        let damping = match kind {
            "none" => Damping::Nothing,
            "drag" => Damping::Drag,
            "neighbors" => Damping::Neighbors,
            "lengths" => Damping::Lengths,
            _ => return Err(format!("unknown damping {kind}")),
        };
        check("the stiffness", stiffness, 1.0..=200.0)?;
        check("the strength", strength, 0.0..=0.2)?;
        check("the number of half waves", waves as f64, 1.0..=12.0)?;
        check("the speed of the ripple", size, 0.0..=1.5)?;
        check("the speed of the flight", flight, 0.0..=2.0)?;
        check("the spin", spin, 0.0..=4.0)?;
        let mut net = SpringNet::grid(COLUMNS, ROWS, SPACING, MASS, stiffness, 0.0);
        net.gravity = [0.0; 3];
        let center = Motion::of(&net.positions, &net.velocities, &net.inverse_masses).center;
        for x in &mut net.positions {
            *x = [x[0] - center[0], x[1] - center[1], 0.0];
        }
        for (i, (x, v)) in net.positions.iter().zip(&mut net.velocities).enumerate() {
            let along = ((i % COLUMNS) as f64 + 0.5) / COLUMNS as f64;
            let ripple = size * (PI * waves as f64 * along).cos();
            *v = [flight - spin * x[1], spin * x[0] + ripple, 0.0];
        }
        let damper = NeighborDamper::along_springs(&net, strength);
        let first = Motion::of(&net.positions, &net.velocities, &net.inverse_masses);
        let mut film = Self {
            rest: net.positions.clone(),
            damping,
            rate: damper.matching_drag(&net.velocities, &first),
            energy: first.wobble,
            damper,
            first,
            places: Vec::new(),
            numbers: Vec::new(),
            net,
        };
        film.keep();
        Ok(film)
    }

    /// Masses in a row of the sheet.
    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> usize {
        COLUMNS
    }

    /// The part of the speed that the drag takes away in each second.
    #[wasm_bindgen(getter)]
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Two numbers for each mass in one picture.
    pub fn places(&mut self, picture: usize) -> Vec<f32> {
        let picture = self.compute(picture);
        let size = 2 * COLUMNS * ROWS;
        self.places[picture * size..][..size].to_vec()
    }

    /// Six numbers for each picture up to this one, or more if they exist already: where the center is
    /// and how fast it flies, the kinetic energy of the wobble, this energy together with the one in
    /// the springs, the spin, and the angle. Energies and spin are parts of what they were at first.
    pub fn numbers(&mut self, picture: usize) -> Vec<f64> {
        self.compute(picture);
        self.numbers.clone()
    }
}

impl DampingFilm {
    /// Goes on until a picture exists, and returns its number.
    fn compute(&mut self, picture: usize) -> usize {
        let picture = picture.min(LONGEST);
        let step = 1.0 / (PICTURES * STEPS as f64);
        while self.numbers.len() <= 6 * picture {
            for _ in 0..STEPS {
                let net = &mut self.net;
                let (x, v, w) = (&net.positions, &mut net.velocities, &net.inverse_masses);
                match self.damping {
                    Damping::Nothing => {}
                    Damping::Drag => drag(v, self.rate, step),
                    Damping::Neighbors => self.damper.even_out(v, w, step),
                    Damping::Lengths => self.damper.even_out_lengths(x, v, w, step),
                }
                net.step(Method::SymplecticEuler, step);
            }
            self.keep();
        }
        picture
    }

    /// Saves the current picture.
    fn keep(&mut self) {
        let net = &self.net;
        let now = Motion::of(&net.positions, &net.velocities, &net.inverse_masses);
        let flight = 0.5 * now.mass * now.velocity.iter().map(|v| v * v).sum::<f64>();
        let part = |now: f64, first: f64| if first > 0.0 { now / first } else { 0.0 };
        // The turn that brings the sheet at rest as close as possible to this one.
        let (mut sine, mut cosine) = (0.0, 0.0);
        for (r, x) in self.rest.iter().zip(&net.positions) {
            let d = [x[0] - now.center[0], x[1] - now.center[1]];
            sine += r[0] * d[1] - r[1] * d[0];
            cosine += r[0] * d[0] + r[1] * d[1];
        }
        self.numbers.extend([
            now.center[0],
            now.velocity[0],
            part(now.wobble, self.first.wobble),
            part(net.energy() - flight, self.energy),
            part(now.spin[2], self.first.spin[2].max(0.0)),
            sine.atan2(cosine),
        ]);
        let flat = net
            .positions
            .iter()
            .flat_map(|x| [x[0] as f32, x[1] as f32]);
        self.places.extend(flat);
    }
}

/// The velocities of a row of equal masses before and after each of `steps` passes, one row after the
/// other. `part` is the time step as a part of the limit.
#[wasm_bindgen(js_name = neighborPasses)]
pub fn neighbor_passes(start: &[f64], part: f64, steps: usize) -> Result<Vec<f64>, String> {
    check("the number of masses", start.len() as f64, 2.0..=100.0)?;
    check("the time step", part, 0.0..=2.0)?;
    let link = |i| Link {
        ends: [i, i + 1],
        strength: 1.0,
    };
    let mut damper = NeighborDamper::new((0..start.len() - 1).map(link).collect());
    let inverse_masses = vec![1.0; start.len()];
    let step = part * damper.step_limit(&inverse_masses);
    let mut velocities: Vec<_> = start.iter().map(|v| [0.0, *v, 0.0]).collect();
    let mut rows = start.to_vec();
    for _ in 0..steps.min(200) {
        damper.even_out(&mut velocities, &inverse_masses, step);
        rows.extend(velocities.iter().map(|v| v[1]));
    }
    Ok(rows)
}
