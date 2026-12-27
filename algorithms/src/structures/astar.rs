//! A*: find the shortest way on a map and look at as few places as possible.
//!
//! The search keeps a list of places to look at next and always takes the most promising one. What
//! "promising" means is the whole trick. The way so far alone gives Dijkstra's algorithm, which
//! spreads in all directions. A guess of the way that is left pulls the search toward the goal.
//! As long as the guess is never too long, the first way that arrives is still the shortest.
//!
//! Sources: P. E. Hart, N. J. Nilsson and B. Raphael, *A Formal Basis for the Heuristic
//! Determination of Minimum Cost Paths*, 1968; I. Pohl, *Heuristic Search Viewed as Path Finding in
//! a Graph*, 1970, about giving the guess more weight.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::SQRT_2;

/// How to guess the length of the way that is left, if there were no walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guess {
    /// Only along rows and columns, like streets in Manhattan.
    Streets,
    /// Along rows, columns and diagonals. Its usual name is octile distance.
    Diagonals,
    /// In a straight line.
    Straight,
}

impl Guess {
    /// The guess for a goal that is `columns` and `rows` away.
    ///
    /// ```
    /// use algorithms::structures::astar::Guess;
    ///
    /// assert_eq!(Guess::Streets.length(3, 4), 7.0);
    /// assert_eq!(Guess::Straight.length(3, 4), 5.0);
    /// ```
    #[must_use]
    pub fn length(self, columns: usize, rows: usize) -> f64 {
        let (x, y) = (columns as f64, rows as f64);
        match self {
            Self::Streets => x + y,
            Self::Diagonals => x.max(y) + (SQRT_2 - 1.0) * x.min(y),
            Self::Straight => x.hypot(y),
        }
    }
}

/// How [`Map::search`] chooses its next place.
///
/// It takes the place with the smallest `walked · way so far + guessed · guess`:
///
/// | `walked` | `guessed` | Name |
/// |---|---|---|
/// | 1 | 0 | Dijkstra |
/// | 1 | 1 | A* |
/// | 1 | more than 1 | Weighted A* |
/// | 0 | 1 | Greedy search |
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// Weight of the way so far.
    pub walked: f64,
    /// Weight of the guess.
    pub guessed: f64,
    /// Which guess.
    pub guess: Guess,
    /// Whether steps to the four diagonal neighbors are allowed. They are longer by √2.
    pub diagonals: bool,
}

/// A place that the search looked at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visit {
    /// Number of the cell.
    pub cell: usize,
    /// Cost of the way from the start to here.
    pub walked: f64,
    /// Guess of the way from here to the goal.
    pub left: f64,
}

/// What [`Map::search`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// All places in the order in which the search looked at them.
    pub visits: Vec<Visit>,
    /// Cells from the start to the goal, or nothing if no way leads there.
    pub path: Vec<usize>,
    /// Cost of the path, or infinity.
    pub cost: f64,
    /// For each cell, the one from which the search came. The start and new cells have none.
    pub from: Vec<Option<usize>>,
}

/// A map of square cells, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    width: usize,
    costs: Vec<f64>,
}

/// An entry of the list of places to look at. The heap puts the largest first, so all is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Next {
    order: f64,
    left: f64,
    cell: usize,
}

impl Eq for Next {}

impl PartialOrd for Next {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Next {
    fn cmp(&self, other: &Self) -> Ordering {
        // Among equal places, the one closer to the goal goes first. On open ground, many are equal.
        let by = |a: f64, b: f64| b.total_cmp(&a);
        by(self.order, other.order)
            .then(by(self.left, other.left))
            .then(other.cell.cmp(&self.cell))
    }
}

impl Map {
    /// A map from the cost of a step into each cell. At a wall, the cost is infinite.
    ///
    /// # Panics
    ///
    /// If the cells do not fill whole rows, or if a cost is less than 1. Then, no guess would be
    /// safe.
    #[must_use]
    pub fn new(width: usize, costs: Vec<f64>) -> Self {
        assert!(
            width > 0 && costs.len().is_multiple_of(width),
            "the rows must be complete"
        );
        assert!(
            costs.iter().all(|&cost| cost >= 1.0),
            "a step costs at least 1"
        );
        Self { width, costs }
    }

    /// Reads a map from a picture: `#` is a wall, a digit is the cost of a step, and any other
    /// letter costs 1.
    ///
    /// ```
    /// use algorithms::structures::astar::{Guess, Map, Rule};
    ///
    /// let map = Map::parse("..#.\n..#.\n....");
    /// let rule = Rule { walked: 1.0, guessed: 1.0, guess: Guess::Streets, diagonals: false };
    /// let search = map.search(0, 3, &rule);
    /// assert_eq!(search.cost, 7.0);
    /// assert_eq!(search.path.len(), 8);
    /// ```
    ///
    /// # Panics
    ///
    /// See [`Map::new`].
    #[must_use]
    pub fn parse(picture: &str) -> Self {
        let width = picture
            .lines()
            .next()
            .map_or(0, |line| line.chars().count());
        let cost = |letter: char| match letter {
            '#' => f64::INFINITY,
            _ => letter.to_digit(10).map_or(1.0, f64::from),
        };
        Self::new(
            width,
            picture
                .lines()
                .flat_map(|line| line.chars().map(cost))
                .collect(),
        )
    }

    /// Cells in a row.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Cost of a step into each cell.
    #[must_use]
    pub fn costs(&self) -> &[f64] {
        &self.costs
    }

    /// Changes the cost of a step into a cell. It has to be at least 1, and infinity makes a wall.
    pub fn set(&mut self, cell: usize, cost: f64) {
        self.costs[cell] = cost.max(1.0);
    }

    fn away(&self, a: usize, b: usize) -> (usize, usize) {
        let w = self.width;
        ((a % w).abs_diff(b % w), (a / w).abs_diff(b / w))
    }

    /// The neighbors of a cell with the cost of the step there.
    fn steps(&self, cell: usize, diagonals: bool) -> impl Iterator<Item = (usize, f64)> + '_ {
        let (w, h) = (
            self.width as isize,
            (self.costs.len() / self.width) as isize,
        );
        let (x, y) = (cell as isize % w, cell as isize / w);
        let cost = move |dx: isize, dy: isize| {
            let (x, y) = (x + dx, y + dy);
            let inside = (0..w).contains(&x) && (0..h).contains(&y);
            inside
                .then(|| (y * w + x) as usize)
                .map(|to| (to, self.costs[to]))
        };
        let ways = [
            (1, 0),
            (0, 1),
            (-1, 0),
            (0, -1),
            (1, 1),
            (-1, 1),
            (-1, -1),
            (1, -1),
        ];
        ways.into_iter()
            .take(if diagonals { 8 } else { 4 })
            .filter_map(move |(dx, dy)| {
                let (to, step) = cost(dx, dy)?;
                // No squeezing past the corner of a wall.
                let blocked = |dx, dy| cost(dx, dy).is_none_or(|(_, step)| step.is_infinite());
                let diagonal = dx != 0 && dy != 0;
                if step.is_infinite() || (diagonal && (blocked(dx, 0) || blocked(0, dy))) {
                    return None;
                }
                Some((to, if diagonal { SQRT_2 * step } else { step }))
            })
    }

    /// Searches a way from one cell to another.
    ///
    /// With `walked` and `guessed` at 1, the way is the shortest one if the guess is never longer
    /// than the way that is left. Then, a larger `guessed` makes the way at most so many times
    /// longer.
    #[must_use]
    pub fn search(&self, start: usize, goal: usize, rule: &Rule) -> Search {
        let count = self.costs.len();
        let mut from = vec![None; count];
        let mut walked = vec![f64::INFINITY; count];
        let mut done = vec![false; count];
        let mut visits = Vec::new();
        let next = |cell: usize, walked: f64| {
            let (columns, rows) = self.away(cell, goal);
            let left = rule.guess.length(columns, rows);
            Next {
                order: rule.walked * walked + rule.guessed * left,
                left,
                cell,
            }
        };
        let mut list = BinaryHeap::from([next(start, 0.0)]);
        walked[start] = 0.0;
        while let Some(Next { left, cell, .. }) = list.pop() {
            // A cell is in the list once for each time that a shorter way to it was found.
            if std::mem::replace(&mut done[cell], true) {
                continue;
            }
            visits.push(Visit {
                cell,
                walked: walked[cell],
                left,
            });
            if cell == goal {
                break;
            }
            for (to, step) in self.steps(cell, rule.diagonals) {
                let way = walked[cell] + step;
                if !done[to] && way < walked[to] {
                    walked[to] = way;
                    from[to] = Some(cell);
                    list.push(next(to, way));
                }
            }
        }
        let mut path = Vec::new();
        if done[goal] {
            path.extend(std::iter::successors(Some(goal), |&cell| from[cell]));
            path.reverse();
        }
        let cost = if done[goal] {
            walked[goal]
        } else {
            f64::INFINITY
        };
        Search {
            visits,
            path,
            cost,
            from,
        }
    }
}
