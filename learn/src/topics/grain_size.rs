//! Bindings of `algorithms::mechanics::grain_size` for the page about the size of grains.

use algorithms::mechanics::dem::{Grain, Impossible};
use algorithms::mechanics::grain_size::{
    Beverloo, DENSITIES, FLOWS, FilledBox, SOFT_RUBBER, ShakenBox, Silo, Work, best_density,
};
use wasm_bindgen::prelude::*;

fn text(error: Impossible) -> String {
    error.to_string()
}

/// Place, radius and angle of each grain.
fn flat(grains: &[Grain]) -> Vec<f64> {
    let one = |g: &Grain| [g.place[0], g.place[1], g.radius, g.angle];
    grains.iter().flat_map(one).collect()
}

/// A shaken box with small grains and a few large ones.
#[wasm_bindgen]
pub struct GrainShaker {
    shaken: ShakenBox,
}

#[wasm_bindgen]
impl GrainShaker {
    /// `small` is the radius of the small grains in meters, and the large ones are `ratio` times as
    /// large.
    #[wasm_bindgen(constructor)]
    pub fn new(small: f64, ratio: f64, seed: u32) -> Result<GrainShaker, String> {
        let shaken = ShakenBox::new(small, ratio, seed.into()).map_err(text)?;
        Ok(Self { shaken })
    }

    /// Shakes for up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.shaken.advance(time.min(0.1));
        }
    }

    /// Largest acceleration of the box, compared to gravity.
    #[wasm_bindgen(js_name = setShaking)]
    pub fn set_shaking(&mut self, shaking: f64) -> Result<(), String> {
        if !(0.0..=6.0).contains(&shaking) {
            return Err(format!("the shaking must be from 0 to 6, not {shaking}"));
        }
        self.shaken.shaking = shaking;
        Ok(())
    }

    /// Friction between the grains and the walls.
    #[wasm_bindgen(js_name = setWallFriction)]
    pub fn set_wall_friction(&mut self, friction: f64) -> Result<(), String> {
        if !(0.0..=2.0).contains(&friction) {
            return Err(format!("the friction must be from 0 to 2, not {friction}"));
        }
        self.shaken.inside.set_wall_friction(friction);
        Ok(())
    }

    /// Place, radius and angle of each grain. The large ones come first.
    pub fn grains(&self) -> Vec<f64> {
        flat(&self.shaken.inside.grains)
    }

    /// Height of each grain when the shaking began.
    pub fn starts(&self) -> Vec<f64> {
        self.shaken.starts().to_vec()
    }

    /// Number of large grains.
    #[wasm_bindgen(getter)]
    pub fn large(&self) -> usize {
        self.shaken.large()
    }

    /// Part of the small grains that lie below a large one, on average.
    #[wasm_bindgen(getter)]
    pub fn climb(&self) -> f64 {
        self.shaken.climb()
    }

    /// How far up the box is now, in meters.
    #[wasm_bindgen(getter)]
    pub fn shift(&self) -> f64 {
        self.shaken.shift()
    }

    /// Seconds of shaking.
    #[wasm_bindgen(getter)]
    pub fn clock(&self) -> f64 {
        self.shaken.clock()
    }

    /// Width and height of the box in meters.
    #[wasm_bindgen(js_name = size)]
    pub fn size() -> Vec<f64> {
        vec![ShakenBox::WIDTH, ShakenBox::HEIGHT]
    }
}

/// A box that is filled with two sizes of grains.
#[wasm_bindgen]
pub struct GrainMixture {
    filled: FilledBox,
}

#[wasm_bindgen]
impl GrainMixture {
    /// `large` is the radius of the large grains in meters, and the small ones are `ratio` times
    /// smaller. `share` is the part of the small ones.
    #[wasm_bindgen(constructor)]
    pub fn new(large: f64, ratio: f64, share: f64, seed: u32) -> Result<GrainMixture, String> {
        let filled = FilledBox::new(large, ratio, share, seed.into()).map_err(text)?;
        Ok(Self { filled })
    }

    /// Lets the grains fall and taps the box, for up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.filled.advance(time.min(0.1));
        }
    }

    /// Place, radius and angle of each grain.
    pub fn grains(&self) -> Vec<f64> {
        flat(&self.filled.inside.grains)
    }

    /// Lower left and upper right corner of the part that counts for the density.
    pub fn window(&self) -> Vec<f64> {
        self.filled.window().concat()
    }

    /// Part of the window that grains cover.
    #[wasm_bindgen(getter)]
    pub fn density(&self) -> f64 {
        self.filled.density()
    }

    /// Whether everything has come to rest.
    #[wasm_bindgen(getter)]
    pub fn done(&self) -> bool {
        self.filled.is_done()
    }
}

/// A silo with a hole in its floor.
#[wasm_bindgen]
pub struct GrainSilo {
    silo: Silo,
}

#[wasm_bindgen]
impl GrainSilo {
    /// Widths of the grains and of the hole and the height of the filling, in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(grain: f64, hole: f64, level: f64, seed: u32) -> Result<GrainSilo, String> {
        let silo = Silo::new(grain, hole, level, seed.into()).map_err(text)?;
        Ok(Self { silo })
    }

    /// Moves everything by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.silo.advance(time.min(0.1));
        }
    }

    #[wasm_bindgen(js_name = setHole)]
    pub fn set_hole(&mut self, hole: f64) -> Result<(), String> {
        self.silo.set_hole(hole).map_err(text)
    }

    /// Place, radius and angle of each grain.
    pub fn grains(&self) -> Vec<f64> {
        flat(&self.silo.inside.grains)
    }

    /// What came out in the last seconds, in square meters of the picture per second.
    pub fn flow(&self, seconds: f64) -> f64 {
        self.silo.flow(seconds)
    }

    #[wasm_bindgen(getter)]
    pub fn blocked(&self) -> bool {
        self.silo.is_blocked()
    }

    /// Seconds since the hole opened.
    #[wasm_bindgen(getter)]
    pub fn clock(&self) -> f64 {
        self.silo.clock()
    }

    /// Steps for each second.
    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> f64 {
        1.0 / self.silo.inside.time_step()
    }

    /// Width of the silo and height of its walls in meters.
    #[wasm_bindgen(js_name = size)]
    pub fn size() -> Vec<f64> {
        vec![Silo::WIDTH, Silo::TOP]
    }
}

/// The runs of the silo that were made before: width of the hole, width of a grain, and flow.
#[wasm_bindgen(js_name = grainFlowRuns)]
pub fn flow_runs() -> Vec<f64> {
    FLOWS.concat()
}

/// Both numbers of the law of Beverloo that fit those runs best: the factor and the border.
#[wasm_bindgen(js_name = grainFlowLaw)]
pub fn flow_law() -> Vec<f64> {
    Beverloo::fit(&FLOWS).map_or(Vec::new(), |law| vec![law.factor, law.border])
}

/// The flow that the law gives for a hole and a grain, in square meters per second.
#[wasm_bindgen(js_name = grainFlow)]
pub fn flow(factor: f64, border: f64, hole: f64, grain: f64) -> f64 {
    Beverloo { factor, border }.flow(hole, grain)
}

/// The runs of the filled box that were made before: how many times smaller the small grains are,
/// their share, and the density.
#[wasm_bindgen(js_name = grainDensityRuns)]
pub fn density_runs() -> Vec<f64> {
    DENSITIES.concat()
}

/// The density of a mixture with endlessly small grains between the large ones.
#[wasm_bindgen(js_name = grainBestDensity)]
pub fn ideal_density(alone: f64, share: f64) -> f64 {
    best_density(alone, share)
}

/// Number of grains and steps per second for a pile that covers `area` square meters of a picture
/// that is `depth` meters deep. Two numbers for grains in one layer, and two for a full pile.
#[wasm_bindgen(js_name = grainWork)]
pub fn work(grain: f64, area: f64, depth: f64) -> Result<Vec<f64>, String> {
    let plane = Work::plane(SOFT_RUBBER, grain, area).map_err(text)?;
    let space = Work::space(SOFT_RUBBER, grain, area * depth).map_err(text)?;
    Ok(vec![plane.grains, plane.steps, space.grains, space.steps])
}
