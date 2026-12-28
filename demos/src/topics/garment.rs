//! Bindings of `algorithms::simulation::garment` for the page about sewn clothes.

use algorithms::simulation::garment::{Fabric, Garment, Solver, form::Form, pattern::Pattern};
use wasm_bindgen::prelude::*;

fn between(name: &str, value: f64, low: f64, high: f64) -> Result<f64, String> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "the {name} must be from {low} to {high}, but it is {value}"
        ))
    }
}

fn cotton(shear: f64) -> Result<Fabric, String> {
    Ok(Fabric {
        shear: between("shear stiffness", shear, 1.0, 1000.0)? as f32,
        ..Fabric::COTTON
    })
}

/// A garment around a dress form.
#[wasm_bindgen]
pub struct GarmentLab {
    garment: Garment,
    pattern: Pattern,
}

#[wasm_bindgen]
impl GarmentLab {
    /// `kind` is "skirt" or "dress". The five `sizes` are the length around the waist, the length
    /// below it, the flare from 0 to 1, the angle between the warp and the long direction of the
    /// pieces in radians, and the shear stiffness.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: &str, sizes: &[f64], particles: usize) -> Result<GarmentLab, String> {
        let &[waist, length, flare, grain, shear] = sizes else {
            return Err(format!("five sizes are needed, not {}", sizes.len()));
        };
        let waist = between("waist", waist, 0.5, 1.5)?;
        let length = between("length", length, 0.2, 1.0)?;
        let flare = between("flare", flare, 0.0, 1.0)?;
        if !(50..=5000).contains(&particles) || !grain.is_finite() {
            return Err("this pattern is not possible".into());
        }
        let pattern = match kind {
            "skirt" => Pattern::skirt(waist, length, flare, particles),
            "dress" => Pattern::dress(waist, length, flare, particles),
            _ => return Err(format!("there is no pattern {kind}")),
        };
        let mut garment = Garment::new(&pattern, cotton(shear)?, grain as f32);
        garment.form = Some(Form::default());
        Ok(Self { garment, pattern })
    }

    /// Starts to pull the threads of the seams.
    pub fn sew(&mut self) {
        self.garment.sew();
    }

    #[wasm_bindgen(getter)]
    pub fn sewn(&self) -> bool {
        self.garment.is_sewn()
    }

    /// The longest thread that still waits, in meters.
    #[wasm_bindgen(getter, js_name = openSeam)]
    pub fn open_seam(&self) -> f32 {
        self.garment.open_seam()
    }

    /// Moves everything by 1/60 s.
    pub fn step(&mut self) {
        self.garment.step();
    }

    /// How often a step corrects the places, and rounds of conjugate gradients for each time.
    #[wasm_bindgen(js_name = setWork)]
    pub fn set_work(&mut self, rounds: usize, inner: usize) {
        self.garment.rounds = rounds.clamp(1, 100);
        self.garment.inner_rounds = inner.clamp(1, 1000);
    }

    /// Turns the dress form to an angle in radians.
    #[wasm_bindgen(js_name = turnForm)]
    pub fn turn_form(&mut self, angle: f64) {
        if let Some(form) = &mut self.garment.form
            && angle.is_finite()
        {
            form.angle = angle as f32;
        }
    }

    pub fn grab(&mut self, particle: usize, x: f32, y: f32, z: f32) {
        let target = [x, y, z];
        if particle < self.garment.positions.len() && target.iter().all(|v| v.is_finite()) {
            self.garment.hand = Some((particle, target.map(|v| v.clamp(-3.0, 3.0))));
        }
    }

    pub fn release(&mut self) {
        self.garment.hand = None;
    }

    pub fn positions(&self) -> Vec<f32> {
        self.garment.positions.concat()
    }

    pub fn triangles(&self) -> Vec<u32> {
        self.pattern.triangles.concat()
    }

    /// The place of each particle in the flat pieces.
    pub fn flat(&self) -> Vec<f32> {
        self.pattern.flat.concat()
    }

    /// The particles along the hem.
    pub fn hem(&self) -> Vec<u32> {
        self.pattern.hem()
    }

    /// Number of the first particle of each piece.
    pub fn pieces(&self) -> Vec<u32> {
        self.pattern.pieces.clone()
    }

    /// Particles along the outline of a piece.
    pub fn outline(&self, piece: usize) -> Vec<u32> {
        self.pattern
            .outlines
            .get(piece)
            .cloned()
            .unwrap_or_default()
    }

    /// Both ends of each thread of a seam.
    pub fn seams(&self) -> Vec<u32> {
        let seams = self.pattern.threads.iter().filter(|t| t.is_seam);
        seams.flat_map(|t| t.ends).collect()
    }

    /// Average stretch along the warp and the weft, and average turn between them in radians.
    pub fn strain(&self) -> Vec<f32> {
        self.garment.strain().to_vec()
    }

    /// Solves one system with three solvers: relaxation, conjugate gradients without and with blocks.
    #[wasm_bindgen(js_name = compareSolvers)]
    pub fn compare_solvers(&self, rounds: usize) -> GarmentErrors {
        let solvers = [Solver::OneByOne, Solver::Plain, Solver::Blocks];
        GarmentErrors {
            errors: self.garment.compare(&solvers, rounds.min(500)),
        }
    }

    /// Number of entries in the matrix that are not zero.
    #[wasm_bindgen(getter)]
    pub fn entries(&self) -> usize {
        self.garment.entries()
    }

    /// Makes the matrix again, to see how long this takes.
    #[wasm_bindgen(js_name = rebuildMatrix)]
    pub fn rebuild_matrix(&mut self) {
        self.garment.rebuild_matrix();
    }

    /// Lower and upper end of the dress form in meters.
    #[wasm_bindgen(js_name = formEnds)]
    pub fn form_ends() -> Vec<f32> {
        Form::ENDS.to_vec()
    }

    /// Half of the straight part and radius of the round part of the form at a height.
    #[wasm_bindgen(js_name = formOutline)]
    pub fn form_outline(height: f32) -> Vec<f32> {
        Form::outline(height)[0].to_vec()
    }
}

/// How far each particle was from its right place, for each solver and each round.
#[wasm_bindgen]
pub struct GarmentErrors {
    errors: Vec<Vec<Vec<f32>>>,
}

#[wasm_bindgen]
impl GarmentErrors {
    /// Number of rounds that were stored, with the start.
    pub fn rounds(&self, solver: usize) -> usize {
        self.errors.get(solver).map_or(0, Vec::len)
    }

    /// Distance of each particle to its right place, in meters.
    pub fn places(&self, solver: usize, round: usize) -> Vec<f32> {
        let all = self.errors.get(solver);
        let one = all.and_then(|e| e.get(round.min(e.len().saturating_sub(1))));
        one.cloned().unwrap_or_default()
    }

    /// The average distance after each round, in meters.
    pub fn averages(&self, solver: usize) -> Vec<f32> {
        let mean = |e: &Vec<f32>| e.iter().sum::<f32>() / e.len().max(1) as f32;
        let all = self.errors.get(solver);
        all.map_or(Vec::new(), |e| e.iter().map(mean).collect())
    }
}

/// Size of the strip in meters.
const WIDTH: f64 = 0.06;
const LENGTH: f64 = 0.24;

/// A strip of cloth that is pulled at both ends.
#[wasm_bindgen]
pub struct GarmentStrip {
    garment: Garment,
    pattern: Pattern,
    fabric: Fabric,
    ends: [Vec<usize>; 2],
    grain: f32,
}

#[wasm_bindgen]
impl GarmentStrip {
    /// `grain` is the angle between the warp and the long side in radians.
    #[wasm_bindgen(constructor)]
    pub fn new(grain: f64, shear: f64, particles: usize) -> Result<GarmentStrip, String> {
        if !(20..=2000).contains(&particles) || !grain.is_finite() {
            return Err("this strip is not possible".into());
        }
        let fabric = cotton(shear)?;
        let pattern = Pattern::strip(WIDTH, LENGTH, particles);
        let mut garment = Garment::new(&pattern, fabric, grain as f32);
        garment.gravity = false;
        let end = |y: f64| -> Vec<usize> {
            let at = |p: &[f32; 2]| (f64::from(p[1]) - y).abs() < 1e-6;
            let all = pattern.flat.iter().enumerate();
            all.filter(|(_, p)| at(p)).map(|(i, _)| i).collect()
        };
        let ends = [end(0.0), end(LENGTH)];
        for &i in ends.iter().flatten() {
            garment.pinned[i] = true;
        }
        Ok(Self {
            garment,
            pattern,
            fabric,
            ends,
            grain: grain as f32,
        })
    }

    /// Pulls the ends apart until the strip is longer by this part, and waits until it rests.
    pub fn pull(&mut self, longer: f64) -> Result<(), String> {
        let longer = between("stretch", longer, 0.0, 0.3)?;
        for &i in &self.ends[1] {
            self.garment.positions[i][1] = (LENGTH * (1.0 + longer)) as f32;
        }
        for _ in 0..80 {
            self.garment.step();
        }
        Ok(())
    }

    /// Force on the upper end in newtons.
    pub fn force(&mut self) -> f32 {
        let end = self.ends[1].clone();
        -self.garment.force_on(&end)[1]
    }

    /// Stiffness of a long strip by the formula, in newtons per meter of width.
    #[wasm_bindgen(getter)]
    pub fn formula(&self) -> f32 {
        self.fabric.stiffness_at(self.grain)
    }

    pub fn positions(&self) -> Vec<f32> {
        self.garment.positions.concat()
    }

    pub fn triangles(&self) -> Vec<u32> {
        self.pattern.triangles.concat()
    }

    pub fn flat(&self) -> Vec<f32> {
        self.pattern.flat.concat()
    }

    /// Average stretch along the warp and the weft, and average turn between them in radians.
    pub fn strain(&self) -> Vec<f32> {
        self.garment.strain().to_vec()
    }

    /// Width and length in meters.
    #[wasm_bindgen(js_name = size)]
    pub fn size() -> Vec<f64> {
        vec![WIDTH, LENGTH]
    }
}
