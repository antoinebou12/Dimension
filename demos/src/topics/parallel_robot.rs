//! Bindings of `algorithms::robots::parallel`.

use algorithms::robots::parallel::{Platform, Search};
use algorithms::robots::pose::Pose;
use wasm_bindgen::prelude::*;

use super::urdf::numbers;

/// A plate on six legs.
#[wasm_bindgen]
pub struct SixLegs {
    platform: Platform,
    search: Option<Search>,
}

/// Reads a place and the angles roll, pitch and yaw.
fn pose(values: &[f64]) -> Result<Pose, String> {
    match <[f64; 6]>::try_from(values) {
        Ok([x, y, z, a, b, c]) if values.iter().all(|v| v.is_finite()) => {
            Ok(Pose::new([x, y, z], [a, b, c]))
        }
        _ => Err("a pose needs six finite numbers".into()),
    }
}

fn six(values: &[f64]) -> Result<[f64; 6], String> {
    values
        .try_into()
        .map_err(|_| "six lengths are needed".into())
}

#[wasm_bindgen]
impl SixLegs {
    /// The ends of the legs are on circles with these radii in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(base: f64, plate: f64, spread: f64) -> Self {
        Self {
            platform: Platform::new(base, plate, spread),
            search: None,
        }
    }

    /// The ends of the legs on the ground, and then on the plate, seen from the plate.
    pub fn ends(&self) -> Vec<f64> {
        [self.platform.base, self.platform.plate].concat().concat()
    }

    /// Place and axes of a pose, 12 numbers.
    pub fn pose(&self, at: &[f64]) -> Result<Vec<f64>, String> {
        Ok(numbers(&pose(at)?).to_vec())
    }

    /// The lengths of the legs for a pose of the plate.
    pub fn lengths(&self, at: &[f64]) -> Result<Vec<f64>, String> {
        Ok(self.platform.lengths(&pose(at)?).to_vec())
    }

    /// Newton's method from a first guess to a pose with these lengths. For each round the pose, 12
    /// numbers, and the largest error of a leg in meters.
    pub fn walk(&self, start: &[f64], lengths: &[f64]) -> Result<Vec<f64>, String> {
        let rounds = self.platform.walk(&pose(start)?, &six(lengths)?, 1e-12);
        Ok(rounds
            .iter()
            .flat_map(|round| [&numbers(&round.pose)[..], &[round.error]].concat())
            .collect())
    }

    /// Begins to look for all poses with these lengths.
    #[wasm_bindgen(js_name = startSearch)]
    pub fn start_search(&mut self, lengths: &[f64]) -> Result<(), String> {
        self.search = Some(Search::new(self.platform.clone(), six(lengths)?, 11));
        Ok(())
    }

    /// Tries some more first guesses. Returns how many there were in total.
    #[wasm_bindgen(js_name = searchMore)]
    pub fn search_more(&mut self, count: usize) -> usize {
        self.search.as_mut().map_or(0, |search| {
            for _ in 0..count {
                search.try_one();
            }
            search.tries
        })
    }

    /// The different poses found so far, 12 numbers each.
    pub fn found(&self) -> Vec<f64> {
        let found = self.search.iter().flat_map(|search| &search.found);
        found.flat_map(numbers).collect()
    }
}
