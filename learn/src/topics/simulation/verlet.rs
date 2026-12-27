//! Cloth that hangs, moved by Verlet integration.

use super::{check, check_index};
use algorithms::simulation::verlet::{Softness, VerletCloth};
use wasm_bindgen::prelude::*;

/// `factor` for corrections by a part of the error, and `compliance` for XPBD.
fn softness(kind: &str, value: f32) -> Result<Softness, String> {
    match kind {
        "factor" => Ok(Softness::Factor(value.clamp(0.0, 1.0))),
        "compliance" => Ok(Softness::Compliance(value.max(0.0))),
        _ => Err(format!("unknown kind of softness: {kind}")),
    }
}

/// A strip that hangs from its first row.
#[wasm_bindgen]
pub struct StripLab {
    strip: VerletCloth,
    columns: usize,
    length: f32,
}

#[wasm_bindgen]
impl StripLab {
    /// A strip of `columns` × `rows` particles with the given mass each, in kilograms.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, spacing: f32, mass: f32) -> Result<StripLab, String> {
        check("the number of columns", columns as f64, 1.0..=100.0)?;
        check("the number of rows", rows as f64, 2.0..=100.0)?;
        check("the spacing", f64::from(spacing), 1e-3..=10.0)?;
        check("the mass", f64::from(mass), 1e-6..=1e3)?;
        Ok(Self {
            strip: VerletCloth::strip(columns, rows, spacing, mass),
            columns,
            length: spacing * (rows - 1) as f32,
        })
    }

    /// Sets how the links give way: `factor` or `compliance`, and its value.
    #[wasm_bindgen(js_name = setSoftness)]
    pub fn set_softness(&mut self, kind: &str, value: f32) -> Result<(), String> {
        self.strip.softness = softness(kind, value)?;
        Ok(())
    }

    /// Sets how much of the motion is left after a step.
    #[wasm_bindgen(js_name = setKeep)]
    pub fn set_keep(&mut self, keep: f32) {
        self.strip.keep = keep.clamp(0.0, 1.0);
    }

    /// Moves the strip by a number of steps with the same number of rounds each.
    pub fn step(&mut self, time: f32, steps: usize, rounds: usize) {
        for _ in 0..steps {
            self.strip.step(time, rounds);
        }
    }

    /// Three numbers for each particle.
    pub fn positions(&self) -> Vec<f32> {
        self.strip.positions.as_flattened().to_vec()
    }

    /// How much longer the strip is than it was new, as a part of its length.
    pub fn stretch(&self) -> f32 {
        let x = &self.strip.positions;
        let (first, last) = (&x[..self.columns], &x[x.len() - self.columns..]);
        let sum: f32 = first.iter().zip(last).map(|(a, b)| a[1] - b[1]).sum();
        sum / self.columns as f32 / self.length - 1.0
    }
}

/// A flat curtain that the pointer can pull and cut.
#[wasm_bindgen]
pub struct CurtainLab {
    curtain: VerletCloth,
    /// The particle in the hand, and where it goes.
    held: Option<(usize, [f32; 3])>,
}

#[wasm_bindgen]
impl CurtainLab {
    /// A curtain that hangs from every fourth particle of its first row.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, spacing: f32) -> Result<CurtainLab, String> {
        check("the number of columns", columns as f64, 2.0..=200.0)?;
        check("the number of rows", rows as f64, 2.0..=200.0)?;
        check("the spacing", f64::from(spacing), 1e-3..=10.0)?;
        let mut curtain = VerletCloth::strip(columns, rows, spacing, 0.001);
        curtain.fixed = (0..columns).step_by(4).collect();
        curtain.keep = 0.995;
        Ok(Self {
            curtain,
            held: None,
        })
    }

    /// Takes a particle in the hand, which goes to (x, y).
    pub fn grab(&mut self, index: usize, x: f32, y: f32) -> Result<(), String> {
        let index = check_index("particle", index, self.curtain.positions.len())?;
        self.held = Some((index, [x, y, 0.0]));
        Ok(())
    }

    /// Lets go of the particle in the hand.
    pub fn release(&mut self) {
        self.held = None;
    }

    /// Cuts the threads between two points. Returns how many.
    pub fn cut(&mut self, ax: f32, ay: f32, bx: f32, by: f32) -> usize {
        self.curtain.cut([ax, ay], [bx, by])
    }

    /// Moves the curtain by a number of steps. Threads break at `limit` times their length.
    pub fn step(&mut self, time: f32, steps: usize, rounds: usize, limit: f32) {
        for i in 0..steps {
            if let Some((index, target)) = self.held {
                self.curtain.fixed.push(index);
                // The hand moves evenly, so that it does not tear the threads with a jump.
                let part = 1.0 / (steps - i) as f32;
                for (x, to) in self.curtain.positions[index].iter_mut().zip(target) {
                    *x += part * (to - *x);
                }
            }
            self.curtain.step(time, rounds);
            if self.held.is_some() {
                self.curtain.fixed.pop();
            }
            self.curtain.snap(limit);
        }
    }

    /// Three numbers for each particle.
    pub fn positions(&self) -> Vec<f32> {
        self.curtain.positions.as_flattened().to_vec()
    }

    /// Two particles for each thread that is left.
    pub fn threads(&self) -> Vec<u32> {
        self.curtain.links.iter().flat_map(|l| l.ends).collect()
    }
}
