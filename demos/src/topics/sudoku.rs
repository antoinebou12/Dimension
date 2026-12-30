//! Sudoku, step by step.

use algorithms::optimization::sudoku::{
    Event, Grid, Order, Outcome, Search, conflict, possible_digits, search,
};
use wasm_bindgen::prelude::*;

/// Digits that a search may place before it gives up, so that a page never hangs.
const LIMIT: usize = 400_000;

fn grid(cells: &[u8]) -> Result<Grid, JsError> {
    Grid::try_from(cells).map_err(|_| JsError::new("a grid has 81 cells"))
}

/// Number of the first cell that breaks the rules, or -1.
#[wasm_bindgen(js_name = sudokuConflict)]
pub fn sudoku_conflict(cells: &[u8]) -> Result<i32, JsError> {
    Ok(conflict(&grid(cells)?).map_or(-1, |cell| cell as i32))
}

/// Possible digits of each cell, as bits 1 to 9.
#[wasm_bindgen(js_name = sudokuDigits)]
pub fn sudoku_digits(cells: &[u8]) -> Result<Vec<u16>, JsError> {
    let grid = grid(cells)?;
    if grid.iter().any(|&digit| digit > 9) {
        return Err(JsError::new("a digit is at most 9"));
    }
    Ok((0..81).map(|cell| possible_digits(&grid, cell)).collect())
}

/// A finished search with its first steps.
#[wasm_bindgen]
pub struct SudokuSearch(Search);

#[wasm_bindgen]
impl SudokuSearch {
    /// Searches with the fewest digits first, or row by row, and keeps the first `keep` steps.
    #[wasm_bindgen(constructor)]
    pub fn new(cells: &[u8], row_by_row: bool, keep: usize) -> Result<Self, JsError> {
        let order = if row_by_row {
            Order::RowByRow
        } else {
            Order::FewestDigits
        };
        Ok(Self(search(&grid(cells)?, order, keep, LIMIT)))
    }

    /// `solved`, `impossible` or `gave up`.
    #[wasm_bindgen(getter)]
    pub fn outcome(&self) -> String {
        match self.0.outcome {
            Outcome::Solved => "solved",
            Outcome::Impossible => "impossible",
            Outcome::GaveUp => "gave up",
        }
        .to_owned()
    }

    /// Four numbers for each step: 0 to place, 1 for a dead end and 2 to take back, then the cell,
    /// the digit, and how many digits the search has placed after it.
    pub fn steps(&self) -> Vec<u8> {
        let steps = self.0.steps.iter();
        steps
            .flat_map(|step| {
                let event = match step.event {
                    Event::Place => 0,
                    Event::DeadEnd => 1,
                    Event::TakeBack => 2,
                };
                [event, step.cell, step.digit, step.depth]
            })
            .collect()
    }

    /// Number of digits that were placed, the wrong ones included.
    #[wasm_bindgen(getter)]
    pub fn placed(&self) -> usize {
        self.0.placed
    }

    /// Number of digits that were taken back.
    #[wasm_bindgen(getter, js_name = takenBack)]
    pub fn taken_back(&self) -> usize {
        self.0.taken_back
    }
}
