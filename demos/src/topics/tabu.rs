//! Bindings of `algorithms::optimization::tabu` for the page about tabu search.
//!
//! The rooms of the page lie on a grid, and people walk along its lines.

use algorithms::more_statistic::Pcg32;
use algorithms::optimization::tabu::{Building, Search, Swap, best_plan};
use wasm_bindgen::prelude::*;

/// Most rooms on the page.
const MOST: usize = 36;

/// The twelve departments of Nugent, Vollmann and Ruml, 1968, as in the collection QAPLIB. Their
/// rooms are in 3 rows of 4, and the best plan of all has the cost 578.
const NUGENT: [[u8; 12]; 12] = [
    [0, 5, 2, 4, 1, 0, 0, 6, 2, 1, 1, 1],
    [5, 0, 3, 0, 2, 2, 2, 0, 4, 5, 0, 0],
    [2, 3, 0, 0, 0, 0, 0, 5, 5, 2, 2, 2],
    [4, 0, 0, 0, 5, 2, 2, 10, 0, 0, 5, 5],
    [1, 2, 0, 5, 0, 10, 0, 0, 0, 5, 1, 1],
    [0, 2, 0, 2, 10, 0, 5, 1, 1, 5, 4, 0],
    [0, 2, 0, 2, 0, 5, 0, 10, 5, 2, 3, 3],
    [6, 0, 5, 10, 0, 1, 10, 0, 0, 0, 5, 0],
    [2, 4, 5, 0, 0, 1, 5, 0, 0, 0, 10, 10],
    [1, 5, 2, 0, 5, 5, 2, 0, 0, 0, 5, 0],
    [1, 0, 2, 5, 1, 4, 3, 5, 10, 5, 0, 2],
    [1, 0, 2, 5, 1, 0, 3, 0, 10, 0, 2, 0],
];

/// How much goes between each two machines per day, row by row.
///
/// `kind` is `nugent` for a published example of 12, or `random`.
#[wasm_bindgen(js_name = tabuFlow)]
pub fn flow(kind: &str, count: usize, seed: u32) -> Result<Vec<f64>, String> {
    match kind {
        "nugent" => Ok(NUGENT.as_flattened().iter().map(|&v| v.into()).collect()),
        "random" if count <= MOST => {
            let mut random = Pcg32::new(seed.into());
            let mut flow = vec![0.0; count * count];
            for a in 0..count {
                for b in 0..a {
                    if random.unit() > 0.45 {
                        let much = f64::from(1 + random.below(9));
                        (flow[a * count + b], flow[b * count + a]) = (much, much);
                    }
                }
            }
            Ok(flow)
        }
        _ => Err(format!("there is no plan {kind} with {count} machines")),
    }
}

/// Machines and rooms on a grid with this many columns.
fn building(flow: &[f64], columns: usize) -> Result<Building, String> {
    let count = flow.len().isqrt();
    if count > MOST || columns == 0 {
        return Err(format!("a building has at most {MOST} rooms"));
    }
    let walk = |i: usize| {
        let (a, b) = (i / count, i % count);
        let rows = (a / columns).abs_diff(b / columns);
        (rows + (a % columns).abs_diff(b % columns)) as f64
    };
    let distance: Vec<f64> = (0..count * count).map(walk).collect();
    Building::new(flow, &distance)
        .ok_or_else(|| "the flow goes both ways and is not below 0".into())
}

/// Cost of the best plan of all, or NaN if there are too many rooms to know it.
#[wasm_bindgen(js_name = tabuBest)]
pub fn best(flow: &[f64], columns: usize) -> Result<f64, String> {
    let building = building(flow, columns)?;
    Ok(best_plan(&building).map_or(f64::NAN, |rooms| building.cost(&rooms)))
}

/// Best cost of each of many searches. A `ban` below 0 stops at the first plan that no swap
/// improves.
#[wasm_bindgen(js_name = tabuRuns)]
pub fn runs(
    flow: &[f64],
    columns: usize,
    ban: i32,
    steps: u32,
    runs: u32,
    seed: u32,
) -> Result<Vec<f64>, String> {
    let building = building(flow, columns)?;
    let run = |number: u32| {
        let seed = u64::from(seed) + u64::from(number);
        let mut search = Search::new(building.clone(), seed);
        for _ in 0..steps.min(100_000) {
            let swap = match u32::try_from(ban) {
                Ok(ban) => search.step(ban),
                Err(_) => search.step_down(),
            };
            if swap.is_none() {
                break;
            }
        }
        search.best_cost()
    };
    Ok((0..runs.min(1000)).map(run).collect())
}

fn numbers(swap: Swap) -> [f64; 4] {
    let [a, b] = swap.machines.map(|machine| machine as f64);
    [a, b, swap.change, f64::from(u8::from(swap.tabu))]
}

/// A search that swaps the rooms of two machines in each step.
#[wasm_bindgen]
pub struct TabuSearch {
    search: Search,
    count: usize,
}

#[wasm_bindgen]
impl TabuSearch {
    #[wasm_bindgen(constructor)]
    pub fn new(flow: &[f64], columns: usize, seed: u32) -> Result<Self, String> {
        let building = building(flow, columns)?;
        Ok(Self {
            count: building.count(),
            search: Search::new(building, seed.into()),
        })
    }

    /// Makes the best swap that is allowed, and bans the way back for `ban` steps.
    ///
    /// Returns the two machines, the change of the cost, and 1 if the swap was banned but led to
    /// the best plan so far. Empty if there is nothing to swap.
    pub fn step(&mut self, ban: u32) -> Vec<f64> {
        self.search
            .step(ban)
            .map_or_else(Vec::new, |swap| numbers(swap).to_vec())
    }

    /// Makes the best swap if it lowers the cost. Empty if no swap does.
    #[wasm_bindgen(js_name = stepDown)]
    pub fn step_down(&mut self) -> Vec<f64> {
        self.search
            .step_down()
            .map_or_else(Vec::new, |swap| numbers(swap).to_vec())
    }

    /// Every possible swap, as four numbers each.
    pub fn swaps(&self) -> Vec<f64> {
        self.search.swaps().flat_map(numbers).collect()
    }

    /// 1 for each room to which a machine may not return, one machine after another.
    pub fn bans(&self) -> Vec<u8> {
        (0..self.count * self.count)
            .map(|i| self.search.is_tabu(i / self.count, i % self.count).into())
            .collect()
    }

    /// The room of each machine.
    pub fn rooms(&self) -> Vec<usize> {
        self.search.rooms().to_vec()
    }

    /// The best plan so far.
    pub fn best(&self) -> Vec<usize> {
        self.search.best().to_vec()
    }

    #[wasm_bindgen(getter)]
    pub fn cost(&self) -> f64 {
        self.search.cost()
    }

    #[wasm_bindgen(getter, js_name = bestCost)]
    pub fn best_cost(&self) -> f64 {
        self.search.best_cost()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_plan_is_found_and_never_beaten() {
        let flow = flow("nugent", 12, 0).unwrap();
        let ends = runs(&flow, 4, 9, 500, 20, 1).unwrap();
        assert!(ends.iter().all(|&cost| cost >= 578.0));
        assert!(ends.iter().filter(|&&cost| cost == 578.0).count() >= 15);
        // Only going down gets stuck.
        let down = runs(&flow, 4, -1, 500, 20, 1).unwrap();
        assert!(down.iter().sum::<f64>() > ends.iter().sum::<f64>() + 200.0);
    }

    #[test]
    fn a_step_tells_what_it_did() {
        let flow = flow("random", 16, 3).unwrap();
        let mut search = TabuSearch::new(&flow, 4, 1).unwrap();
        for _ in 0..50 {
            let (before, rooms) = (search.cost(), search.rooms());
            assert_eq!(search.swaps().len(), 4 * 16 * 15 / 2);
            let step = search.step(10);
            assert!((search.cost() - before - step[2]).abs() < 1e-9);
            let (a, b) = (step[0] as usize, step[1] as usize);
            assert_eq!(search.rooms()[a], rooms[b]);
            // The way back is banned for both.
            let bans = search.bans();
            assert_eq!((bans[a * 16 + rooms[a]], bans[b * 16 + rooms[b]]), (1, 1));
        }
        assert!(search.best_cost() <= search.cost() && search.best().len() == 16);
    }

    #[test]
    fn the_exact_answer_of_nine_rooms_is_known() {
        let flow = flow("random", 9, 2).unwrap();
        let exact = best(&flow, 3).unwrap();
        let ends = runs(&flow, 3, 9, 300, 5, 1).unwrap();
        assert!(ends.iter().all(|&cost| cost >= exact) && ends.contains(&exact));
        assert!(
            best(&self::flow("nugent", 12, 0).unwrap(), 4)
                .unwrap()
                .is_nan()
        );
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(flow("moon", 5, 1).is_err() && flow("random", 99, 1).is_err());
        assert!(TabuSearch::new(&[0.0; 5], 2, 1).is_err());
        assert!(TabuSearch::new(&[0.0; 4], 0, 1).is_err());
        assert!(TabuSearch::new(&[f64::NAN; 4], 2, 1).is_err());
        assert!(TabuSearch::new(&[0.0, 1.0, 2.0, 0.0], 2, 1).is_err());
        assert!(TabuSearch::new(&[], 1, 1).unwrap().step(3).is_empty());
        assert!(
            TabuSearch::new(&[0.0], 1, 1)
                .unwrap()
                .step_down()
                .is_empty()
        );
    }
}
