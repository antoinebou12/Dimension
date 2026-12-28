//! A world of square cells, for agents that learn by walking around.
//!
//! The state is the cell where the agent stands, and there are four actions, one for each
//! direction. A step earns a reward, which can be negative. On slippery ground, the agent sometimes
//! moves to the side instead. This is what books call a Markov decision process: what happens next
//! depends only on the state and the action, not on how the agent got there.
//!
//! Sources:
//! - R. Sutton and A. Barto, "Reinforcement Learning: An Introduction", chapter 3 for states,
//!   actions and rewards, and example 6.6 for the cliff.
//! - S. Russell and P. Norvig, "Artificial Intelligence: A Modern Approach", chapter 17, for ground
//!   where the agent slips to the side.

use crate::more_statistic::Pcg32;
use std::error::Error;
use std::fmt;

/// Number of actions in each cell: 0 is up, 1 right, 2 down and 3 left.
pub const ACTIONS: usize = 4;

/// What is in a cell. The numbers are the reward for the step into it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cell {
    /// Free ground. A step onto it earns [`GridWorld::step_reward`].
    Free,
    /// A wall. Who walks into it stays in place.
    Wall,
    /// The episode ends here, for example at a goal or in a pit.
    End(f64),
    /// The agent goes back to the start, and the episode goes on.
    Back(f64),
}

/// A picture that is not a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WorldError {
    /// The picture is empty, or its lines have different lengths.
    Size,
    /// There must be exactly one start, written as `S`.
    Start,
    /// A letter without a meaning.
    Letter(char),
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size => f.write_str("the lines of the picture must have the same length"),
            Self::Start => f.write_str("the picture needs exactly one start"),
            Self::Letter(letter) => write!(f, "no cell is written as {letter:?}"),
        }
    }
}

impl Error for WorldError {}

/// One thing that can happen after an action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    /// How likely it is.
    pub chance: f64,
    /// What it earns.
    pub reward: f64,
    /// The cell where the agent stands then, or `None` if the episode is over.
    pub next: Option<usize>,
}

/// Cells in rows from the top, and the rules for walking on them.
#[derive(Debug, Clone, PartialEq)]
pub struct GridWorld {
    width: usize,
    /// All cells, row by row from the top.
    pub cells: Vec<Cell>,
    /// The cell where each episode begins.
    pub start: usize,
    /// Reward for a step onto free ground, or against a wall.
    pub step_reward: f64,
    /// Chance to move sideways instead of straight on, one half for each side.
    pub slip: f64,
}

impl GridWorld {
    /// Reads a picture: `S` is the start, `.` free ground, `#` a wall, `G` a goal that earns 1, `g`
    /// a small prize that earns 0.3, and `x` a pit that costs 1. Steps earn nothing, and nobody
    /// slips.
    ///
    /// # Errors
    ///
    /// [`WorldError`] if the picture is not a rectangle, has no start or an unknown letter.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::learning::grid_world::GridWorld;
    ///
    /// let world = GridWorld::parse("..G\nS#x")?;
    /// // From the start, 0 is a step up, and 1 a step into the wall.
    /// assert_eq!(world.outcomes(3, 0)[0].next, Some(0));
    /// assert_eq!(world.outcomes(3, 1)[0].next, Some(3));
    /// # Ok::<(), algorithms::learning::grid_world::WorldError>(())
    /// ```
    pub fn parse(picture: &str) -> Result<Self, WorldError> {
        let width = picture
            .lines()
            .next()
            .map_or(0, |line| line.chars().count());
        let mut cells = Vec::new();
        let mut start = None;
        for line in picture.lines() {
            if width == 0 || line.chars().count() != width {
                return Err(WorldError::Size);
            }
            for letter in line.chars() {
                cells.push(match letter {
                    '.' => Cell::Free,
                    '#' => Cell::Wall,
                    'G' => Cell::End(1.0),
                    'g' => Cell::End(0.3),
                    'x' => Cell::End(-1.0),
                    'S' if start.is_none() => {
                        start = Some(cells.len());
                        Cell::Free
                    }
                    'S' => return Err(WorldError::Start),
                    other => return Err(WorldError::Letter(other)),
                });
            }
        }
        if cells.is_empty() {
            return Err(WorldError::Size);
        }
        Ok(Self {
            width,
            cells,
            start: start.ok_or(WorldError::Start)?,
            step_reward: 0.0,
            slip: 0.0,
        })
    }

    /// The cliff of Sutton and Barto: 4 rows of 12 cells, with the start and the goal in the lower
    /// corners and a cliff between them. A step costs 1. A step over the cliff costs 100, and the
    /// agent goes back to the start.
    #[must_use]
    pub fn cliff() -> Self {
        let (width, start) = (12, 36);
        let mut cells = vec![Cell::Free; 4 * width];
        cells[start + 1..start + width - 1].fill(Cell::Back(-100.0));
        cells[start + width - 1] = Cell::End(-1.0);
        Self {
            width,
            cells,
            start,
            step_reward: -1.0,
            slip: 0.0,
        }
    }

    /// Cells in a row.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// Whether the agent can stand in a cell.
    #[must_use]
    pub fn is_free(&self, cell: usize) -> bool {
        self.cells.get(cell) == Some(&Cell::Free)
    }

    /// What happens if the agent really moves in a direction.
    fn moved(&self, cell: usize, direction: usize) -> (f64, Option<usize>) {
        let (column, rows) = (cell % self.width, self.cells.len() / self.width);
        let target = match direction {
            0 if cell >= self.width => cell - self.width,
            1 if column + 1 < self.width => cell + 1,
            2 if cell / self.width + 1 < rows => cell + self.width,
            3 if column > 0 => cell - 1,
            _ => return (self.step_reward, Some(cell)),
        };
        match self.cells[target] {
            Cell::Free => (self.step_reward, Some(target)),
            Cell::Wall => (self.step_reward, Some(cell)),
            Cell::End(reward) => (reward, None),
            Cell::Back(reward) => (reward, Some(self.start)),
        }
    }

    /// Everything that can happen after an action: straight on, or a slip to either side.
    #[must_use]
    pub fn outcomes(&self, cell: usize, action: usize) -> [Outcome; 3] {
        let side = 0.5 * self.slip;
        [(0, 1.0 - self.slip), (1, side), (3, side)].map(|(turn, chance)| {
            let (reward, next) = self.moved(cell, (action + turn) % ACTIONS);
            Outcome {
                chance,
                reward,
                next,
            }
        })
    }

    /// Takes an action and lets chance decide what happens.
    pub fn step(&self, cell: usize, action: usize, random: &mut Pcg32) -> Outcome {
        let outcomes = self.outcomes(cell, action);
        let mut left = random.unit();
        for outcome in outcomes {
            left -= outcome.chance;
            if left < 0.0 {
                return outcome;
            }
        }
        outcomes[0]
    }
}
