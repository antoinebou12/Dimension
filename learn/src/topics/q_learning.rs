//! Bindings of `algorithms::learning::q_learning` for the page about Q-learning.

use algorithms::learning::grid_world::{ACTIONS, Cell, GridWorld};
use algorithms::learning::q_learning::{Agent, Rule, Settings, best_way, value_iteration};
use wasm_bindgen::prelude::*;

/// Most steps of an episode in the charts, so that a goal behind walls cannot stop the page.
const MOST: usize = 10_000;

fn settings(rate: f64, discount: f64, random: f64) -> Result<Settings, String> {
    if [rate, discount, random]
        .iter()
        .all(|part| (0.0..=1.0).contains(part))
    {
        Ok(Settings {
            rate,
            discount,
            random,
        })
    } else {
        Err("the settings are parts between 0 and 1".into())
    }
}

/// A cell as in the pictures of [`GridWorld::parse`].
fn cell(letter: &str) -> Result<Cell, String> {
    let small = GridWorld::parse(&format!("S{letter}")).map_err(|e| e.to_string())?;
    small.cells.get(1).copied().ok_or("one letter".into())
}

/// An agent in a world that the reader changes.
#[wasm_bindgen]
pub struct RewardWalk {
    world: GridWorld,
    agent: Agent,
    /// Reward and steps of each episode.
    episodes: Vec<f64>,
    steps: usize,
}

#[wasm_bindgen]
impl RewardWalk {
    #[wasm_bindgen(constructor)]
    pub fn new(picture: &str, seed: u32) -> Result<Self, String> {
        let world = GridWorld::parse(picture).map_err(|e| e.to_string())?;
        Ok(Self {
            agent: Agent::new(&world, u64::from(seed)),
            world,
            episodes: Vec::new(),
            steps: 0,
        })
    }

    /// Puts something else into a cell. The start stays free.
    #[wasm_bindgen(js_name = setCell)]
    pub fn set_cell(&mut self, place: usize, letter: &str) -> Result<(), String> {
        if place >= self.world.cells.len() || place == self.world.start {
            return Err("nothing else fits there".into());
        }
        self.world.cells[place] = cell(letter)?;
        self.agent.values[place * ACTIONS..][..ACTIONS].fill(0.0);
        if place == self.agent.place {
            self.agent.restart(&self.world);
            self.steps = 0;
        }
        Ok(())
    }

    /// Moves the start to a free cell.
    #[wasm_bindgen(js_name = setStart)]
    pub fn set_start(&mut self, place: usize) -> Result<(), String> {
        if !self.world.is_free(place) {
            return Err("the start needs free ground".into());
        }
        self.world.start = place;
        self.agent.restart(&self.world);
        self.steps = 0;
        Ok(())
    }

    /// Walks and learns for a number of steps. Returns the cells where the agent was before each of
    /// the last steps, at most 40, and −1 where a new episode began.
    pub fn walk(
        &mut self,
        count: usize,
        rate: f64,
        discount: f64,
        random: f64,
        slip: f64,
    ) -> Result<Vec<i32>, String> {
        let settings = settings(rate, discount, random)?;
        self.world.slip = slip.clamp(0.0, 1.0);
        let mut trail = Vec::new();
        for left in (0..count).rev() {
            let update = self.agent.step(&self.world, Rule::QLearning, settings);
            self.steps += 1;
            if left < 40 {
                trail.push(update.state as i32);
            }
            if update.next.is_none() {
                self.episodes.extend([update.reward, self.steps as f64]);
                self.steps = 0;
                if left < 40 {
                    trail.push(-1);
                }
            }
        }
        Ok(trail)
    }

    /// What the agent believes: up, right, down and left for each cell.
    pub fn values(&self) -> Vec<f64> {
        self.agent.values.clone()
    }

    /// What is true, for an agent that acts in the best way from now on.
    pub fn exact(&self, discount: f64, slip: f64) -> Vec<f64> {
        let mut world = self.world.clone();
        world.slip = slip.clamp(0.0, 1.0);
        value_iteration(&world, discount.clamp(0.0, 1.0), 1e-9, 3000)
    }

    /// The cells on the way of the best actions, by these values. The last number is 1 if the way
    /// ends at a goal or in a pit.
    #[wasm_bindgen(js_name = bestWay)]
    pub fn best_way(&self, values: &[f64]) -> Result<Vec<u32>, String> {
        if values.len() != self.agent.values.len() {
            return Err("four values for each cell".into());
        }
        let (way, arrives) = best_way(&self.world, values);
        let mut out: Vec<u32> = way.into_iter().map(|cell| cell as u32).collect();
        out.push(u32::from(arrives));
        Ok(out)
    }

    /// The cell where the agent stands.
    #[wasm_bindgen(getter)]
    pub fn place(&self) -> usize {
        self.agent.place
    }

    #[wasm_bindgen(getter)]
    pub fn start(&self) -> usize {
        self.world.start
    }

    /// Steps since the start of this episode.
    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// Reward and steps of the episodes, from number `first` on.
    pub fn episodes(&self, first: usize) -> Vec<f64> {
        self.episodes.get(2 * first..).unwrap_or(&[]).to_vec()
    }
}

/// All updates of the first episodes, one after the other. Nine numbers for each: cell, action, 1
/// if chance chose it, reward, next cell or −1, best action there or −1, value before, target, and
/// value after.
#[wasm_bindgen(js_name = qLearningUpdates)]
pub fn updates(
    picture: &str,
    seed: u32,
    episodes: usize,
    rate: f64,
    discount: f64,
    random: f64,
) -> Result<Vec<f64>, String> {
    let settings = settings(rate, discount, random)?;
    let world = GridWorld::parse(picture).map_err(|e| e.to_string())?;
    let mut agent = Agent::new(&world, u64::from(seed));
    let mut out = Vec::new();
    let mut left = episodes.min(100);
    while left > 0 && out.len() < 9 * MOST {
        let update = agent.step(&world, Rule::QLearning, settings);
        let number = |x: Option<usize>| x.map_or(-1.0, |x| x as f64);
        out.extend([
            update.state as f64,
            update.action as f64,
            f64::from(u8::from(update.explored)),
            update.reward,
            number(update.next),
            number(update.ahead),
            update.old,
            update.target,
            update.new,
        ]);
        left -= usize::from(update.next.is_none());
    }
    Ok(out)
}

/// Many agents at the cliff, one half with Q-learning and one half with Sarsa.
#[wasm_bindgen]
pub struct CliffRace {
    world: GridWorld,
    settings: Settings,
    agents: [Vec<Agent>; 2],
    /// Mean reward of each episode, for both rules in turn.
    rewards: Vec<f64>,
}

#[wasm_bindgen]
impl CliffRace {
    #[wasm_bindgen(constructor)]
    pub fn new(agents: u32, rate: f64, random: f64, seed: u32) -> Result<Self, String> {
        let world = GridWorld::cliff();
        let team = || {
            let seeds = (0..agents.clamp(1, 500)).map(|i| u64::from(seed) * 1000 + u64::from(i));
            seeds.map(|seed| Agent::new(&world, seed)).collect()
        };
        Ok(Self {
            agents: [team(), team()],
            settings: settings(rate, 1.0, random)?,
            world,
            rewards: Vec::new(),
        })
    }

    /// Every agent plays one more episode.
    pub fn episode(&mut self) {
        for (agents, rule) in self.agents.iter_mut().zip([Rule::QLearning, Rule::Sarsa]) {
            let sum: f64 = agents
                .iter_mut()
                .map(|agent| agent.episode(&self.world, rule, self.settings, MOST).0)
                .sum();
            self.rewards.push(sum / agents.len() as f64);
        }
    }

    pub fn rewards(&self) -> Vec<f64> {
        self.rewards.clone()
    }

    /// The table of the first agent with Q-learning (0) or Sarsa (1).
    pub fn values(&self, rule: usize) -> Vec<f64> {
        self.agents[rule.min(1)][0].values.clone()
    }

    /// The way of the first agent without random steps, as cells and then 1 if it arrives.
    #[wasm_bindgen(js_name = bestWay)]
    pub fn best_way(&self, rule: usize) -> Vec<u32> {
        let (way, arrives) = best_way(&self.world, &self.agents[rule.min(1)][0].values);
        let mut out: Vec<u32> = way.into_iter().map(|cell| cell as u32).collect();
        out.push(u32::from(arrives));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_finds_the_exact_table_and_the_way() {
        let mut walk = RewardWalk::new("...G\n.#.x\nS...", 3).unwrap();
        let trail = walk.walk(20_000, 1.0, 0.9, 1.0, 0.0).unwrap();
        let ends = trail.iter().filter(|&&cell| cell == -1).count();
        assert_eq!(trail.len() - ends, 40);
        let exact = walk.exact(0.9, 0.0);
        for (ours, exact) in walk.values().iter().zip(&exact) {
            assert!((ours - exact).abs() < 1e-6, "{ours} {exact}");
        }
        assert_eq!(walk.best_way(&exact).unwrap(), [8, 4, 0, 1, 2, 1]);
        // Reward and steps for each episode, and all steps together are the steps of the walk.
        let episodes = walk.episodes(0);
        let steps: f64 = episodes.iter().skip(1).step_by(2).sum();
        assert_eq!(steps as usize + walk.steps(), 20_000);
        assert_eq!(walk.episodes(3), episodes[6..]);
        assert!(walk.episodes(usize::MAX / 4).is_empty());
    }

    #[test]
    fn the_reader_changes_the_world() {
        let mut walk = RewardWalk::new("S.G", 1).unwrap();
        assert!(walk.set_cell(0, "#").is_err());
        assert!(walk.set_cell(3, "#").is_err());
        assert!(walk.set_cell(1, "?").is_err());
        assert!(walk.set_cell(1, "").is_err());
        assert!(walk.set_start(2).is_err());
        walk.set_start(1).unwrap();
        assert_eq!((walk.start(), walk.place()), (1, 1));
        walk.set_cell(0, "g").unwrap();
        walk.walk(500, 0.5, 0.9, 0.5, 0.0).unwrap();
        // Nothing can happen behind walls, and no step can stop the page.
        walk.set_cell(0, "#").unwrap();
        walk.set_cell(2, "#").unwrap();
        walk.walk(5000, 1.0, 1.0, 0.0, 1.0).unwrap();
        assert!(walk.exact(1.0, 0.5).iter().all(|&value| value == 0.0));
        assert!(walk.walk(1, 1.5, 0.9, 0.0, 0.0).is_err());
        assert!(walk.walk(1, 0.5, f64::NAN, 0.0, 0.0).is_err());
        assert!(walk.best_way(&[0.0]).is_err());
        assert!(RewardWalk::new("no map", 1).is_err());
    }

    #[test]
    fn the_numbers_of_each_update_fit_together() {
        let flat = updates("S..G\n..x.", 4, 12, 0.5, 0.9, 0.2).unwrap();
        let rows = flat.as_chunks::<9>().0;
        assert_eq!(rows.iter().filter(|row| row[4] < 0.0).count(), 12);
        let mut table = vec![[0.0; 4]; 8];
        for &[
            cell,
            action,
            explored,
            reward,
            next,
            ahead,
            old,
            target,
            new,
        ] in rows
        {
            let best = if next < 0.0 {
                0.0
            } else {
                table[next as usize][ahead as usize]
            };
            let number = &mut table[cell as usize][action as usize];
            assert_eq!(*number, old);
            assert!((target - reward - 0.9 * best).abs() < 1e-12);
            assert!((new - 0.5 * (old + target)).abs() < 1e-12);
            assert!(explored == 0.0 || explored == 1.0);
            *number = new;
        }
        assert!(updates("S", 1, 1, 2.0, 0.9, 0.0).is_err());
    }

    #[test]
    fn many_agents_race_at_the_cliff() {
        let mut race = CliffRace::new(20, 0.5, 0.1, 1).unwrap();
        (0..300).for_each(|_| race.episode());
        let rewards = race.rewards();
        let late = |rule: usize| rewards[200 + rule..].iter().step_by(2).sum::<f64>() / 200.0;
        assert!(late(1) > late(0) + 10.0, "{} {}", late(0), late(1));
        assert_eq!(race.values(0).len(), 4 * 48);
        assert_eq!(race.best_way(0).last(), Some(&1));
        assert!(CliffRace::new(1, 0.5, 2.0, 1).is_err());
        // Even if every step is a random one, an episode comes to its end.
        let mut lost = CliffRace::new(1, 1.0, 1.0, 1).unwrap();
        lost.episode();
        assert!(lost.rewards().iter().all(|reward| reward.is_finite()));
    }
}
