//! Policy gradients: a network learns to act, from the sum of its rewards.
//!
//! The network gets the state of the robot and answers with a chance for each action. Actions are
//! drawn by these chances. Afterwards, the actions that went better than expected get more likely,
//! and the others less. Nobody has to know the equations of the robot for that.
//!
//! Three versions share the code. REINFORCE weights each action with everything that was earned
//! after it. With a baseline, a second network guesses what a state is worth, and only the
//! difference counts, so there is less noise. PPO uses each experience several times, and it stops
//! pushing an action as soon as its chance has changed by a fifth.
//!
//! The robot is the pole on a cart, with a motor that only knows full force to the left or right.
//!
//! Sources:
//! - R. Williams, "Simple statistical gradient-following algorithms for connectionist reinforcement
//!   learning", Machine Learning 8, 1992, for REINFORCE and the baseline.
//! - J. Schulman et al., "High-Dimensional Continuous Control Using Generalized Advantage
//!   Estimation", 2015, for [`advantages`].
//! - J. Schulman et al., "Proximal Policy Optimization Algorithms", 2017, equation 7 for [`gain`].

use super::cart_pole::{CartPole, State};
use super::network::{Network, Trace};
use crate::language::adam::{AdamW, limit_length};
use crate::more_statistic::Pcg32;

/// Seconds between two decisions.
pub const TIME: f64 = 0.02;
/// The force of the motor in newtons, to the left or to the right.
pub const FORCE: f64 = 10.0;
/// The value network answers in units of this many rewards, because networks work best with numbers
/// around 1.
pub const SCALE: f32 = 25.0;
/// Steps of each cart between two lessons of PPO.
const ROUND: usize = 64;
/// Steps that are averaged for one change of the weights.
const BATCH: usize = 256;

/// What the cart should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// Keep a standing pole up. Each step earns 1, until the pole falls or the track ends.
    Balance,
    /// Bring a hanging pole up. A step earns 1 if the pole stands and 0 if it hangs.
    SwingUp,
}

impl Task {
    /// Longest episode in steps: 10 seconds of balance, or 5 seconds to swing up.
    #[must_use]
    pub fn most(self) -> usize {
        match self {
            Self::Balance => 500,
            Self::SwingUp => 250,
        }
    }

    /// A random state to start from.
    pub fn start(self, random: &mut Pcg32) -> State {
        let (middle, wide) = match self {
            Self::Balance => (0.0, [1.0, 0.4, 0.1, 0.4]),
            Self::SwingUp => (std::f64::consts::PI, [0.5, 0.1, 0.3, 0.3]),
        };
        let mut state = wide.map(|most| most * (2.0 * random.unit() - 1.0));
        state[2] += middle;
        state
    }

    /// Whether the episode has to end here.
    #[must_use]
    pub fn failed(self, state: State) -> bool {
        match self {
            Self::Balance => CartPole::failed(state),
            Self::SwingUp => state[0].abs() > CartPole::TRACK,
        }
    }

    /// What a step into this state earns.
    #[must_use]
    pub fn reward(self, state: State) -> f32 {
        match self {
            Self::Balance => 1.0,
            Self::SwingUp => 0.5 + 0.5 * state[2].cos() as f32,
        }
    }

    /// Sizes of the layers. To swing up needs a larger network than to balance.
    fn layers(self) -> &'static [usize] {
        match self {
            Self::Balance => &[5, 16, 1],
            Self::SwingUp => &[5, 32, 32, 1],
        }
    }
}

/// The three versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Weight each action with the rewards after it.
    Reinforce,
    /// Weight it with the rewards after it, minus what a second network expected.
    Baseline,
    /// The same with a mix of measured and expected rewards, small rounds, and several passes over
    /// the same experience, held back by clipping.
    Ppo,
}

/// How to learn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The version.
    pub method: Method,
    /// What the cart should do.
    pub task: Task,
    /// Carts that practice at the same time, all with the same network.
    pub carts: usize,
    /// About how far a weight moves in one change.
    pub rate: f32,
    /// What a reward is worth one step later. Books call it γ.
    pub discount: f32,
    /// How far ahead the measured rewards count before the value network takes over. Books call it
    /// λ. At 1, only measured rewards count.
    pub blend: f32,
    /// An action stops pulling if its chance has changed by this part. Books call it ε.
    pub clip: f32,
    /// How often each step of experience is used. Without clipping, this is only for the value
    /// network. The policy uses it once.
    pub passes: usize,
}

impl Settings {
    /// Settings that work for the pole.
    #[must_use]
    pub fn usual(method: Method, task: Task) -> Self {
        let ppo = method == Method::Ppo;
        Self {
            method,
            task,
            carts: 16,
            rate: match task {
                Task::Balance => 0.03,
                Task::SwingUp => 0.003,
            },
            discount: 0.99,
            blend: if ppo { 0.95 } else { 1.0 },
            clip: if ppo { 0.2 } else { f32::INFINITY },
            passes: match method {
                Method::Reinforce => 1,
                Method::Baseline => 5,
                Method::Ppo => 4,
            },
        }
    }
}

/// One step of a cart, as it is remembered for the lesson.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Where the cart was.
    pub state: State,
    /// Whether it pushed to the right.
    pub right: bool,
    /// How likely the action was when it was chosen.
    pub chance: f32,
    /// What it earned.
    pub reward: f32,
    /// What the value network expected from this state on, or 0 without one.
    pub worth: f32,
    /// The same for the next state. It is 0 if the cart failed, because nothing comes after that.
    pub ahead: f32,
    /// Whether the episode ended with this step.
    pub last: bool,
}

/// The numbers that a network sees, all of a similar size. The angle enters as sine and cosine, so
/// that a full turn changes nothing.
#[must_use]
pub fn senses([place, speed, angle, turning]: State) -> [f32; 5] {
    let (sin, cos) = angle.sin_cos();
    [
        place / CartPole::TRACK,
        speed / 2.0,
        sin,
        cos,
        turning / 3.0,
    ]
    .map(|x| x as f32)
}

/// Turns the output of the network into a chance between 0 and 1.
fn chance(output: f32) -> f32 {
    1.0 / (1.0 + (-output).exp())
}

/// How likely the policy pushes to the right in this state.
pub fn chance_right(policy: &Network, state: State, trace: &mut Trace) -> f32 {
    chance(policy.run(&senses(state), trace)[0])
}

/// Draws an action, takes one step, and remembers what happened. The second result is the new state.
/// The critic is the value network, if there is one.
pub fn act(
    policy: &Network,
    critic: Option<&Network>,
    task: Task,
    state: State,
    random: &mut Pcg32,
    trace: &mut Trace,
) -> (Step, State) {
    let to_right = chance_right(policy, state, trace);
    let right = random.unit_f32() < to_right;
    let next = CartPole::CLASSIC.step(state, if right { FORCE } else { -FORCE }, TIME);
    let last = task.failed(next);
    let mut worth =
        |state| critic.map_or(0.0, |critic| SCALE * critic.run(&senses(state), trace)[0]);
    let step = Step {
        state,
        right,
        chance: if right { to_right } else { 1.0 - to_right },
        reward: task.reward(next),
        worth: worth(state),
        ahead: if last { 0.0 } else { worth(next) },
        last,
    };
    (step, next)
}

/// Plays one episode from a random start.
pub fn episode(
    policy: &Network,
    critic: Option<&Network>,
    task: Task,
    random: &mut Pcg32,
) -> Vec<Step> {
    let mut trace = Trace::default();
    let mut state = task.start(random);
    let mut steps: Vec<Step> = Vec::new();
    while steps.len() < task.most() && !steps.last().is_some_and(|step| step.last) {
        let (step, next) = act(policy, critic, task, state, random, &mut trace);
        steps.push(step);
        state = next;
    }
    steps
}

/// How much better each step went than expected (generalized advantage estimation).
///
/// The surprise of one step is its reward, plus the worth of the next state, minus the worth of
/// this state. A step gets the credit for its own surprise and for the later ones, which count less
/// and less by `discount · blend`.
///
/// # Examples
///
/// ```
/// use algorithms::learning::policy_gradient::{Step, advantages};
///
/// // Without a value network, the result is what was earned from each step on.
/// let step = Step {
///     state: [0.0; 4],
///     right: true,
///     chance: 0.5,
///     reward: 1.0,
///     worth: 0.0,
///     ahead: 0.0,
///     last: false,
/// };
/// assert_eq!(advantages(&[step; 3], 0.5, 1.0), [1.75, 1.5, 1.0]);
/// ```
#[must_use]
pub fn advantages(steps: &[Step], discount: f32, blend: f32) -> Vec<f32> {
    let mut out = vec![0.0; steps.len()];
    let mut later = 0.0;
    for (out, step) in out.iter_mut().zip(steps).rev() {
        if step.last {
            later = 0.0;
        }
        let surprise = step.reward + discount * step.ahead - step.worth;
        later = surprise + discount * blend * later;
        *out = later;
    }
    out
}

/// What a remembered step adds to the goal of PPO, and how that changes with the output of the
/// network. `weight` says how good the action was.
///
/// The gain is the weight times the ratio between the new and the old chance of the action. It does
/// not grow any more once the ratio is outside of 1 ± `clip` on the good side, so there is no reason
/// to go on. Right after the experience, the ratio is 1. Then the slope is the one of REINFORCE.
#[must_use]
pub fn gain(output: f32, step: &Step, weight: f32, clip: f32) -> (f32, f32) {
    let right = chance(output);
    let ratio = if step.right { right } else { 1.0 - right } / step.chance;
    let enough = if weight > 0.0 {
        ratio > 1.0 + clip
    } else {
        ratio < 1.0 - clip
    };
    if enough {
        (weight * ratio.clamp(1.0 - clip, 1.0 + clip), 0.0)
    } else {
        // The logarithm of a chance changes by this much with the output.
        let push = f32::from(u8::from(step.right)) - right;
        (weight * ratio, weight * ratio * push)
    }
}

/// Adds up the [`gain`] of many steps with their weights, and adds to `slopes` how the sum changes
/// with each weight of the network.
pub fn total_gain<'a>(
    policy: &Network,
    steps: impl Iterator<Item = (&'a Step, f32)>,
    clip: f32,
    trace: &mut Trace,
    slopes: &mut [f32],
) -> f32 {
    let mut sum = 0.0;
    for (step, weight) in steps {
        let output = policy.run(&senses(step.state), trace)[0];
        let (gained, slope) = gain(output, step, weight, clip);
        policy.back(trace, &[slope], slopes);
        sum += gained;
    }
    sum
}

/// One of the carts that practice.
#[derive(Debug, Clone, PartialEq)]
pub struct Cart {
    /// Where it is now.
    pub state: State,
    /// Steps since the start of the episode.
    pub age: usize,
    /// What the episode earned so far.
    pub earned: f32,
    /// Whether it waits for the others, because its episode is over.
    pub waiting: bool,
    /// What it did since the last lesson.
    pub steps: Vec<Step>,
}

impl Cart {
    fn new(task: Task, random: &mut Pcg32) -> Self {
        Self {
            state: task.start(random),
            age: 0,
            earned: 0.0,
            waiting: false,
            steps: Vec::new(),
        }
    }

    /// Begins a new episode and keeps what happened before.
    fn restart(&mut self, task: Task, random: &mut Pcg32) {
        self.state = task.start(random);
        (self.age, self.earned, self.waiting) = (0, 0.0, false);
    }
}

/// A step with what the lesson makes of it.
#[derive(Debug, Clone, Copy)]
struct Example {
    step: Step,
    /// How good the action was.
    weight: f32,
    /// What the value network should have said.
    target: f32,
}

/// Changes the weights with slopes that were added up, and starts a new sum. `part` turns the sum
/// into a mean.
fn change(network: &mut Network, steps: &mut AdamW, slopes: &mut [f32], part: f32, rate: f32) {
    slopes.iter_mut().for_each(|slope| *slope *= part);
    limit_length(slopes, 0.5);
    steps.update(&mut network.weights, slopes, rate);
    slopes.fill(0.0);
}

/// Carts that practice, and the networks that learn from them.
///
/// # Examples
///
/// ```no_run
/// use algorithms::more_statistic::Pcg32;
/// use algorithms::learning::policy_gradient::{Method, Settings, Task, Training, mean_reward};
///
/// let mut training = Training::new(Settings::usual(Method::Ppo, Task::Balance), 1);
/// while training.total < 40_000 {
///     training.advance();
/// }
/// // It keeps the pole up for almost all of the 500 steps.
/// assert!(mean_reward(&training.policy, Task::Balance, 100, &mut Pcg32::new(2)) > 475.0);
/// ```
#[derive(Debug, Clone)]
pub struct Training {
    /// How it learns.
    pub settings: Settings,
    /// The network that acts.
    pub policy: Network,
    /// The network that guesses what a state is worth.
    pub critic: Network,
    /// The carts.
    pub carts: Vec<Cart>,
    /// Steps of all carts so far.
    pub total: usize,
    /// For each finished episode, the steps of all carts until then, and what it earned.
    pub episodes: Vec<(usize, f32)>,
    policy_steps: AdamW,
    critic_steps: AdamW,
    lesson: Vec<Example>,
    /// Passes over the lesson that are left, and the next example of this pass.
    passes: usize,
    next: usize,
    first_pass: bool,
    policy_slopes: Vec<f32>,
    critic_slopes: Vec<f32>,
    trace: Trace,
    random: Pcg32,
}

impl Training {
    /// Starts with networks that know nothing.
    #[must_use]
    pub fn new(settings: Settings, seed: u64) -> Self {
        let mut random = Pcg32::new(seed);
        let layers = settings.task.layers();
        // Without an opinion at the start, both directions are equally likely.
        let policy = Network::new(layers, 0.01, &mut random);
        let critic = Network::new(layers, 1.0, &mut random);
        let steps = |network: &Network| {
            let mut steps = AdamW::new(network.weights.len());
            steps.decay = 0.0;
            steps
        };
        Self {
            settings,
            carts: (0..settings.carts)
                .map(|_| Cart::new(settings.task, &mut random))
                .collect(),
            total: 0,
            episodes: Vec::new(),
            policy_steps: steps(&policy),
            critic_steps: steps(&critic),
            policy_slopes: vec![0.0; policy.weights.len()],
            critic_slopes: vec![0.0; critic.weights.len()],
            policy,
            critic,
            lesson: Vec::new(),
            passes: 0,
            next: 0,
            first_pass: true,
            trace: Trace::default(),
            random,
        }
    }

    /// Does a small piece of work: one step of every cart, or one part of a lesson. Returns whether
    /// the carts moved.
    pub fn advance(&mut self) -> bool {
        if self.passes > 0 {
            self.study();
            return false;
        }
        self.drive();
        let ready = match self.settings.method {
            Method::Ppo => self.carts[0].steps.len() >= ROUND,
            // The rewards after an action are only known when the episode is over.
            _ => self.carts.iter().all(|cart| cart.waiting),
        };
        if ready {
            self.prepare();
        }
        true
    }

    /// Every cart that does not wait takes one step.
    fn drive(&mut self) {
        let Settings { method, task, .. } = self.settings;
        let critic = (method != Method::Reinforce).then_some(&self.critic);
        for cart in self.carts.iter_mut().filter(|cart| !cart.waiting) {
            let (random, trace) = (&mut self.random, &mut self.trace);
            let (mut step, next) = act(&self.policy, critic, task, cart.state, random, trace);
            cart.state = next;
            cart.age += 1;
            cart.earned += step.reward;
            step.last |= cart.age >= task.most();
            cart.steps.push(step);
            self.total += 1;
            if step.last {
                self.episodes.push((self.total, cart.earned));
                cart.waiting = true;
                if method == Method::Ppo {
                    cart.restart(task, random);
                }
            }
        }
    }

    /// Makes a lesson of what the carts did.
    fn prepare(&mut self) {
        let Settings {
            discount,
            blend,
            passes,
            ..
        } = self.settings;
        self.lesson.clear();
        for cart in &mut self.carts {
            let weights = advantages(&cart.steps, discount, blend);
            for (step, weight) in cart.steps.drain(..).zip(weights) {
                let target = step.worth + weight;
                self.lesson.push(Example {
                    step,
                    weight,
                    target,
                });
            }
        }
        // Only the direction of the weights matters, not their size.
        let squares: f32 = self.lesson.iter().map(|e| e.weight * e.weight).sum();
        let size = (squares / self.lesson.len() as f32).sqrt().max(1e-6);
        self.lesson.iter_mut().for_each(|e| e.weight /= size);
        self.random.shuffle(&mut self.lesson);
        (self.passes, self.next, self.first_pass) = (passes, 0, true);
    }

    /// Learns from the next part of the lesson.
    fn study(&mut self) {
        let Settings {
            method, clip, rate, ..
        } = self.settings;
        let end = (self.next + BATCH).min(self.lesson.len());
        let part = &self.lesson[self.next..end];
        let done = end == self.lesson.len();
        // Without clipping, the policy uses its experience only once. After a change of the
        // weights, the old actions do not show any more what the new policy would do.
        if method == Method::Ppo || self.first_pass {
            let examples = part.iter().map(|example| (&example.step, example.weight));
            total_gain(
                &self.policy,
                examples,
                clip,
                &mut self.trace,
                &mut self.policy_slopes,
            );
            if method == Method::Ppo || done {
                // The optimizer walks downhill, so the slopes of the gain get a minus.
                let ppo = method == Method::Ppo;
                let count = if ppo { part.len() } else { end };
                change(
                    &mut self.policy,
                    &mut self.policy_steps,
                    &mut self.policy_slopes,
                    -1.0 / count as f32,
                    rate,
                );
            }
        }
        if method != Method::Reinforce {
            for Example { step, target, .. } in part {
                let guess = self.critic.run(&senses(step.state), &mut self.trace)[0];
                let error = guess - target / SCALE;
                self.critic
                    .back(&mut self.trace, &[error], &mut self.critic_slopes);
            }
            change(
                &mut self.critic,
                &mut self.critic_steps,
                &mut self.critic_slopes,
                1.0 / part.len() as f32,
                rate,
            );
        }
        self.next = end;
        if done {
            self.random.shuffle(&mut self.lesson);
            (self.next, self.first_pass) = (0, false);
            self.passes -= 1;
        }
        if self.passes == 0 {
            for cart in self.carts.iter_mut().filter(|cart| cart.waiting) {
                cart.restart(self.settings.task, &mut self.random);
            }
        }
    }
}

/// Mean reward of a policy per episode, over many episodes from random starts.
pub fn mean_reward(policy: &Network, task: Task, episodes: usize, random: &mut Pcg32) -> f32 {
    let steps = (0..episodes).flat_map(|_| episode(policy, None, task, random));
    steps.map(|step| step.reward).sum::<f32>() / episodes as f32
}
