//! Bindings of `algorithms::graphs::jump_points`.

use algorithms::graphs::jump_points::{Search, search};
use algorithms::structures::astar::{Guess, Map, Rule};
use wasm_bindgen::prelude::*;

/// What one search did, with or without jumps.
#[wasm_bindgen]
pub struct JumpSearch {
    search: Search,
}

/// Searches the shortest way with diagonal steps. `picture` has `#` for each wall. Without `jumps`,
/// this is A*, and there are no runs.
#[wasm_bindgen(js_name = jumpSearch)]
pub fn jump_search(
    picture: &str,
    start: usize,
    goal: usize,
    jumps: bool,
) -> Result<JumpSearch, String> {
    let width = picture.lines().next().map_or(0, str::len);
    let height = picture.lines().count();
    let letters = picture.lines().flat_map(str::chars);
    if width == 0
        || picture.lines().any(|line| line.len() != width)
        || !letters.clone().all(|letter| letter == '#' || letter == '.')
    {
        return Err("a map has rows of the same length with # and . in them".to_string());
    }
    if start.max(goal) >= width * height {
        return Err("start and goal must be on the map".to_string());
    }
    let map = Map::parse(picture);
    if jumps {
        return Ok(JumpSearch {
            search: search(&map, start, goal),
        });
    }
    let rule = Rule {
        walked: 1.0,
        guessed: 1.0,
        guess: Guess::Diagonals,
        diagonals: true,
    };
    let found = map.search(start, goal, &rule);
    Ok(JumpSearch {
        search: Search {
            reads: found.visits.len(),
            stops: found.visits.iter().map(|visit| (visit.cell, 0)).collect(),
            runs: Vec::new(),
            path: found.path,
            cost: found.cost,
        },
    })
}

#[wasm_bindgen]
impl JumpSearch {
    /// For each place that came out of the list, its cell and the number of runs until then.
    pub fn stops(&self) -> Vec<u32> {
        let stops = self.search.stops.iter();
        super::small(stops.flat_map(|&(cell, runs)| [cell, runs]))
    }

    /// For each run, its first and its last cell, and whether it ended at a jump point.
    pub fn runs(&self) -> Vec<u32> {
        let runs = self.search.runs.iter();
        super::small(runs.flat_map(|run| [run.from, run.to, usize::from(run.found)]))
    }

    pub fn path(&self) -> Vec<u32> {
        super::small(self.search.path.iter().copied())
    }

    /// Length of the way, or infinity.
    #[wasm_bindgen(getter)]
    pub fn cost(&self) -> f64 {
        self.search.cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_find_a_way_of_the_same_length() {
        let picture = "......\n..##..\n...#..\n......";
        let [with, without] = [true, false].map(|jumps| jump_search(picture, 12, 11, jumps));
        let (with, without) = (with.unwrap(), without.unwrap());
        assert!((with.cost() - without.cost()).abs() < 1e-12);
        assert!(with.stops().len() < without.stops().len());
        assert!(without.runs().is_empty() && with.runs().len().is_multiple_of(3));
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(jump_search("..5", 0, 1, true).is_err());
        assert!(jump_search("..\n.", 0, 1, true).is_err());
        assert!(jump_search("..", 0, 2, true).is_err());
    }
}
