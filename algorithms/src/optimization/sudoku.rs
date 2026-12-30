//! Sudoku by trying and taking back (backtracking), step by step.
//!
//! The search puts a digit into an empty cell and goes on. When a cell has no digit left, one of the
//! earlier choices was wrong, so the search takes back the last one and tries its next digit. What
//! decides about the amount of work is [`Order`], the rule for the next cell. The rule "fewest
//! digits first" is also called *minimum remaining values*.
//!
//! Reference: S. Russell and P. Norvig, *Artificial Intelligence: A Modern Approach*, the chapter
//! about constraint satisfaction problems.

/// A grid of 81 cells, row by row. 0 is an empty cell.
pub type Grid = [u8; 81];

/// Which empty cell is next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The cell with the fewest possible digits.
    FewestDigits,
    /// The first empty cell, from the top left to the bottom right.
    RowByRow,
}

/// What a step of the search did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Put a digit into a cell.
    Place,
    /// Found a cell without a possible digit.
    DeadEnd,
    /// Took a digit back.
    TakeBack,
}

/// One step of the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// What happened.
    pub event: Event,
    /// The cell, `row * 9 + column`.
    pub cell: u8,
    /// The digit that was placed or taken back, and 0 for a dead end.
    pub digit: u8,
    /// Number of digits that the search has placed after this step.
    pub depth: u8,
}

/// How a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// All cells are full, and no digit repeats.
    Solved,
    /// Every way was tried, and none works.
    Impossible,
    /// The search reached its limit before it was done.
    GaveUp,
}

/// Result of [`search`].
#[derive(Debug, Clone)]
pub struct Search {
    /// The solution, or the given grid if there is none.
    pub grid: Grid,
    /// How the search ended.
    pub outcome: Outcome,
    /// The first steps, as many as the caller wanted to keep.
    pub steps: Vec<Step>,
    /// Number of digits that were placed, the wrong ones included.
    pub placed: usize,
    /// Number of digits that were taken back.
    pub taken_back: usize,
}

/// Digits that are possible in a cell, as bits 1 to 9: those that are not yet in its row, its
/// column and its block. The digit in the cell itself does not count.
///
/// # Panics
///
/// If `cell` is not below 81, or a digit is above 9.
#[must_use]
pub fn possible_digits(grid: &Grid, cell: usize) -> u16 {
    let used = neighbors(cell).fold(0_u16, |used, other| used | 1 << grid[other]);
    !used & 0b11_1111_1110
}

/// The cells of the same row, column and block, some of them twice.
fn neighbors(cell: usize) -> impl Iterator<Item = usize> {
    let (row, column) = (cell / 9, cell % 9);
    let block = row / 3 * 27 + column / 3 * 3;
    (0..9)
        .flat_map(move |i| [row * 9 + i, i * 9 + column, block + i / 3 * 9 + i % 3])
        .filter(move |&other| other != cell)
}

/// First cell whose digit is also in its row, column or block, or is above 9.
#[must_use]
pub fn conflict(grid: &Grid) -> Option<usize> {
    if let Some(cell) = grid.iter().position(|&digit| digit > 9) {
        return Some(cell);
    }
    (0..81).find(|&cell| grid[cell] != 0 && possible_digits(grid, cell) & 1 << grid[cell] == 0)
}

/// The next empty cell and its possible digits, or `None` if the grid is full.
fn next_cell(grid: &Grid, order: Order) -> Option<(usize, u16)> {
    let mut empty = (0..81)
        .filter(|&cell| grid[cell] == 0)
        .map(|cell| (cell, possible_digits(grid, cell)));
    match order {
        Order::RowByRow => empty.next(),
        Order::FewestDigits => empty.min_by_key(|(_, digits)| digits.count_ones()),
    }
}

/// Fills the grid, or finds out that this is impossible. Keeps the first `keep` steps, and gives up
/// after `limit` placed digits.
#[must_use]
pub fn search(given: &Grid, order: Order, keep: usize, limit: usize) -> Search {
    let mut out = Search {
        grid: *given,
        outcome: Outcome::Impossible,
        steps: Vec::new(),
        placed: 0,
        taken_back: 0,
    };
    if conflict(given).is_some() {
        return out;
    }
    let mut grid = *given;
    // The cells with a choice, and the digits that are still to try there.
    let mut choices: Vec<(usize, u16)> = Vec::new();
    loop {
        match next_cell(&grid, order) {
            None => {
                out.grid = grid;
                out.outcome = Outcome::Solved;
                return out;
            }
            Some((cell, 0)) => out.record(keep, Event::DeadEnd, cell, 0, choices.len()),
            Some(choice) => choices.push(choice),
        }
        // Go back to the last cell that has another digit to try.
        loop {
            let depth = choices.len();
            let Some((cell, digits)) = choices.last_mut() else {
                return out;
            };
            let cell = *cell;
            if grid[cell] != 0 {
                out.record(keep, Event::TakeBack, cell, grid[cell], depth - 1);
                out.taken_back += 1;
                grid[cell] = 0;
            }
            if *digits == 0 {
                choices.pop();
                continue;
            }
            if out.placed == limit {
                out.outcome = Outcome::GaveUp;
                return out;
            }
            let digit = digits.trailing_zeros() as u8;
            *digits &= *digits - 1;
            grid[cell] = digit;
            out.placed += 1;
            out.record(keep, Event::Place, cell, digit, depth);
            break;
        }
    }
}

impl Search {
    fn record(&mut self, keep: usize, event: Event, cell: usize, digit: u8, depth: usize) {
        if self.steps.len() < keep {
            self.steps.push(Step {
                event,
                cell: cell as u8,
                digit,
                depth: depth as u8,
            });
        }
    }
}

/// Reads a grid from 81 characters. `0` and `.` are empty cells, and spaces are ignored.
///
/// # Errors
///
/// If there are not 81 cells, or a character is no digit.
pub fn parse(text: &str) -> Result<Grid, String> {
    let mut grid = [0; 81];
    let mut count = 0;
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        let digit = match c {
            '.' => 0,
            '0'..='9' => c as u8 - b'0',
            _ => return Err(format!("“{c}” is no digit")),
        };
        if count < 81 {
            grid[count] = digit;
        }
        count += 1;
    }
    if count == 81 {
        Ok(grid)
    } else {
        Err(format!("a grid has 81 cells, and this one has {count}"))
    }
}
