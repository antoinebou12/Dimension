//! Bindings of `algorithms::mechanics::wear` for the wear page.

use algorithms::mechanics::wear::{Material, Rubbing, archard, energy_coefficient, energy_wear};
use wasm_bindgen::prelude::*;

/// Archard's coefficient of both materials. This is a high but real value.
const COEFFICIENT: f64 = 1e-3;

/// Height of the underside of a block, for each of its `size` cells. Lengths are in millimeters.
fn underside(shape: &str, size: [usize; 2], cell: f64) -> Result<Vec<f64>, String> {
    let from_middle = |i: usize, n: usize| (i as f64 - 0.5 * (n - 1) as f64) * cell;
    let height: fn(f64, f64) -> f64 = match shape {
        "flat" => |_, _| 0.0,
        // A ball with a radius of 6 mm, as a parabola.
        "round" => |x, z| (x * x + z * z) / 12.0,
        // Ridges with a distance of 2 mm.
        "ridges" => |x, _| 0.25 * (1.0 + (std::f64::consts::PI * (x + 1.0)).cos()),
        _ => return Err(format!("unknown shape {shape}")),
    };
    let cells = 0..size[0] * size[1];
    Ok(cells
        .map(|i| {
            height(
                from_middle(i % size[0], size[0]),
                from_middle(i / size[0], size[1]),
            )
        })
        .collect())
}

/// A block that rubs on a plate. Each pass counts for many, so that the wear is easy to see.
#[wasm_bindgen]
pub struct Wear {
    pair: Rubbing,
    /// Passes that one pass stands for.
    hurry: f64,
    /// A cut through the bodies counts as a slice with a depth of 1 mm.
    slices: f64,
    load: f64,
    hardness: [f64; 2],
}

#[wasm_bindgen]
impl Wear {
    /// `block` and `plate` are the numbers of cells along x and z. After the pressure times way
    /// `hold` in N/mm, 63 % of a film is gone.
    #[wasm_bindgen(constructor)]
    pub fn new(
        shape: &str,
        block: &[usize],
        plate: &[usize],
        cell: f64,
        hurry: f64,
        hold: f64,
    ) -> Result<Self, String> {
        let (&[a, b], &[c, d]) = (block, plate) else {
            return Err("a size has two numbers".into());
        };
        if a * b > 10_000 || c * d > 100_000 || !(1.0..=1e6).contains(&hurry) {
            return Err("this is too large for the page".into());
        }
        let shape = underside(shape, [a, b], cell)?;
        let material = Material {
            hardness: 300.0,
            coefficient: hurry * COEFFICIENT,
            sticks: 0.0,
        };
        let mut pair =
            Rubbing::new(&shape, [a, b], [c, d], cell, [material; 2]).map_err(|e| e.to_string())?;
        // The film stays as thick as without the hurry: it grows and goes faster by the same factor.
        pair.set_hold(hold / hurry).map_err(|e| e.to_string())?;
        let slices = if b == 1 { 1.0 / cell } else { 1.0 };
        let mut new = Self {
            pair,
            hurry,
            slices,
            load: 1.0,
            hardness: [300.0; 2],
        };
        new.set(10.0, 300.0, 300.0, 0.5)?;
        Ok(new)
    }

    /// Load in newtons, hardness of the block and the plate in N/mm², and the share that sticks.
    pub fn set(&mut self, load: f64, block: f64, plate: f64, sticks: f64) -> Result<(), String> {
        let material = |hardness| Material {
            hardness,
            coefficient: self.hurry * COEFFICIENT,
            sticks,
        };
        self.pair
            .set_materials([material(block), material(plate)])
            .and_then(|()| self.pair.set_load(load / self.slices))
            .map_err(|e| e.to_string())?;
        (self.load, self.hardness) = (load, [block, plate]);
        Ok(())
    }

    /// Slides to a cell of the plate. Returns the number of steps.
    #[wasm_bindgen(js_name = slideTo)]
    pub fn slide_to(&mut self, x: usize, z: usize) -> usize {
        self.pair.slide_to([x, z])
    }

    /// The largest place along x and z.
    pub fn farthest(&self) -> Vec<usize> {
        self.pair.farthest().to_vec()
    }

    /// The place along x and z.
    pub fn place(&self) -> Vec<usize> {
        self.pair.place().to_vec()
    }

    /// The way in meters, with all the passes that count.
    #[wasm_bindgen(getter)]
    pub fn way(&self) -> f64 {
        self.pair.way() * self.hurry / 1000.0
    }

    /// Volumes in mm³: lost by the block, lost by the plate, stuck on the block, stuck on the
    /// plate, and dust.
    pub fn volumes(&self) -> Vec<f64> {
        let pair = &self.pair;
        let [on_block, on_plate] = pair.stuck();
        let all = [
            pair.block().lost,
            pair.plate().lost,
            on_block,
            on_plate,
            pair.debris(),
        ];
        all.map(|v| v * self.slices).to_vec()
    }

    /// What Archard's law says that the block and the plate lose on this way with the present load.
    pub fn archard(&self) -> Vec<f64> {
        let lost = |hardness| archard(COEFFICIENT, self.load, 1000.0 * self.way(), hardness);
        self.hardness.map(lost).to_vec()
    }

    #[wasm_bindgen(getter, js_name = coefficient)]
    pub fn coefficient(&self) -> f64 {
        COEFFICIENT
    }

    /// Height of the lowest point of the new block above the new plate, in millimeters.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> f64 {
        self.pair.height()
    }

    /// Height of the underside above its lowest point when it was new, with the film.
    pub fn underside(&self) -> Vec<f32> {
        let cells = 0..self.pair.block().worn.len();
        cells.map(|i| self.pair.underside(i) as f32).collect()
    }

    /// Thickness of the film on the block.
    #[wasm_bindgen(js_name = blockFilm)]
    pub fn block_film(&self) -> Vec<f32> {
        self.pair.block().film.iter().map(|&v| v as f32).collect()
    }

    /// Depth that the plate has lost.
    #[wasm_bindgen(js_name = plateWorn)]
    pub fn plate_worn(&self) -> Vec<f32> {
        self.pair.plate().worn.iter().map(|&v| v as f32).collect()
    }

    /// Thickness of the film on the plate.
    #[wasm_bindgen(js_name = plateFilm)]
    pub fn plate_film(&self) -> Vec<f32> {
        self.pair.plate().film.iter().map(|&v| v as f32).collect()
    }

    /// Pressure under each cell of the block in N/mm².
    pub fn pressure(&self) -> Vec<f32> {
        self.pair.pressure().iter().map(|&v| v as f32).collect()
    }

    /// Thickness at which the films on the plate and on the block stop growing.
    #[wasm_bindgen(js_name = filmLimits)]
    pub fn film_limits(&self) -> Vec<f64> {
        self.pair.film_limits().to_vec()
    }
}

/// Friction at which Archard's law and the energy law agree on the page.
const REFERENCE: f64 = 0.4;
/// Hardness of the stripes in N/mm², and the force on each block in newtons.
const STRIPE: [f64; 2] = [300.0, 20.0];
/// Passes that one pass stands for.
const PASSES: f64 = 200.0;

/// Four stripes that a block rubs on, with the same load and the same way: a smooth and a grippy one
/// after Archard's law, and then the same two after the energy law.
#[wasm_bindgen]
pub struct WearLaws {
    pairs: [Rubbing; 4],
    friction: [f64; 2],
}

#[wasm_bindgen]
impl WearLaws {
    /// `block` and `plate` are the numbers of cells along x and z, and `cell` is in millimeters.
    #[wasm_bindgen(constructor)]
    pub fn new(
        smooth: f64,
        grippy: f64,
        block: &[usize],
        plate: &[usize],
        cell: f64,
    ) -> Result<Self, String> {
        let (&[a, b], &[c, d]) = (block, plate) else {
            return Err("a size has two numbers".into());
        };
        if a * b > 1000 || c * d > 10_000 {
            return Err("this is too large for the page".into());
        }
        let friction = [smooth, grippy];
        if !friction.iter().all(|mu| (0.0..=2.0).contains(mu)) {
            return Err("friction is out of range".into());
        }
        let [hardness, load] = STRIPE;
        let stripe = |coefficient: f64| -> Result<Rubbing, String> {
            let plate = Material {
                hardness,
                coefficient: PASSES * coefficient,
                sticks: 0.0,
            };
            // The block does not wear, so that only the stripes differ.
            let block = Material {
                coefficient: 0.0,
                ..plate
            };
            let flat = vec![0.0; a * b];
            let mut pair = Rubbing::new(&flat, [a, b], [c, d], cell, [block, plate])
                .map_err(|e| e.to_string())?;
            pair.set_load(load).map_err(|e| e.to_string())?;
            Ok(pair)
        };
        // Archard's coefficient that takes as much as the energy law.
        let energy =
            friction.map(|mu| energy_coefficient(COEFFICIENT, hardness, REFERENCE) * mu * hardness);
        Ok(Self {
            pairs: [
                stripe(COEFFICIENT)?,
                stripe(COEFFICIENT)?,
                stripe(energy[0])?,
                stripe(energy[1])?,
            ],
            friction,
        })
    }

    /// Slides all blocks to a cell along x.
    #[wasm_bindgen(js_name = slideTo)]
    pub fn slide_to(&mut self, x: usize) {
        for pair in &mut self.pairs {
            pair.slide_to([x, 0]);
        }
    }

    /// The largest place along x.
    pub fn farthest(&self) -> usize {
        self.pairs[0].farthest()[0]
    }

    /// The place along x.
    pub fn place(&self) -> usize {
        self.pairs[0].place()[0]
    }

    /// Depth that a stripe has lost, cell by cell, in millimeters.
    pub fn worn(&self, stripe: usize) -> Result<Vec<f32>, String> {
        let pair = self.pairs.get(stripe).ok_or("there are four stripes")?;
        Ok(pair.plate().worn.iter().map(|&v| v as f32).collect())
    }

    /// How far each block has sunk, in millimeters, as a negative number.
    pub fn heights(&self) -> Vec<f64> {
        self.pairs.iter().map(Rubbing::height).collect()
    }

    /// Volumes that the four stripes have lost, in mm³.
    pub fn lost(&self) -> Vec<f64> {
        self.pairs.iter().map(|pair| pair.plate().lost).collect()
    }

    /// The way in meters, with all the passes that count.
    #[wasm_bindgen(getter)]
    pub fn way(&self) -> f64 {
        self.pairs[0].way() * PASSES / 1000.0
    }

    /// Work of friction on the smooth and on the grippy stripe, in joules.
    pub fn work(&self) -> Vec<f64> {
        self.friction.map(|mu| mu * STRIPE[1] * self.way()).to_vec()
    }

    /// Friction at which both laws agree.
    #[wasm_bindgen(getter)]
    pub fn reference(&self) -> f64 {
        REFERENCE
    }

    /// Volumes in mm³ for any friction after the present way: by Archard's law and by the energy law.
    pub fn laws(&self, friction: f64) -> Vec<f64> {
        let ([hardness, load], way) = (STRIPE, 1000.0 * self.way());
        let coefficient = energy_coefficient(COEFFICIENT, hardness, REFERENCE);
        vec![
            archard(COEFFICIENT, load, way, hardness),
            energy_wear(coefficient, friction, load, way),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hurry_changes_the_time_and_not_the_result() {
        let run = |hurry: f64, passes: usize| {
            let mut wear = Wear::new("round", &[41, 1], &[101, 1], 0.1, hurry, 4e4).unwrap();
            wear.set(10.0, 300.0, 600.0, 0.6).unwrap();
            for _ in 0..passes {
                wear.slide_to(60, 0);
                wear.slide_to(0, 0);
            }
            (wear.way(), wear.volumes(), wear.archard())
        };
        let (way, slow, _) = run(1.0, 2000);
        let (same, fast, law) = run(20.0, 100);
        // The first pass starts in the middle, so it is a little shorter.
        assert!((way / same - 1.0).abs() < 0.02);
        for (a, b) in slow.iter().zip(&fast) {
            assert!((a / b - 1.0).abs() < 0.05, "{slow:?} {fast:?}");
        }
        assert!((fast[0] / law[0] - 1.0).abs() < 1e-9 && (fast[1] / law[1] - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_stripes_wear_as_the_laws_say() {
        let mut laws = WearLaws::new(0.2, 0.6, &[8, 6], &[40, 6], 0.5).unwrap();
        for x in [32, 0, 32, 5, 32] {
            laws.slide_to(x);
        }
        let lost = laws.lost();
        for (stripe, (friction, law)) in [(0.2, 0), (0.6, 0), (0.2, 1), (0.6, 1)]
            .into_iter()
            .enumerate()
        {
            let expected = laws.laws(friction)[law];
            assert!((lost[stripe] / expected - 1.0).abs() < 1e-9, "{lost:?}");
        }
        assert!((lost[0] / lost[1] - 1.0).abs() < 1e-12);
        assert!((lost[3] / lost[2] - 3.0).abs() < 1e-9);
        let same = laws.laws(laws.reference());
        assert!((same[0] / same[1] - 1.0).abs() < 1e-12);
        assert!(WearLaws::new(f64::NAN, 0.6, &[8, 6], &[40, 6], 0.5).is_err());
        assert!(WearLaws::new(0.2, 0.6, &[80, 6], &[40, 6], 0.5).is_err());
        assert!(laws.worn(4).is_err());
    }

    #[test]
    fn unknown_input_is_an_error() {
        assert!(Wear::new("star", &[4, 1], &[8, 1], 0.1, 1.0, 1.0).is_err());
        assert!(Wear::new("flat", &[4], &[8, 1], 0.1, 1.0, 1.0).is_err());
        assert!(Wear::new("flat", &[4, 1], &[8, 1], 0.1, f64::NAN, 1.0).is_err());
    }
}
