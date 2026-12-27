//! Bindings of `algorithms::optimization::differential_evolution` for its page.

use super::metaheuristics::{dimensions, terrain};
use algorithms::optimization::differential_evolution::{Evolution, Rules};
use algorithms::optimization::terrain::Terrain;
use wasm_bindgen::prelude::*;

/// Most members of a group on the page.
const MOST: usize = 200;

fn rules(reach: f64, mixing: f64) -> Result<Rules, String> {
    if !(0.0..=2.0).contains(&reach) || !(0.0..=1.0).contains(&mixing) {
        return Err("the reach goes from 0 to 2, and the mixing from 0 to 1".into());
    }
    Ok(Rules { reach, mixing })
}

/// A group of places on a map that looks for the lowest one.
#[wasm_bindgen]
pub struct EvolutionGroup {
    evolution: Evolution,
    terrain: Terrain,
}

#[wasm_bindgen]
impl EvolutionGroup {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, members: usize, seed: u32) -> Result<Self, String> {
        let (terrain, members) = (terrain(name)?, members.clamp(4, MOST));
        let height = |place: &[f64]| terrain.at(place);
        Ok(Self {
            evolution: Evolution::new(2, terrain.half(), members, seed.into(), height),
            terrain,
        })
    }

    /// Lets the next member try one new place.
    ///
    /// Returns the member, the member where the arrow starts, the tip and the tail of the
    /// difference, then x and y of the mutant and of the trial, the height of the trial, and 1 if
    /// it was good enough to stay. A mutant beyond the edge is moved halfway back to the start of
    /// its arrow.
    pub fn step(&mut self, reach: f64, mixing: f64) -> Result<Vec<f64>, String> {
        let rules = rules(reach, mixing)?;
        let trial = self.evolution.step(&rules, |place| self.terrain.at(place));
        let [ahead, behind] = trial.pair;
        let mut numbers: Vec<f64> = [trial.target, trial.base, ahead, behind]
            .map(|member| member as f64)
            .to_vec();
        numbers.extend(trial.mutant.iter().chain(&trial.place));
        numbers.extend([trial.value, f64::from(u8::from(trial.won))]);
        Ok(numbers)
    }

    /// Lets every member try once. Returns how many found a better place.
    pub fn round(&mut self, reach: f64, mixing: f64) -> Result<u32, String> {
        let rules = rules(reach, mixing)?;
        let height = |place: &[f64]| self.terrain.at(place);
        let members = self.evolution.values().len();
        let won = (0..members).filter(|_| self.evolution.step(&rules, height).won);
        Ok(won.count() as u32)
    }

    /// x and y of each member.
    pub fn places(&self) -> Vec<f64> {
        self.evolution.places().to_vec()
    }

    /// The height of each member.
    pub fn heights(&self) -> Vec<f64> {
        self.evolution.values().to_vec()
    }

    /// The lowest place of all.
    pub fn best(&self) -> Vec<f64> {
        self.evolution.best().0.to_vec()
    }

    /// The height there.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> f64 {
        self.evolution.best().1
    }
}

/// How many of a number of groups come close to the lowest point.
#[wasm_bindgen(js_name = evolutionHits)]
#[allow(clippy::too_many_arguments)]
pub fn hits(
    name: &str,
    size: usize,
    members: usize,
    reach: f64,
    mixing: f64,
    looks: usize,
    runs: u32,
    seed: u32,
) -> Result<u32, String> {
    let (terrain, size, rules) = (terrain(name)?, dimensions(size)?, rules(reach, mixing)?);
    let members = members.clamp(4, MOST);
    let height = |place: &[f64]| terrain.at(place);
    let hit = |run: u32| {
        let seed = u64::from(seed) + u64::from(run);
        let mut group = Evolution::new(size, terrain.half(), members, seed, height);
        for _ in members..looks.min(1_000_000) {
            group.step(&rules, height);
        }
        group.best().1 < terrain.goal()
    };
    Ok((0..runs.min(1000)).filter(|&run| hit(run)).count() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_shows_how_the_trial_was_made() {
        let mut group = EvolutionGroup::new("bowl", 12, 3).unwrap();
        for _ in 0..200 {
            let (places, heights) = (group.places(), group.heights());
            let step = group.step(0.7, 1.0).unwrap();
            assert_eq!(step.len(), 10);
            let [target, base, ahead, behind] = [0, 1, 2, 3].map(|i| step[i] as usize);
            for axis in 0..2 {
                let at = |member: usize| places[2 * member + axis];
                let mut mutant = at(base) + 0.7 * (at(ahead) - at(behind));
                if mutant.abs() > 5.0 {
                    // Outside of the map: halfway to the edge.
                    mutant = 0.5 * (at(base) + 5.0_f64.copysign(mutant));
                }
                assert!((step[4 + axis] - mutant).abs() < 1e-12);
            }
            let won = step[9] == 1.0;
            assert_eq!(won, step[8] <= heights[target]);
            let now = group.places()[2 * target];
            assert_eq!(now, if won { step[6] } else { places[2 * target] });
        }
    }

    #[test]
    fn a_group_shrinks_into_the_canyon() {
        let mut group = EvolutionGroup::new("canyon", 40, 1).unwrap();
        for _ in 0..80 {
            group.round(0.7, 0.9).unwrap();
        }
        assert!(group.height() < 0.01 && group.best().len() == 2);
    }

    #[test]
    fn changing_one_number_at_a_time_fails_in_a_canyon() {
        let count = |mixing| hits("canyon", 5, 40, 0.7, mixing, 6000, 20, 1).unwrap();
        assert!(
            count(0.95) > count(0.1) + 10,
            "{} {}",
            count(0.95),
            count(0.1)
        );
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(EvolutionGroup::new("moon", 12, 3).is_err());
        assert!(hits("bowl", 0, 9, 0.7, 0.9, 100, 2, 1).is_err());
        let mut group = EvolutionGroup::new("bowl", 0, 3).unwrap();
        assert!(group.step(f64::NAN, 0.9).is_err() && group.round(0.7, 2.0).is_err());
        assert_eq!(group.places().len(), 8);
    }
}
