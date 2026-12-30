//! Q-learning and Sarsa: learn what each action is worth, from nothing but reward.
//!
//! The table holds one number for each action in each state: how much reward the agent expects from
//! now on if it takes this action. Rewards that come later count less, by the discount. After every
//! step, the agent compares what it expected with what it got, plus what it expects from there on,
//! and moves the number a part of the way. That is all. A step costs O(actions).
//!
//! [`value_iteration`] computes the same table exactly, but it has to know the rules of the world.
//! The agent only sees what happens to it.
//!
//! Sources:
//! - C. Watkins and P. Dayan, "Q-learning", Machine Learning 8, 1992.
//! - R. Sutton and A. Barto, "Reinforcement Learning: An Introduction", section 4.4 for value
//!   iteration, sections 6.4 and 6.5 for Sarsa and Q-learning, and example 6.6 for the cliff.

use super::grid_world::{ACTIONS, GridWorld};
use crate::statistic::Pcg32;

/// How an agent learns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Part of the way that a number moves to its new target, from 0 to 1. Books call it α.
    pub rate: f64,
    /// What a reward is worth if it comes one step later, from 0 to 1. Books call it γ.
    pub discount: f64,
    /// Share of the steps that go in a random direction. Books call it ε.
    pub random: f64,
}

/// What the agent expects after its next step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The best action, whether the agent will take it or not.
    QLearning,
    /// The action that the agent will really take, which can be a random one. The name comes from
    /// the five things in an update: state, action, reward, state, action.
    Sarsa,
}

/// One step of an agent and what it learned from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Update {
    /// The cell where it stood.
    pub state: usize,
    /// The direction that it took.
    pub action: usize,
    /// Whether it did so by chance, only to try something.
    pub explored: bool,
    /// The reward.
    pub reward: f64,
    /// The cell where it stands now, or `None` if the episode is over.
    pub next: Option<usize>,
    /// The action there whose value counts, if the episode goes on.
    pub ahead: Option<usize>,
    /// The number in the table before the step.
    pub old: f64,
    /// What it should have been: the reward, plus the discounted value of the next cell.
    pub target: f64,
    /// The number in the table after the step.
    pub new: f64,
}

/// The four numbers of a cell.
fn row(values: &[f64], cell: usize) -> &[f64] {
    &values[cell * ACTIONS..][..ACTIONS]
}

/// The largest of the four numbers of a cell: what the cell is worth to an agent that acts well.
#[must_use]
pub fn best_value(values: &[f64], cell: usize) -> f64 {
    row(values, cell)
        .iter()
        .fold(f64::NEG_INFINITY, |most, &value| most.max(value))
}

/// One of the best actions in a cell. If several are equally good, chance decides.
///
/// This matters at the start, when all numbers are zero. Without it, the agent would run in one
/// direction all the time.
pub fn best_action(values: &[f64], cell: usize, random: &mut Pcg32) -> usize {
    let best = best_value(values, cell);
    let mut chosen = 0;
    let mut equal = 0;
    for (action, &value) in row(values, cell).iter().enumerate() {
        if value == best {
            equal += 1;
            if random.below(equal) == 0 {
                chosen = action;
            }
        }
    }
    chosen
}

/// Improves the whole table once with the known rules of the world, and returns the largest change.
///
/// Each number becomes the average over everything that can happen: the reward, plus the discounted
/// value of the next cell. This is the equation of Bellman, used as an assignment.
pub fn sweep(world: &GridWorld, discount: f64, values: &mut [f64]) -> f64 {
    let mut change = 0.0_f64;
    for cell in (0..world.cells.len()).filter(|&cell| world.is_free(cell)) {
        for action in 0..ACTIONS {
            let mut expected = 0.0;
            for outcome in world.outcomes(cell, action) {
                let ahead = outcome.next.map_or(0.0, |next| best_value(values, next));
                expected += outcome.chance * (outcome.reward + discount * ahead);
            }
            let value = &mut values[cell * ACTIONS + action];
            change = change.max((expected - *value).abs());
            *value = expected;
        }
    }
    change
}

/// The exact table: sweeps until no number changes by more than `tolerance`, or `most` times.
///
/// # Examples
///
/// ```
/// use algorithms::learning::grid_world::GridWorld;
/// use algorithms::learning::q_learning::{best_value, value_iteration};
///
/// // Three steps to the goal. The reward of 1 is worth 0.9 a step earlier, and 0.81 before that.
/// let world = GridWorld::parse("S..G")?;
/// let values = value_iteration(&world, 0.9, 1e-12, 100);
/// assert!((best_value(&values, world.start) - 0.81).abs() < 1e-12);
/// # Ok::<(), algorithms::learning::grid_world::WorldError>(())
/// ```
#[must_use]
pub fn value_iteration(world: &GridWorld, discount: f64, tolerance: f64, most: usize) -> Vec<f64> {
    let mut values = vec![0.0; world.cells.len() * ACTIONS];
    for _ in 0..most {
        if sweep(world, discount, &mut values) <= tolerance {
            break;
        }
    }
    values
}

/// Someone who walks through a world and learns from it.
///
/// # Examples
///
/// ```
/// use algorithms::learning::grid_world::GridWorld;
/// use algorithms::learning::q_learning::{Agent, Rule, Settings, best_value};
///
/// let world = GridWorld::parse("....\n.##.\nS.xG")?;
/// let mut agent = Agent::new(&world, 7);
/// let settings = Settings { rate: 0.5, discount: 0.9, random: 0.1 };
/// for _ in 0..300 {
///     agent.episode(&world, Rule::QLearning, settings, 1000);
/// }
/// // The way around the walls has 7 steps, so the reward of 1 is worth 0.9⁶ at the start.
/// assert!((best_value(&agent.values, world.start) - 0.9_f64.powi(6)).abs() < 1e-6);
/// # Ok::<(), algorithms::learning::grid_world::WorldError>(())
/// ```
#[derive(Debug, Clone)]
pub struct Agent {
    /// The table, with four numbers for each cell: up, right, down, left. Books call it Q.
    pub values: Vec<f64>,
    /// The cell where the agent stands.
    pub place: usize,
    /// The next action and whether chance chose it, if it is decided already.
    planned: Option<(usize, bool)>,
    random: Pcg32,
}

impl Agent {
    /// Puts an agent that knows nothing at the start of a world.
    #[must_use]
    pub fn new(world: &GridWorld, seed: u64) -> Self {
        Self {
            values: vec![0.0; world.cells.len() * ACTIONS],
            place: world.start,
            planned: None,
            random: Pcg32::new(seed),
        }
    }

    /// Goes back to the start and keeps what it learned.
    pub fn restart(&mut self, world: &GridWorld) {
        self.place = world.start;
        self.planned = None;
    }

    /// Mostly the best action, and sometimes any action.
    fn choose(&mut self, cell: usize, share: f64) -> (usize, bool) {
        if self.random.unit() < share {
            (self.random.below(ACTIONS as u32) as usize, true)
        } else {
            (best_action(&self.values, cell, &mut self.random), false)
        }
    }

    /// Takes one step and learns from it. After the end of an episode, the agent is back at the
    /// start.
    pub fn step(&mut self, world: &GridWorld, rule: Rule, settings: Settings) -> Update {
        let state = self.place;
        let plan = self.planned.take();
        let (action, explored) = plan.unwrap_or_else(|| self.choose(state, settings.random));
        let outcome = world.step(state, action, &mut self.random);

        // What comes after the next step: the best that is possible there, or what will really
        // happen, which is not always the best.
        let ahead = outcome.next.map(|next| match rule {
            Rule::QLearning => best_action(&self.values, next, &mut self.random),
            Rule::Sarsa => {
                let plan = self.choose(next, settings.random);
                self.planned = Some(plan);
                plan.0
            }
        });
        let later = match (outcome.next, ahead) {
            (Some(next), Some(action)) => self.values[next * ACTIONS + action],
            _ => 0.0,
        };
        let target = outcome.reward + settings.discount * later;
        let value = &mut self.values[state * ACTIONS + action];
        let old = *value;
        *value += settings.rate * (target - old);

        let new = *value;
        self.place = outcome.next.unwrap_or(world.start);
        Update {
            state,
            action,
            explored,
            reward: outcome.reward,
            next: outcome.next,
            ahead,
            old,
            target,
            new,
        }
    }

    /// Walks until the episode ends, or for at most `most` steps. Returns the sum of the rewards
    /// and the number of steps.
    pub fn episode(
        &mut self,
        world: &GridWorld,
        rule: Rule,
        settings: Settings,
        most: usize,
    ) -> (f64, usize) {
        self.restart(world);
        let mut sum = 0.0;
        for steps in 1..=most {
            let update = self.step(world, rule, settings);
            sum += update.reward;
            if update.next.is_none() {
                return (sum, steps);
            }
        }
        (sum, most)
    }
}

/// The way of an agent that always takes the best action and never slips, as a list of cells.
///
/// The second result tells whether it arrives at an end. If not, the way stops where it would go in
/// circles, or in a cell where all four numbers are equal, because there the agent knows nothing.
#[must_use]
pub fn best_way(world: &GridWorld, values: &[f64]) -> (Vec<usize>, bool) {
    let mut random = Pcg32::new(1);
    let mut firm = world.clone();
    firm.slip = 0.0;
    let mut way = vec![world.start];
    let mut cell = world.start;
    loop {
        let four = row(values, cell);
        if four.iter().all(|value| *value == four[0]) {
            return (way, false);
        }
        let action = best_action(values, cell, &mut random);
        match firm.outcomes(cell, action)[0].next {
            None => return (way, true),
            Some(next) if way.contains(&next) => return (way, false),
            Some(next) => {
                way.push(next);
                cell = next;
            }
        }
    }
}
