//! Bindings of `algorithms::learning::policy_gradient` for the page about policy gradients.

use algorithms::learning::cart_pole::{CartPole, State};
use algorithms::learning::log_trick::{exact, throws};
use algorithms::learning::network::{Network, Trace};
use algorithms::learning::policy_gradient::{
    FORCE, Method, Settings, Step, TIME, Task, Training, advantages, chance_right, episode, gain,
    mean_reward, senses, total_gain,
};
use algorithms::more_statistic::Pcg32;
use wasm_bindgen::prelude::*;

fn settings(method: &str, task: &str) -> Result<Settings, String> {
    let method = match method {
        "reinforce" => Method::Reinforce,
        "baseline" => Method::Baseline,
        "ppo" => Method::Ppo,
        _ => return Err(format!("no method {method:?}")),
    };
    let task = match task {
        "balance" => Task::Balance,
        "swing" => Task::SwingUp,
        _ => return Err(format!("no task {task:?}")),
    };
    Ok(Settings::usual(method, task))
}

/// Carts that practice, and one more cart that shows what the network can do now.
#[wasm_bindgen]
pub struct PoleSchool {
    training: Training,
    show: State,
    random: Pcg32,
    trace: Trace,
}

#[wasm_bindgen]
impl PoleSchool {
    /// `method` is "reinforce", "baseline" or "ppo", and `task` is "balance" or "swing".
    #[wasm_bindgen(constructor)]
    pub fn new(method: &str, task: &str, seed: u32) -> Result<Self, String> {
        let settings = settings(method, task)?;
        let mut random = Pcg32::new(u64::from(seed) + 1000);
        Ok(Self {
            training: Training::new(settings, u64::from(seed)),
            show: settings.task.start(&mut random),
            random,
            trace: Trace::default(),
        })
    }

    /// One step of all carts, or a small part of a lesson. Returns whether the carts moved.
    pub fn advance(&mut self) -> bool {
        self.training.advance()
    }

    /// Place, angle, share of the longest episode, and 1 if it waits, for each cart.
    pub fn carts(&self) -> Vec<f32> {
        let most = self.training.settings.task.most() as f32;
        let carts = self.training.carts.iter();
        carts
            .flat_map(|cart| {
                let [place, _, angle, _] = cart.state.map(|x| x as f32);
                let waiting = f32::from(u8::from(cart.waiting));
                [place, angle, cart.age as f32 / most, waiting]
            })
            .collect()
    }

    /// Seconds of practice, all carts together.
    #[wasm_bindgen(getter)]
    pub fn seconds(&self) -> f64 {
        self.training.total as f64 * TIME
    }

    /// Steps of each cart since the last lesson.
    #[wasm_bindgen(getter)]
    pub fn collected(&self) -> usize {
        self.training.carts[0].steps.len()
    }

    /// Seconds of practice at the end of each episode and what it earned, from number `first` on.
    pub fn episodes(&self, first: usize) -> Vec<f64> {
        let episodes = self.training.episodes.get(first..).unwrap_or(&[]);
        let pair = |&(steps, earned): &(usize, f32)| [steps as f64 * TIME, f64::from(earned)];
        episodes.iter().flat_map(pair).collect()
    }

    /// Mean reward of the network over 100 new episodes.
    pub fn test(&self) -> f32 {
        let task = self.training.settings.task;
        mean_reward(&self.training.policy, task, 100, &mut Pcg32::new(77))
    }

    /// Moves the cart of the show by one step. `steer` is −1 or 1 for a reader who drives, and 0
    /// for the network. `nudge` is a sudden change of the speed in m/s. Returns the state, then the
    /// chance that the network gave to the right side, the direction, and 1 if the cart failed.
    pub fn drive(&mut self, steer: i32, nudge: f64) -> Vec<f64> {
        let chance = chance_right(&self.training.policy, self.show, &mut self.trace);
        let right = match steer {
            0 => self.random.unit_f32() < chance,
            side => side > 0,
        };
        self.show[1] += nudge.clamp(-5.0, 5.0);
        let force = if right { FORCE } else { -FORCE };
        self.show = CartPole::CLASSIC.step(self.show, force, TIME);
        let failed = self.training.settings.task.failed(self.show);
        let side = if right { 1.0 } else { -1.0 };
        let mut out = self.show.to_vec();
        out.extend([f64::from(chance), side, f64::from(u8::from(failed))]);
        out
    }

    /// Puts the cart of the show back near the middle, with its pole nearly still.
    #[wasm_bindgen(js_name = restartShow)]
    pub fn restart_show(&mut self) {
        self.show = self.training.settings.task.start(&mut self.random);
        self.show = self.show.map(|x| 0.5 * x);
        if self.training.settings.task == Task::SwingUp {
            self.show[2] = std::f64::consts::PI;
        }
    }
}

/// A half-trained network that plays one episode and then learns from this episode alone.
#[wasm_bindgen]
pub struct OneLesson {
    policy: Network,
    steps: Vec<Step>,
    returns: Vec<f32>,
    advantages: Vec<f32>,
}

#[wasm_bindgen]
impl OneLesson {
    /// The episode comes from the network of a school as it is now.
    #[wasm_bindgen(constructor)]
    pub fn new(school: &PoleSchool, seed: u32) -> Self {
        let Settings { task, discount, .. } = school.training.settings;
        let (policy, critic) = (&school.training.policy, &school.training.critic);
        let steps = episode(policy, Some(critic), task, &mut Pcg32::new(u64::from(seed)));
        let plain: Vec<Step> = steps
            .iter()
            .map(|&step| Step {
                worth: 0.0,
                ahead: 0.0,
                ..step
            })
            .collect();
        Self {
            policy: policy.clone(),
            returns: advantages(&plain, discount, 1.0),
            advantages: advantages(&steps, discount, 0.95),
            steps,
        }
    }

    /// For each step: place, angle, 1 for right or −1 for left, chance of this action, what was
    /// earned from here on, what the value network expected, and the advantage.
    pub fn steps(&self) -> Vec<f64> {
        let rows = self.steps.iter().zip(&self.returns).zip(&self.advantages);
        rows.flat_map(|((step, &earned), &advantage)| {
            let side = if step.right { 1.0 } else { -1.0 };
            [
                step.state[0],
                step.state[2],
                side,
                f64::from(step.chance),
                f64::from(earned),
                f64::from(step.worth),
                f64::from(advantage),
            ]
        })
        .collect()
    }

    /// Learns from the episode with one step of this length. The weights of the actions are the
    /// advantages, or everything that was earned after them. Returns how the chance of each action
    /// changed.
    pub fn learn(&self, with_advantages: bool, length: f32) -> Vec<f32> {
        let weights = if with_advantages {
            &self.advantages
        } else {
            &self.returns
        };
        let mut trace = Trace::default();
        let mut slopes = vec![0.0; self.policy.weights.len()];
        let examples = self.steps.iter().zip(weights.iter().copied());
        total_gain(
            &self.policy,
            examples,
            f32::INFINITY,
            &mut trace,
            &mut slopes,
        );
        let policy = moved(&self.policy, &slopes, length);
        let steps = self.steps.iter();
        steps
            .map(|step| {
                let right = chance_right(&policy, step.state, &mut trace);
                if step.right {
                    right - step.chance
                } else {
                    1.0 - right - step.chance
                }
            })
            .collect()
    }
}

/// The network after a step of this length along the slopes.
fn moved(policy: &Network, slopes: &[f32], length: f32) -> Network {
    let size = slopes.iter().map(|s| s * s).sum::<f32>().sqrt().max(1e-12);
    let mut policy = policy.clone();
    for (weight, slope) in policy.weights.iter_mut().zip(slopes) {
        *weight += length * slope / size;
    }
    policy
}

/// Walks along the slope that one round of experience gives, and compares what the round promises
/// with what really happens.
#[wasm_bindgen]
pub struct StepLength {
    policy: Network,
    task: Task,
    clip: f32,
    steps: Vec<Step>,
    weights: Vec<f32>,
    slopes: Vec<f32>,
}

#[wasm_bindgen]
impl StepLength {
    /// Takes the network of a school, and what its carts did since the last lesson.
    #[wasm_bindgen(constructor)]
    pub fn new(school: &PoleSchool) -> Self {
        let Settings {
            task,
            discount,
            blend,
            clip,
            ..
        } = school.training.settings;
        let mut steps = Vec::new();
        let mut weights = Vec::new();
        for cart in &school.training.carts {
            weights.extend(advantages(&cart.steps, discount, blend));
            steps.extend_from_slice(&cart.steps);
        }
        let policy = school.training.policy.clone();
        let mut slopes = vec![0.0; policy.weights.len()];
        let examples = steps.iter().zip(weights.iter().copied());
        let mut trace = Trace::default();
        total_gain(&policy, examples, f32::INFINITY, &mut trace, &mut slopes);
        Self {
            policy,
            task,
            clip,
            steps,
            weights,
            slopes,
        }
    }

    /// The promised gain per step without and with clipping, and the share of the actions that do
    /// not pull any more, after a step of this length.
    pub fn promise(&self, length: f32) -> Vec<f32> {
        let policy = moved(&self.policy, &self.slopes, length);
        let mut trace = Trace::default();
        let mut slopes = vec![0.0; self.slopes.len()];
        let mut mean = |clip: f32| {
            let examples = self.steps.iter().zip(self.weights.iter().copied());
            let sum = total_gain(&policy, examples, clip, &mut trace, &mut slopes);
            (sum - self.weights.iter().sum::<f32>()) / self.steps.len().max(1) as f32
        };
        let (plain, clipped) = (mean(f32::INFINITY), mean(self.clip));
        let still = self
            .steps
            .iter()
            .zip(&self.weights)
            .filter(|(step, weight)| {
                let output = policy.run(&senses(step.state), &mut trace)[0];
                gain(output, step, **weight, self.clip).1 == 0.0
            });
        vec![
            plain,
            clipped,
            still.count() as f32 / self.steps.len().max(1) as f32,
        ]
    }

    /// What the network really earns per episode after a step of this length. Each seed gives other
    /// episodes.
    pub fn real(&self, length: f32, episodes: usize, seed: u32) -> f32 {
        let policy = moved(&self.policy, &self.slopes, length);
        mean_reward(
            &policy,
            self.task,
            episodes.clamp(1, 1000),
            &mut Pcg32::new(u64::from(seed)),
        )
    }
}

/// The reward on the line of the darts: two hills on a plain.
fn hills(place: f64) -> f64 {
    let hill = |middle: f64, width: f64| (-0.5 * ((place - middle) / width).powi(2)).exp();
    10.0 + 6.0 * hill(1.6, 0.8) + 2.5 * hill(-2.4, 0.6)
}

/// The reward at `count` places from `low` to `high`.
#[wasm_bindgen(js_name = dartRewards)]
pub fn dart_rewards(low: f64, high: f64, count: usize) -> Vec<f64> {
    let last = count.clamp(2, 10_000) - 1;
    (0..=last)
        .map(|i| hills(low + (high - low) * i as f64 / last as f64))
        .collect()
}

/// Mean reward and its exact slope for an aim.
#[wasm_bindgen(js_name = dartSlope)]
pub fn dart_slope(aim: f64, spread: f64) -> Vec<f64> {
    let (mean, slope) = exact(hills, aim, spread.max(1e-3));
    vec![mean, slope]
}

/// Throws darts. Returns place, reward and pull for each.
#[wasm_bindgen(js_name = throwDarts)]
pub fn throw_darts(aim: f64, spread: f64, baseline: f64, count: usize, seed: u32) -> Vec<f64> {
    let mut random = Pcg32::new(u64::from(seed));
    let spread = spread.max(1e-3);
    throws(
        hills,
        aim,
        spread,
        baseline,
        count.min(100_000),
        &mut random,
    )
    .iter()
    .flat_map(|dart| [dart.place, dart.reward, dart.pull])
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A school after some practice, in the middle of a round.
    fn school(method: &str, task: &str, seconds: f64) -> PoleSchool {
        let mut school = PoleSchool::new(method, task, 3).unwrap();
        while school.seconds() < seconds || school.collected() < 60 {
            school.advance();
        }
        school
    }

    #[test]
    fn every_school_runs_and_shows_finite_numbers() {
        for method in ["reinforce", "baseline", "ppo"] {
            for task in ["balance", "swing"] {
                let mut school = school(method, task, 60.0);
                let carts = school.carts();
                assert_eq!(carts.len(), 4 * 16);
                assert!(carts.iter().all(|number| number.is_finite()));
                let episodes = school.episodes(0);
                assert!(episodes.iter().all(|number| number.is_finite()));
                assert_eq!(school.episodes(1)[..], episodes[2..]);
                for step in 0..200 {
                    let steer = [-1, 0, 1][step % 3];
                    let out = school.drive(steer, if step % 50 == 0 { 9.0 } else { 0.0 });
                    assert!(out.iter().all(|number| number.is_finite()));
                    assert!(steer == 0 || out[5] == f64::from(steer));
                    if out[6] == 1.0 {
                        school.restart_show();
                    }
                }
            }
        }
        assert!(PoleSchool::new("magic", "balance", 1).is_err());
        assert!(PoleSchool::new("ppo", "magic", 1).is_err());
    }

    #[test]
    fn one_lesson_blames_the_actions_before_the_fall() {
        let school = school("ppo", "balance", 100.0);
        let lesson = OneLesson::new(&school, 1);
        let flat = lesson.steps();
        let rows = flat.as_chunks::<7>().0;
        let last = rows.last().unwrap();
        assert_eq!(last[4], 1.0, "only its own reward is left");
        assert!(last[6] < 0.0, "the value network expected more");
        assert!(lesson.learn(true, 0.0).iter().all(|c| c.abs() < 1e-6));
        let changes = lesson.learn(true, 0.3);
        assert_eq!(changes.len(), rows.len());
        // All changes together go into the direction of the weights.
        let gain: f64 = changes
            .iter()
            .zip(rows)
            .map(|(change, row)| f64::from(*change) / row[3] * row[6])
            .sum();
        assert!(gain > 0.0, "{gain}");
    }

    #[test]
    fn a_large_step_breaks_what_the_round_promises() {
        let mut broken = 0;
        for seed in 1..=4 {
            let mut school = PoleSchool::new("ppo", "balance", seed).unwrap();
            while school.seconds() < 200.0 || school.collected() < 60 {
                school.advance();
            }
            let step = StepLength::new(&school);
            let start = step.promise(0.0);
            assert!(start[0].abs() < 1e-4 && start[1].abs() < 1e-4, "{start:?}");
            assert_eq!(start[2], 0.0);
            let far = step.promise(8.0);
            assert!(far[1] < far[0] && far[1] < 0.0 && far[2] > 0.1, "{far:?}");
            broken += u32::from(step.real(8.0, 20, 1) < 0.5 * step.real(0.0, 20, 1));
        }
        // Luck decides how far a network can go, but nearly none survives this.
        assert!(broken >= 3, "{broken} of 4");
    }

    #[test]
    fn darts_measure_the_slope() {
        let [mean, slope] = dart_slope(-0.4, 0.7)[..] else {
            panic!("two numbers");
        };
        let darts = throw_darts(-0.4, 0.7, mean, 100_000, 1);
        let pull = darts.iter().skip(2).step_by(3).sum::<f64>() / 100_000.0;
        assert!((pull - slope).abs() < 0.05, "{pull} {slope}");
        assert_eq!(dart_rewards(-5.0, 5.0, 11).len(), 11);
        assert!(
            throw_darts(0.0, 0.0, 0.0, 5, 1)
                .iter()
                .all(|x| x.is_finite())
        );
    }
}
