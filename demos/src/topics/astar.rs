//! Bindings of `algorithms::structures::astar`.

use algorithms::structures::astar::{Guess, Map, Rule, Search};
use wasm_bindgen::prelude::*;

/// A map to draw on, and the last search in it.
#[wasm_bindgen]
pub struct AstarMap {
    map: Map,
    search: Option<Search>,
}

#[wasm_bindgen]
impl AstarMap {
    /// Reads a map from a picture, see `Map::parse`.
    #[wasm_bindgen(constructor)]
    pub fn new(picture: &str) -> Result<Self, String> {
        let width = picture
            .lines()
            .next()
            .map_or(0, |line| line.chars().count());
        if width == 0 || picture.lines().any(|line| line.chars().count() != width) {
            return Err("all rows of the map must have the same length".to_string());
        }
        Ok(Self {
            map: Map::parse(picture),
            search: None,
        })
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> usize {
        self.map.width()
    }

    /// Cost of a step into each cell. Walls have an infinite cost.
    pub fn costs(&self) -> Vec<f64> {
        self.map.costs().to_vec()
    }

    pub fn set(&mut self, cell: usize, cost: f64) {
        if cell < self.map.costs().len() {
            self.map.set(cell, cost);
        }
    }

    /// Searches a way. `guess` is `streets`, `diagonals` or `straight`.
    #[allow(clippy::too_many_arguments)]
    pub fn search(
        &mut self,
        start: usize,
        goal: usize,
        walked: f64,
        guessed: f64,
        guess: &str,
        diagonals: bool,
    ) -> Result<(), String> {
        let guess = match guess {
            "streets" => Guess::Streets,
            "diagonals" => Guess::Diagonals,
            "straight" => Guess::Straight,
            _ => return Err(format!("no guess is called {guess}")),
        };
        if start.max(goal) >= self.map.costs().len() {
            return Err("start and goal must be on the map".to_string());
        }
        self.search = Some(self.map.search(
            start,
            goal,
            &Rule {
                walked,
                guessed,
                guess,
                diagonals,
            },
        ));
        Ok(())
    }

    /// Cell, way so far and guess for each place that the search looked at.
    pub fn visits(&self) -> Vec<f64> {
        let visits = self.search.iter().flat_map(|s| &s.visits);
        visits
            .flat_map(|v| [v.cell as f64, v.walked, v.left])
            .collect()
    }

    /// Cells of the way, or nothing if there is none.
    pub fn path(&self) -> Vec<u32> {
        self.search
            .iter()
            .flat_map(|s| &s.path)
            .map(|&cell| cell as u32)
            .collect()
    }

    /// Cost of the way, or infinity.
    #[wasm_bindgen(getter)]
    pub fn cost(&self) -> f64 {
        self.search.as_ref().map_or(f64::INFINITY, |s| s.cost)
    }
}
