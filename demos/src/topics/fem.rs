//! Bindings of `algorithms::mechanics::fem`: a rubber bar for the page about finite elements.

use algorithms::mechanics::fem::{Bar, FemError, Grip, Material};
use wasm_bindgen::prelude::*;

/// Length and height of the bar in meters.
const SIZE: [f64; 2] = [0.2, 0.04];

/// A bar that is held at its left end, with a force on its right end.
#[wasm_bindgen]
pub struct FemBar {
    bar: Bar,
    /// Young's modulus and Poisson's ratio that the bar is going to.
    goal: [f64; 2],
}

fn text(error: FemError) -> String {
    error.to_string()
}

#[wasm_bindgen]
impl FemBar {
    /// Cuts the bar into `rows` rows of squares, and each square into two triangles.
    #[wasm_bindgen(constructor)]
    pub fn new(rows: usize, young: f64, poisson: f64) -> Result<FemBar, String> {
        let rubber = Material {
            young,
            poisson,
            density: 1100.0,
            thickness: 0.02,
        };
        let bar = Bar::new(SIZE, rows, rubber).map_err(text)?;
        Ok(Self {
            bar,
            goal: [young, poisson],
        })
    }

    /// The bar gets there during the next calls of `advance`.
    #[wasm_bindgen(js_name = setStiffness)]
    pub fn set_stiffness(&mut self, young: f64, poisson: f64) -> Result<(), String> {
        // No time passes, so this only checks the numbers.
        self.bar
            .stiffen_towards(young, poisson, 0.0)
            .map_err(text)?;
        self.goal = [young, poisson];
        Ok(())
    }

    /// Moves the bar by `time` in `steps` steps, while a hand pulls with a force. Returns the
    /// rounds of Newton's method.
    pub fn advance(&mut self, x: f64, y: f64, time: f64, steps: usize) -> Result<usize, String> {
        self.run(time, steps, |bar, time| {
            bar.pull_towards([x, y], time);
            Ok(())
        })
    }

    /// The same, while a hand holds the end and goes to a place. It pulls with `stiffness` newtons
    /// per meter, and with `strongest` newtons at most.
    pub fn drag(
        &mut self,
        x: f64,
        y: f64,
        stiffness: f64,
        strongest: f64,
        time: f64,
        steps: usize,
    ) -> Result<usize, String> {
        let grip = Grip {
            stiffness,
            strongest,
        };
        self.run(time, steps, |bar, time| {
            bar.hold_towards([x, y], grip, time)
        })
    }

    /// Lets go of the bar.
    pub fn release(&mut self) {
        self.bar.pull([0.0; 2]);
    }

    /// Goes straight to the place of rest under a force. Returns the rounds of Newton's method.
    pub fn settle(&mut self, x: f64, y: f64) -> Result<usize, String> {
        self.bar.pull([x, y]);
        let [young, poisson] = self.goal;
        self.bar.solid.set_stiffness(young, poisson).map_err(text)?;
        self.bar.solid.settle().map_err(text)
    }

    /// Force of the hand now.
    pub fn force(&self) -> Vec<f64> {
        self.bar.force().to_vec()
    }

    /// Middle of the end.
    pub fn tip(&self) -> Vec<f64> {
        self.bar.tip().to_vec()
    }

    /// Two numbers for each point.
    pub fn points(&self) -> Vec<f64> {
        self.bar.solid.places().as_flattened().to_vec()
    }

    /// Three points for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        let corners = self.bar.solid.triangles().flatten();
        corners.map(|i| i as u32).collect()
    }

    /// Two numbers for each triangle: the stress along the bar, and after von Mises.
    pub fn stresses(&self) -> Vec<f64> {
        let solid = &self.bar.solid;
        let states = (0..solid.triangles().len()).map(|t| solid.state(t));
        states.flat_map(|s| [s.stress[0], s.von_mises()]).collect()
    }

    /// All about one triangle: F row by row, the strains and the stresses xx, yy and xy, the stress
    /// after von Mises, twice a stretch with its direction, and the forces on the corners.
    pub fn triangle(&self, index: usize) -> Result<Vec<f64>, String> {
        let solid = &self.bar.solid;
        if index >= solid.triangles().len() {
            return Err(format!("triangle {index} does not exist"));
        }
        let state = solid.state(index);
        let mut out = state.gradient.concat();
        out.extend(state.strain);
        out.extend(state.stress);
        out.push(state.von_mises());
        for (stretch, [x, y]) in state.stretches() {
            out.extend([stretch, x, y]);
        }
        out.extend(solid.corner_forces(index).as_flattened());
        Ok(out)
    }

    /// How far beam theory moves the axis for a force across the bar, at `count` + 1 places from
    /// the wall to the end.
    pub fn theory(&self, force: f64, count: usize) -> Vec<f64> {
        let count = count.clamp(1, 1000);
        let place = |i: usize| SIZE[0] * i as f64 / count as f64;
        (0..=count)
            .map(|i| self.bar.theory(force, place(i)))
            .collect()
    }
}

impl FemBar {
    /// Moves the bar in steps, and lets the hand act before each one.
    fn run(
        &mut self,
        time: f64,
        steps: usize,
        mut hand: impl FnMut(&mut Bar, f64) -> Result<(), FemError>,
    ) -> Result<usize, String> {
        let time = time / steps.max(1) as f64;
        let mut rounds = 0;
        for _ in 0..steps.max(1) {
            hand(&mut self.bar, time).map_err(text)?;
            let [young, poisson] = self.goal;
            self.bar
                .stiffen_towards(young, poisson, time)
                .map_err(text)?;
            rounds += self.bar.solid.step(time).map_err(text)?;
        }
        Ok(rounds)
    }
}
