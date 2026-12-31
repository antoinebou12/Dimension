//! Water that resists being squeezed: four ways to find the pressure.

use super::check;
use algorithms::simulation::dfsph::Dfsph;
use algorithms::simulation::iisph::Iisph;
use algorithms::simulation::particle_fluid::ParticleFluid;
use algorithms::simulation::sph::{PlainSph, Water};
use wasm_bindgen::prelude::*;

/// Its root is the speed of sound in the plain method, here 24 m/s.
const STIFFNESS: f64 = 600.0;

enum Method {
    Plain(PlainSph),
    /// Position based fluids. The second part only measures, so that all methods use one gauge.
    Position(Box<ParticleFluid>, Water),
    Implicit(Iisph),
    DivergenceFree(Dfsph),
}

/// A box of water that one of the methods moves.
#[wasm_bindgen]
pub struct FirmWater {
    method: Method,
}

fn flat(values: &[[f64; 2]]) -> Vec<f32> {
    values.iter().flatten().map(|x| *x as f32).collect()
}

impl FirmWater {
    fn water(&self) -> &Water {
        match &self.method {
            Method::Plain(plain) => &plain.water,
            Method::Position(_, gauge) => gauge,
            Method::Implicit(iisph) => &iisph.water,
            Method::DivergenceFree(dfsph) => &dfsph.water,
        }
    }

    fn water_mut(&mut self) -> &mut Water {
        match &mut self.method {
            Method::Plain(plain) => &mut plain.water,
            Method::Position(_, gauge) => gauge,
            Method::Implicit(iisph) => &mut iisph.water,
            Method::DivergenceFree(dfsph) => &mut dfsph.water,
        }
    }
}

#[wasm_bindgen]
impl FirmWater {
    /// An empty box. The methods are `plain`, `position`, `iisph` and `dfsph`.
    #[wasm_bindgen(constructor)]
    pub fn new(method: &str, width: f64, height: f64, spacing: f64) -> Result<FirmWater, String> {
        check("the spacing", spacing, 1e-3..=10.0)?;
        for size in [width, height] {
            check("the size", size / spacing, 1.0..=1000.0)?;
        }
        let water = Water::new([width, height], spacing);
        let method = match method {
            "plain" => Method::Plain(PlainSph {
                water,
                stiffness: STIFFNESS,
            }),
            "position" => {
                let mut fluid = ParticleFluid::new([width as f32, height as f32], spacing as f32);
                fluid.substeps = 1;
                Method::Position(Box::new(fluid), water)
            }
            "iisph" => Method::Implicit(Iisph::new(water)),
            "dfsph" => Method::DivergenceFree(Dfsph::new(water)),
            _ => return Err(format!("unknown method {method}")),
        };
        Ok(Self { method })
    }

    /// Fills a rectangle with calm water.
    pub fn fill(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.water_mut().fill([x0, y0], [x1, y1]);
        if let Method::Position(fluid, _) = &mut self.method {
            fluid.fill([x0 as f32, y0 as f32], [x1 as f32, y1 as f32]);
        }
    }

    /// Whether DFSPH also runs its second solver, which corrects the flow.
    #[wasm_bindgen(js_name = setCorrectFlow)]
    pub fn set_correct_flow(&mut self, correct: bool) {
        if let Method::DivergenceFree(dfsph) = &mut self.method {
            dfsph.correct_flow = correct;
        }
    }

    /// Moves the water by one step.
    pub fn step(&mut self, seconds: f64) -> Result<(), String> {
        let step = check("the step", seconds, 1e-5..=0.1)?;
        match &mut self.method {
            Method::Plain(plain) => plain.step(step),
            Method::Implicit(iisph) => iisph.step(step),
            Method::DivergenceFree(dfsph) => dfsph.step(step),
            Method::Position(fluid, gauge) => {
                fluid.step(step as f32);
                gauge.positions.clear();
                let places = fluid.positions.iter().map(|p| p.map(f64::from));
                gauge.positions.extend(places);
                gauge.velocities.clear();
                let speeds = fluid.velocities.iter().map(|v| v.map(f64::from));
                gauge.velocities.extend(speeds);
                gauge.look_around();
            }
        }
        Ok(())
    }

    /// x and y of each particle.
    pub fn positions(&self) -> Vec<f32> {
        flat(&self.water().positions)
    }

    /// Speed of each particle along x and y.
    pub fn velocities(&self) -> Vec<f32> {
        flat(&self.water().velocities)
    }

    /// Density at each particle. 1 is calm water.
    pub fn densities(&self) -> Vec<f64> {
        self.water().densities.clone()
    }

    /// By how much the density of each particle would grow in a second if the flow stayed the same.
    pub fn squeezing(&self) -> Vec<f64> {
        self.water().squeezing()
    }

    /// Rounds of the last step: for the density, and for the flow.
    pub fn rounds(&self) -> Vec<u32> {
        let rounds = match &self.method {
            Method::Plain(_) => [0, 0],
            Method::Position(fluid, _) => [fluid.rounds, 0],
            Method::Implicit(iisph) => [iisph.rounds, 0],
            Method::DivergenceFree(dfsph) => dfsph.rounds,
        };
        rounds.map(|n| n as u32).to_vec()
    }

    /// How much the water is squeezed on average.
    pub fn error(&self) -> f64 {
        self.water().error()
    }

    /// Energy of the motion and of the height, for each kilogram of water.
    pub fn energy(&self) -> f64 {
        self.water().energy()
    }
}
