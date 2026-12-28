//! Cloth that yields and tears, and the thread that shows why.

use super::{check, check_index};
use algorithms::simulation::cloth::{Ball, Cloth};
use algorithms::simulation::tearing::{Material, TearingCloth};
use wasm_bindgen::prelude::*;

/// Three numbers for each point.
fn points(flat: &[f32]) -> Vec<[f32; 3]> {
    flat.as_chunks::<3>().0.to_vec()
}

/// A sheet that can tear.
#[wasm_bindgen]
pub struct TearLab {
    sheet: TearingCloth,
}

#[wasm_bindgen]
impl TearLab {
    /// A sheet of `columns` × `rows` particles. It lies flat, or hangs with a small bend.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        spacing: f32,
        height: f32,
        upright: bool,
    ) -> Result<TearLab, String> {
        check("the number of columns", columns as f64, 2.0..=200.0)?;
        check("the number of rows", rows as f64, 2.0..=200.0)?;
        check("the spacing", f64::from(spacing), 1e-3..=10.0)?;
        let mut cloth = Cloth::sheet(columns, rows, spacing, 0.15);
        for x in &mut cloth.positions {
            *x = if upright {
                let wave = 0.4 * spacing * (0.7 * x[2] / spacing).sin();
                [x[0], height - x[2], wave]
            } else {
                [x[0], height, x[2]]
            };
        }
        cloth.self_collision = true;
        Ok(Self {
            sheet: TearingCloth::new(cloth, Material::elastic(0.3)),
        })
    }

    /// Sets how the threads behave. The stretches may be infinite, and the angle of a fold that
    /// stays is in degrees.
    #[wasm_bindgen(js_name = setMaterial)]
    pub fn set_material(
        &mut self,
        compliance: f32,
        yield_stretch: f32,
        hardening: f32,
        break_stretch: f32,
        fold: f32,
    ) {
        self.sheet.cloth.stretch_compliance = compliance.max(0.0);
        self.sheet.material = Material {
            yield_stretch: yield_stretch.max(0.0),
            hardening: hardening.max(0.0),
            break_stretch: break_stretch.max(0.0),
            yield_fold: if fold < 180.0 {
                Material::fold(fold.max(0.0).to_radians())
            } else {
                f32::INFINITY
            },
        };
    }

    /// Sets how much the folds give way, the friction, and the number of small steps.
    #[wasm_bindgen(js_name = setCloth)]
    pub fn set_cloth(&mut self, bending: f32, friction: f32, substeps: usize) {
        self.sheet.cloth.bend_compliance = bending.max(0.0);
        self.sheet.cloth.friction = friction.max(0.0);
        self.sheet.cloth.substeps = substeps.clamp(1, 1000);
    }

    /// Holds a particle where it is.
    pub fn pin(&mut self, index: usize) -> Result<(), String> {
        let count = self.sheet.cloth.positions.len();
        self.sheet.cloth.pin(check_index("particle", index, count)?);
        Ok(())
    }

    /// Takes a particle and all others nearer than `radius` in the hand, and moves them.
    pub fn grab(
        &mut self,
        index: usize,
        radius: f32,
        x: f32,
        y: f32,
        z: f32,
    ) -> Result<(), String> {
        let index = check_index("particle", index, self.sheet.cloth.positions.len())?;
        self.sheet.cloth.grab_patch(index, radius, [x, y, z]);
        Ok(())
    }

    /// Lets go of everything in the hand.
    pub fn release(&mut self) {
        self.sheet.cloth.release();
    }

    /// Cuts along a path, given as three numbers for each point. The blade points along the last
    /// three arguments.
    pub fn cut(&mut self, path: &[f32], x: f32, y: f32, z: f32) -> usize {
        self.sheet.cut(&points(path), [x, y, z])
    }

    /// Splits a particle along a plane through it that is square to the given direction.
    #[wasm_bindgen(js_name = splitAt)]
    pub fn split_at(&mut self, index: usize, x: f32, y: f32, z: f32) -> Result<bool, String> {
        let index = check_index("particle", index, self.sheet.cloth.positions.len())?;
        let place = self.sheet.cloth.positions[index];
        Ok(self.sheet.split(index, Some((place, [x, y, z]))))
    }

    /// Puts a ball in the way. A radius of 0 takes it away.
    #[wasm_bindgen(js_name = setBall)]
    pub fn set_ball(&mut self, x: f32, y: f32, z: f32, radius: f32) {
        let ball = Ball {
            center: [x, y, z],
            radius,
        };
        self.sheet.cloth.ball = (radius > 0.0).then_some(ball);
    }

    /// Puts a floor at a height.
    #[wasm_bindgen(js_name = setFloor)]
    pub fn set_floor(&mut self, height: f32) {
        self.sheet.cloth.floor = Some(height);
    }

    /// Moves the cloth, and tears what is too long.
    pub fn step(&mut self, time: f32) {
        self.sheet.step(time);
    }

    /// Three numbers for each particle.
    pub fn positions(&self) -> Vec<f32> {
        self.sheet.cloth.positions.as_flattened().to_vec()
    }

    /// Three particles for each triangle. They change when the cloth tears.
    pub fn triangles(&self) -> Vec<u32> {
        self.sheet.cloth.triangles.as_flattened().to_vec()
    }

    /// The permanent stretch around each particle.
    #[wasm_bindgen(js_name = permanentStretch)]
    pub fn permanent_stretch(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.sheet.permanent_stretch(&mut out);
        out
    }

    /// Edges that came apart so far.
    #[wasm_bindgen(js_name = tornEdges)]
    pub fn torn_edges(&self) -> usize {
        self.sheet.torn_edges()
    }

    /// Number of pieces.
    pub fn pieces(&self) -> usize {
        self.sheet.pieces()
    }

    /// The mass of all particles that are not pinned, in kilograms.
    pub fn mass(&self) -> f32 {
        self.sheet.cloth.mass()
    }

    /// Pairs of particles from different layers that are nearer than half the thickness.
    #[wasm_bindgen(js_name = crossedPairs)]
    pub fn crossed_pairs(&self) -> usize {
        self.sheet.cloth.crossed_pairs()
    }
}

/// Pulls one thread along a list of stretches. Gives the force in newtons and the permanent stretch
/// for each of them, and `NaN` as the force after the thread is broken.
#[wasm_bindgen(js_name = threadForces)]
pub fn thread_forces(
    stretches: &[f32],
    compliance: f32,
    yield_stretch: f32,
    hardening: f32,
    break_stretch: f32,
) -> Result<Vec<f32>, String> {
    check("the compliance", f64::from(compliance), 1e-9..=1e9)?;
    let material = Material {
        yield_stretch,
        hardening,
        break_stretch,
        yield_fold: f32::INFINITY,
    };
    // The thread is 3 cm long, like an edge of the cloth on the page.
    let new = 0.03;
    let (mut rest, mut broken) = (new, false);
    let mut out = Vec::with_capacity(2 * stretches.len());
    for stretch in stretches {
        let length = new * (1.0 + stretch);
        broken |= material.breaks(new, length);
        if !broken {
            rest = material.flow(new, rest, length);
        }
        let force = if broken {
            f32::NAN
        } else {
            (length - rest) / compliance
        };
        out.extend([force, rest / new - 1.0]);
    }
    Ok(out)
}
