//! Bindings of `algorithms::optimization::genetic` for the page about genetic algorithms.

use algorithms::optimization::genetic::{Backpack, Item, Mixing, Population, Rules, SteeringGa};
use algorithms::statistic::Pcg32;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Most members of a population on the page.
const MOST: usize = 1000;

/// Weight and value of each item, one after another. Heavy items are often worth more.
#[wasm_bindgen(js_name = geneticItems)]
pub fn items(count: usize, seed: u32) -> Vec<u32> {
    let mut random = Pcg32::new(seed.into());
    (0..count.min(64))
        .flat_map(|_| {
            let weight = 5 + random.below(46);
            [
                weight,
                (weight + random.below(31)).saturating_sub(10).max(1),
            ]
        })
        .collect()
}

fn backpack(items: &[u32], limit: u32) -> Result<Backpack, String> {
    let (pairs, []) = items.as_chunks::<2>() else {
        return Err("each item has a weight and a value".into());
    };
    if limit > 1_000_000 {
        return Err("the backpack is too large to find the best choice".into());
    }
    let items: Vec<Item> = pairs
        .iter()
        .map(|&[weight, value]| Item { weight, value })
        .collect();
    Backpack::new(&items, limit).ok_or_else(|| "at most 64 items".into())
}

fn rules(
    mixing: &str,
    mixed: f64,
    mutation: f64,
    rivals: u32,
    keep: usize,
) -> Result<Rules, String> {
    let chances = 0.0..=1.0;
    if !chances.contains(&mixed) || !chances.contains(&mutation) {
        return Err("a chance goes from 0 to 1".into());
    }
    let mixing = match mixing {
        "one" => Mixing::OneCut,
        "two" => Mixing::TwoCuts,
        "coins" => Mixing::Coins,
        _ => return Err(format!("unknown way to mix {mixing}")),
    };
    Ok(Rules {
        mixing,
        mixed,
        mutation,
        rivals: rivals.clamp(1, 100),
        keep,
    })
}

/// A population of ways to fill one backpack.
#[wasm_bindgen]
pub struct GeneticBackpack {
    backpack: Backpack,
    population: Population,
    count: usize,
    exact: u64,
}

#[wasm_bindgen]
impl GeneticBackpack {
    /// `items` has the weight and the value of each item.
    #[wasm_bindgen(constructor)]
    pub fn new(items: &[u32], limit: u32, members: usize, seed: u32) -> Result<Self, String> {
        let backpack = backpack(items, limit)?;
        let count = items.len() / 2;
        let members = members.clamp(2, MOST);
        let population = Population::new(members, count as u32, seed.into(), |bits| {
            backpack.score(bits)
        });
        Ok(Self {
            exact: backpack.best(),
            backpack,
            population,
            count,
        })
    }

    /// Replaces the population by its children. `mixing` is `one`, `two` or `coins`.
    pub fn next(
        &mut self,
        mixing: &str,
        mixed: f64,
        mutation: f64,
        rivals: u32,
        keep: usize,
    ) -> Result<(), String> {
        let rules = rules(mixing, mixed, mutation, rivals, keep)?;
        self.population
            .next(&rules, |bits| self.backpack.score(bits));
        Ok(())
    }

    fn bytes(&self, bits: u64) -> impl Iterator<Item = u8> + use<> {
        (0..self.count).map(move |bit| (bits >> bit & 1) as u8)
    }

    /// 1 for each item that a member packs, one member after another, the best one first.
    pub fn genes(&self) -> Vec<u8> {
        let members = self.population.members().iter();
        members.flat_map(|member| self.bytes(member.bits)).collect()
    }

    /// The value of each backpack. Below 0, it is too heavy by that much.
    pub fn scores(&self) -> Vec<f64> {
        let members = self.population.members().iter();
        members.map(|member| member.score).collect()
    }

    /// The parents of a member as places in the generation before. Empty without parents.
    pub fn parents(&self, member: usize) -> Vec<usize> {
        let birth = self.population.members().get(member).and_then(|m| m.birth);
        birth.map_or_else(Vec::new, |birth| birth.parents.to_vec())
    }

    /// For each item of a member: 1 if it comes from the first parent, plus 2 if it was flipped.
    pub fn origin(&self, member: usize) -> Vec<u8> {
        let birth = self.population.members().get(member).and_then(|m| m.birth);
        birth.map_or_else(Vec::new, |birth| {
            self.bytes(birth.from_first)
                .zip(self.bytes(birth.flipped))
                .map(|(first, flipped)| first + 2 * flipped)
                .collect()
        })
    }

    /// The best choice of all, found exactly.
    pub fn exact(&self) -> Vec<u8> {
        self.bytes(self.exact).collect()
    }

    #[wasm_bindgen(getter, js_name = exactValue)]
    pub fn exact_value(&self) -> f64 {
        self.backpack.score(self.exact)
    }
}

/// How many of a number of populations find the best backpack of all.
#[wasm_bindgen(js_name = geneticHits)]
#[allow(clippy::too_many_arguments)]
pub fn hits(
    items: &[u32],
    limit: u32,
    members: usize,
    generations: u32,
    runs: u32,
    mixing: &str,
    mixed: f64,
    mutation: f64,
    rivals: u32,
    seed: u32,
) -> Result<u32, String> {
    let rules = rules(mixing, mixed, mutation, rivals, 1)?;
    let backpack = backpack(items, limit)?;
    let score = |bits| backpack.score(bits);
    let goal = score(backpack.best());
    let bits = (items.len() / 2) as u32;
    let hit = |run: u32| {
        let seed = u64::from(seed) + u64::from(run);
        let mut population = Population::new(members.clamp(2, MOST), bits, seed, score);
        for _ in 0..generations.min(10_000) {
            if population.best().score >= goal {
                return true;
            }
            population.next(&rules, score);
        }
        population.best().score >= goal
    };
    Ok((0..runs.min(1000)).filter(|&run| hit(run)).count() as u32)
}

/// Interactive genetic algorithm evolving 48 agents around obstacles to a clickable target.
#[wasm_bindgen]
pub struct SteeringGaLab {
    ga: SteeringGa,
}

#[wasm_bindgen]
impl SteeringGaLab {
    /// Creates a new steering arena.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self {
            ga: SteeringGa::new(seed.into()),
        }
    }

    /// Moves the target circle to normalized `(x, y)` inside `[0, 1]^2`.
    #[wasm_bindgen(js_name = setTarget)]
    pub fn set_target(&mut self, x: f64, y: f64) {
        self.ga.set_target(x, y);
    }

    /// Sets mutation probability in `[0, 1]`.
    #[wasm_bindgen(js_name = setMutation)]
    pub fn set_mutation(&mut self, rate: f64) {
        self.ga.mutation_rate = rate.clamp(0.0, 0.6);
    }

    /// Resets the population with a new seed.
    pub fn reset(&mut self, seed: u32) {
        self.ga = SteeringGa::new(seed.into());
    }

    /// Advances `steps` evolutionary generations.
    #[wasm_bindgen(js_name = stepGenerations)]
    pub fn step_generations(&mut self, steps: u32) {
        for _ in 0..steps.clamp(1, 20) {
            self.ga.step_generation();
        }
    }

    /// Returns obstacles, target, best/mean fitness, reached count, and agent paths as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let mut out = String::with_capacity(8192);
        let _ = write!(
            out,
            "{{\"gen\":{},\"reached\":{},\"best\":{:.2},\"mean\":{:.2},\"start\":[{:.3},{:.3}],\"target\":[{:.3},{:.3}],\"obs\":[",
            self.ga.generation,
            self.ga.reached_count(),
            self.ga.agents[0].fitness,
            self.ga.mean_fitness(),
            self.ga.start[0],
            self.ga.start[1],
            self.ga.target[0],
            self.ga.target[1],
        );
        for (i, o) in self.ga.obstacles.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3},{:.3}]", o.pos[0], o.pos[1], o.radius);
        }
        out.push_str("],\"paths\":[");
        for (i, a) in self.ga.agents.iter().take(24).enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"ok\":{},\"crash\":{},\"pts\":[",
                a.reached, a.crashed
            );
            for (j, p) in a.path.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
            }
            out.push_str("]}");
        }
        out.push_str("]}");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(items: &[u32]) -> u32 {
        items.iter().step_by(2).sum::<u32>() * 2 / 5
    }

    #[test]
    fn children_are_made_of_their_parents() {
        let items = items(24, 5);
        let mut bag = GeneticBackpack::new(&items, limit(&items), 40, 1).unwrap();
        assert!(bag.parents(0).is_empty() && bag.origin(0).is_empty());
        let before = bag.genes();
        bag.next("two", 1.0, 0.05, 3, 0).unwrap();
        let after = bag.genes();
        assert_eq!((after.len(), bag.scores().len()), (40 * 24, 40));
        for child in 0..40 {
            let parents = bag.parents(child);
            for (item, origin) in bag.origin(child).into_iter().enumerate() {
                let parent = parents[usize::from(origin & 1 == 0)];
                let gene = before[24 * parent + item] ^ (origin >> 1);
                assert_eq!(after[24 * child + item], gene);
            }
        }
    }

    #[test]
    fn mixing_and_mutation_both_help() {
        let items = items(40, 1);
        let count = |mixed, mutation| {
            let limit = limit(&items);
            hits(&items, limit, 80, 150, 20, "coins", mixed, mutation, 3, 1).unwrap()
        };
        let (both, copies, frozen) = (count(0.9, 0.02), count(0.0, 0.02), count(0.9, 0.0));
        assert!(both > copies && both > frozen, "{both} {copies} {frozen}");
    }

    #[test]
    fn the_exact_answer_is_never_beaten() {
        let items = items(30, 3);
        let mut bag = GeneticBackpack::new(&items, limit(&items), 60, 2).unwrap();
        for _ in 0..60 {
            bag.next("one", 0.9, 0.03, 3, 1).unwrap();
            assert!(bag.scores()[0] <= bag.exact_value());
        }
        assert!(bag.scores()[0] > 0.9 * bag.exact_value());
        assert_eq!(bag.exact().len(), 30);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(GeneticBackpack::new(&[1, 2, 3], 5, 10, 1).is_err());
        assert!(GeneticBackpack::new(&[1; 130], 5, 10, 1).is_err());
        assert!(GeneticBackpack::new(&[1; 4], u32::MAX, 10, 1).is_err());
        let mut bag = GeneticBackpack::new(&[1; 4], 1, 0, 1).unwrap();
        assert!(bag.next("three", 0.5, 0.5, 2, 1).is_err());
        assert!(bag.next("one", f64::NAN, 0.5, 2, 1).is_err());
        assert!(bag.next("one", 1.0, 1.0, 0, 9).is_ok());
        assert!(bag.parents(99).is_empty() && bag.origin(99).is_empty());
        GeneticBackpack::new(&[], 0, 5, 1)
            .unwrap()
            .next("two", 1.0, 1.0, 1, 1)
            .unwrap();
    }
}
