//! The best motion from here to there: iterative LQR with limits.
//!
//! A robot has to get to a goal with little effort, and its motor, its speed and its place have
//! limits. The unknowns are the pushes of the motor at each moment. If the motion were linear and
//! the effort a sum of squares, the best pushes would have a formula, found by walking backward
//! from the goal: this is the linear quadratic regulator (LQR). So the method takes the plan that
//! it has, replaces the world around it by a linear one, solves that, and tries the new plan in
//! the real equations. Then it starts again.
//!
//! Limits become prices. Whoever breaks one pays for it, and as long as the plan still breaks it,
//! the price goes up. In the end, the plan keeps the limit, and the price tells how much effort
//! the limit costs. This is the method of the augmented Lagrangian.
//!
//! A round costs O(steps · n³) for `n` numbers in the state, so long plans are cheap.
//!
//! Sources:
//! - Y. Tassa, T. Erez and E. Todorov, "Synthesis and Stabilization of Complex Behaviors through
//!   Online Trajectory Optimization", IROS 2012, equations 5 and 10 to 13. As there, the
//!   derivatives come from small differences, and the second derivatives of the motion are left
//!   out.
//! - T. Howell, B. Jackson and Z. Manchester, "ALTRO: A Fast Solver for Constrained Trajectory
//!   Optimization", IROS 2019, section II, for the prices of the limits. The second half of that
//!   paper, which makes the result exact to the last digits, is left out.

use crate::learning::cart_pole::CartPole;
use crate::linear::solve_in_place;

/// The state after one step, given the state and the push.
pub type Motion<const N: usize, const M: usize> = Box<dyn Fn(&[f64; N], &[f64; M]) -> [f64; N]>;

/// Numbers that must not be above zero, given the state and the push.
pub type Limits<const N: usize, const M: usize, const K: usize> =
    Box<dyn Fn(&[f64; N], &[f64; M]) -> [f64; K]>;

/// What has to be done, for a state of `N` numbers, `M` motors and `K` limits.
pub struct Task<const N: usize, const M: usize, const K: usize> {
    /// The state after one step.
    pub motion: Motion<N, M>,
    /// The limits. A number above zero is broken by that much.
    pub limits: Limits<N, M, K>,
    /// Where the motion should end.
    pub goal: [f64; N],
    /// What it costs per step to be away from the goal: half the weight times the square.
    pub state_weight: [f64; N],
    /// What it costs per step to push.
    pub push_weight: [f64; M],
    /// What it costs to be away from the goal at the end.
    pub end_weight: [f64; N],
    /// Whether the motion has to end exactly at the goal. Then the end gets prices too.
    pub arrive: bool,
}

/// What one round did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    /// The cost of the plan, without prices for broken limits.
    pub cost: f64,
    /// How far the worst limit is broken, or how far the end is from the goal if it must arrive.
    pub broken: f64,
    /// Part of the change that was taken: 1 for all of it, 0 if no part made the plan better.
    pub part: f64,
    /// Whether the plan had settled, so that the prices went up.
    pub raised: bool,
}

/// A motion as a list of states and pushes, which gets better in each round.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan<const N: usize, const M: usize, const K: usize> {
    /// The states. There is one more than there are pushes.
    pub states: Vec<[f64; N]>,
    /// The push in each step.
    pub pushes: Vec<[f64; M]>,
    /// How to change the push of a step if the state is not where the plan says.
    pub gains: Vec<[[f64; N]; M]>,
    /// The price of each limit at each state.
    pub prices: Vec<[f64; K]>,
    /// The price for missing the goal, for each number of the state.
    pub end_prices: [f64; N],
    /// How steeply the cost grows beyond a limit. It starts at 1.
    pub penalty: f64,
    /// Holds the new plan close to the old one, where the linear world is not good enough.
    caution: f64,
    /// How far limits were broken when the prices went up for the last time.
    last_broken: f64,
}

/// The cost close to one step of the plan, for small changes of the state and of the push: how it
/// starts to change, and how it bends.
struct Bowl<const N: usize, const M: usize> {
    state: [f64; N],
    push: [f64; M],
    state_state: [[f64; N]; N],
    push_push: [[f64; M]; M],
    push_state: [[f64; N]; M],
}

impl<const N: usize, const M: usize> Bowl<N, M> {
    const FLAT: Self = Self {
        state: [0.0; N],
        push: [0.0; M],
        state_state: [[0.0; N]; N],
        push_push: [[0.0; M]; M],
        push_state: [[0.0; N]; M],
    };

    /// Adds the cost of one number that depends on state and push. `slope` and `bend` say how the
    /// cost changes with the number, and the other two how the number changes.
    fn add(&mut self, slope: f64, bend: f64, by_state: &[f64; N], by_push: &[f64; M]) {
        for i in 0..N {
            self.state[i] += slope * by_state[i];
            for j in 0..N {
                self.state_state[i][j] += bend * by_state[i] * by_state[j];
            }
        }
        for i in 0..M {
            self.push[i] += slope * by_push[i];
            for j in 0..M {
                self.push_push[i][j] += bend * by_push[i] * by_push[j];
            }
            for j in 0..N {
                self.push_state[i][j] += bend * by_push[i] * by_state[j];
            }
        }
    }
}

/// The change of a plan that one walk from the end to the start proposes.
struct Change<const N: usize, const M: usize> {
    pushes: Vec<[f64; M]>,
    gains: Vec<[[f64; N]; M]>,
    /// How the cost starts to change along the proposal, and how it bends.
    slope: f64,
    bend: f64,
}

/// The mirrored matrix `a` times a vector.
fn times<const A: usize, const B: usize>(a: &[[f64; A]; B], x: &[f64; B]) -> [f64; A] {
    std::array::from_fn(|i| (0..B).map(|k| a[k][i] * x[k]).sum())
}

/// The mirrored matrix `a` times the matrix `b`.
fn product<const A: usize, const B: usize, const C: usize>(
    a: &[[f64; A]; B],
    b: &[[f64; C]; B],
) -> [[f64; C]; A] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..B).map(|k| a[k][i] * b[k][j]).sum()))
}

/// Adds a part of one matrix to another.
fn add<const A: usize, const B: usize>(to: &mut [[f64; B]; A], part: f64, m: &[[f64; B]; A]) {
    for (to, m) in to.as_flattened_mut().iter_mut().zip(m.as_flattened()) {
        *to += part * m;
    }
}

/// How each result of a function changes with each number of its input, from small differences.
fn slopes<const N: usize, const R: usize>(
    at: &[f64; N],
    function: impl Fn(&[f64; N]) -> [f64; R],
) -> [[f64; N]; R] {
    let mut out = [[0.0; N]; R];
    for i in 0..N {
        let small = 1e-5 * at[i].abs().max(1.0);
        let shifted = |by: f64| {
            let mut other = *at;
            other[i] += by;
            function(&other)
        };
        let (more, less) = (shifted(small), shifted(-small));
        for r in 0..R {
            out[r][i] = (more[r] - less[r]) / (2.0 * small);
        }
    }
    out
}

/// What being over a limit costs. The price counts for each unit, and the penalty for the square.
/// Below the limit, nothing is left to pay as soon as the price is used up.
#[must_use]
pub fn toll(price: f64, penalty: f64, limit: f64) -> f64 {
    let pull = (price + penalty * limit).max(0.0);
    (pull * pull - price * price) / (2.0 * penalty)
}

/// A one at place `i`, and zeros around it.
fn unit<const A: usize>(i: usize) -> [f64; A] {
    std::array::from_fn(|k| f64::from(u8::from(k == i)))
}

impl<const N: usize, const M: usize, const K: usize> Task<N, M, K> {
    /// The limits at each state. At the last one, nothing pushes any more.
    fn all_limits(
        &self,
        states: &[[f64; N]],
        pushes: &[[f64; M]],
    ) -> impl Iterator<Item = [f64; K]> {
        states.iter().enumerate().map(|(step, state)| {
            let push = pushes.get(step).copied().unwrap_or([0.0; M]);
            (self.limits)(state, &push)
        })
    }

    /// Effort and distance to the goal. If the motion has to arrive, the end has prices instead.
    fn cost(&self, states: &[[f64; N]], pushes: &[[f64; M]]) -> f64 {
        let half = |weight: f64, x: f64| 0.5 * weight * x * x;
        let away = |weights: &[f64; N], state: &[f64; N]| -> f64 {
            (0..N)
                .map(|i| half(weights[i], state[i] - self.goal[i]))
                .sum()
        };
        let mut sum = 0.0;
        for (state, push) in states.iter().zip(pushes) {
            sum += away(&self.state_weight, state);
            sum += (0..M)
                .map(|i| half(self.push_weight[i], push[i]))
                .sum::<f64>();
        }
        if !self.arrive {
            sum += away(&self.end_weight, &states[pushes.len()]);
        }
        sum
    }
}

impl<const N: usize, const M: usize, const K: usize> Plan<N, M, K> {
    /// Starts with a first guess of the pushes and follows them through the real motion.
    #[must_use]
    pub fn new(task: &Task<N, M, K>, start: [f64; N], guess: Vec<[f64; M]>) -> Self {
        let mut states = vec![start];
        for (step, push) in guess.iter().enumerate() {
            states.push((task.motion)(&states[step], push));
        }
        Self {
            gains: vec![[[0.0; N]; M]; guess.len()],
            prices: vec![[0.0; K]; states.len()],
            states,
            pushes: guess,
            end_prices: [0.0; N],
            penalty: 1.0,
            caution: 0.0,
            last_broken: f64::INFINITY,
        }
    }

    /// Effort and distance to the goal, without prices.
    #[must_use]
    pub fn cost(&self, task: &Task<N, M, K>) -> f64 {
        task.cost(&self.states, &self.pushes)
    }

    /// How far the worst limit is broken. If the motion has to arrive, missing the goal counts too.
    #[must_use]
    pub fn broken(&self, task: &Task<N, M, K>) -> f64 {
        let limits = task.all_limits(&self.states, &self.pushes);
        let mut worst = limits.flatten().fold(0.0, f64::max);
        if task.arrive {
            let end = &self.states[self.pushes.len()];
            for i in 0..N {
                worst = worst.max((end[i] - task.goal[i]).abs());
            }
        }
        worst
    }

    /// The weights of the end. They get steeper with the penalty if the motion has to arrive.
    fn end_weight(&self, task: &Task<N, M, K>) -> [f64; N] {
        let part = if task.arrive { self.penalty } else { 1.0 };
        task.end_weight.map(|weight| part * weight)
    }

    /// The cost with the prices.
    fn priced(&self, task: &Task<N, M, K>, states: &[[f64; N]], pushes: &[[f64; M]]) -> f64 {
        let mut sum = task.cost(states, pushes);
        for (limits, prices) in task.all_limits(states, pushes).zip(&self.prices) {
            for (limit, price) in limits.iter().zip(prices) {
                sum += toll(*price, self.penalty, *limit);
            }
        }
        if task.arrive {
            let weight = self.end_weight(task);
            for i in 0..N {
                let miss = states[pushes.len()][i] - task.goal[i];
                sum += (self.end_prices[i] + 0.5 * weight[i] * miss) * miss;
            }
        }
        sum
    }

    /// Adds the prices at one state to the bowl. Only limits that are broken, or have a price, pull.
    fn add_limits(&self, task: &Task<N, M, K>, step: usize, bowl: &mut Bowl<N, M>) {
        let state = &self.states[step];
        let push = self.pushes.get(step).copied().unwrap_or([0.0; M]);
        let limits = (task.limits)(state, &push);
        let pull = |k: usize| self.prices[step][k] + self.penalty * limits[k];
        if (0..K).all(|k| pull(k) <= 0.0) {
            return;
        }
        let by_state = slopes(state, |x| (task.limits)(x, &push));
        let by_push = slopes(&push, |u| (task.limits)(state, u));
        for k in (0..K).filter(|&k| pull(k) > 0.0) {
            bowl.add(pull(k), self.penalty, &by_state[k], &by_push[k]);
        }
    }

    /// From the end to the start: what is the best change of each push, if all later pushes change
    /// in the best way too? The world around the plan counts as linear. Returns nothing if a bowl
    /// has no lowest place.
    fn backward(&self, task: &Task<N, M, K>) -> Option<Change<N, M>> {
        let steps = self.pushes.len();
        let mut change = Change {
            pushes: vec![[0.0; M]; steps],
            gains: vec![[[0.0; N]; M]; steps],
            slope: 0.0,
            bend: 0.0,
        };
        // The cost from one state on. At first, this is only the end.
        let mut bowl = Bowl::FLAT;
        let weight = self.end_weight(task);
        for i in 0..N {
            let slope = weight[i] * (self.states[steps][i] - task.goal[i]) + self.end_prices[i];
            bowl.add(slope, weight[i], &unit(i), &[0.0; M]);
        }
        self.add_limits(task, steps, &mut bowl);

        for step in (0..steps).rev() {
            // The same bowl, seen through the motion of this step, and the costs of the step.
            let (state, push) = (&self.states[step], &self.pushes[step]);
            let by_state = slopes(state, |x| (task.motion)(x, push));
            let by_push = slopes(push, |u| (task.motion)(state, u));
            let bent = product(&bowl.state_state, &by_state);
            bowl = Bowl {
                state: times(&by_state, &bowl.state),
                push: times(&by_push, &bowl.state),
                state_state: product(&by_state, &bent),
                push_push: product(&by_push, &product(&bowl.state_state, &by_push)),
                push_state: product(&by_push, &bent),
            };
            for i in 0..N {
                let weight = task.state_weight[i];
                bowl.add(
                    weight * (state[i] - task.goal[i]),
                    weight,
                    &unit(i),
                    &[0.0; M],
                );
            }
            for i in 0..M {
                bowl.add(
                    task.push_weight[i] * push[i],
                    task.push_weight[i],
                    &[0.0; N],
                    &unit(i),
                );
            }
            self.add_limits(task, step, &mut bowl);

            // The lowest place over the push, for the state of the plan and for states nearby.
            // Caution makes the bowl steeper for pushes that lead far away from the old plan.
            let (mut steep, mut mixed) = (bowl.push_push, bowl.push_state);
            add(&mut steep, self.caution, &product(&by_push, &by_push));
            add(&mut mixed, self.caution, &product(&by_push, &by_state));
            let lowest = |mut right: [f64; M]| {
                let mut matrix = steep;
                solve_in_place(matrix.as_flattened_mut(), &mut right).ok()?;
                let finite = right.iter().all(|x| x.is_finite());
                finite.then(|| right.map(|x| -x))
            };
            let better = lowest(bowl.push)?;
            let mut gain = [[0.0; N]; M];
            for j in 0..N {
                let column = lowest(std::array::from_fn(|i| mixed[i][j]))?;
                (0..M).for_each(|i| gain[i][j] = column[i]);
            }

            // The step before only has to know the bowl over the state, because the push follows.
            let pull = times(&bowl.push_push, &better);
            for i in 0..M {
                change.slope += better[i] * bowl.push[i];
                change.bend += better[i] * pull[i];
            }
            let both = std::array::from_fn(|i| pull[i] + bowl.push[i]);
            let (own, cross) = (times(&gain, &both), times(&bowl.push_state, &better));
            (0..N).for_each(|i| bowl.state[i] += own[i] + cross[i]);
            let own = product(&gain, &product(&bowl.push_push, &gain));
            add(&mut bowl.state_state, 1.0, &own);
            add(
                &mut bowl.state_state,
                1.0,
                &product(&gain, &bowl.push_state),
            );
            add(
                &mut bowl.state_state,
                1.0,
                &product(&bowl.push_state, &gain),
            );
            (change.pushes[step], change.gains[step]) = (better, gain);
        }
        Some(change)
    }

    /// The push that the plan advises in a step, if the state is not exactly where it should be.
    #[must_use]
    pub fn advice(&self, step: usize, state: &[f64; N]) -> [f64; M] {
        corrected(
            &self.pushes[step],
            &self.gains[step],
            &self.states[step],
            state,
        )
    }

    /// From the start to the end: tries a part of the change in the real motion. The gains correct
    /// the pushes on the way, because the states are not where the linear world expected them.
    fn forward(&self, task: &Task<N, M, K>, change: &Change<N, M>, part: f64) -> Path<N, M> {
        let mut states = vec![self.states[0]];
        let mut pushes = Vec::with_capacity(self.pushes.len());
        for step in 0..self.pushes.len() {
            let push =
                std::array::from_fn(|i| self.pushes[step][i] + part * change.pushes[step][i]);
            let push = corrected(
                &push,
                &change.gains[step],
                &self.states[step],
                &states[step],
            );
            states.push((task.motion)(&states[step], &push));
            pushes.push(push);
        }
        (states, pushes)
    }

    /// One round: a walk back, a walk forward, and higher prices if the plan has settled.
    pub fn round(&mut self, task: &Task<N, M, K>) -> Round {
        let before = self.priced(task, &self.states, &self.pushes);
        let (mut taken, mut won) = (0.0, 0.0);
        if let Some(change) = self.backward(task) {
            // Try the whole change first, then a half, a quarter and so on, until the real motion
            // gets better too.
            let mut part = 1.0;
            while taken == 0.0 && part > 1e-3 {
                let promised = -(part * change.slope + 0.5 * part * part * change.bend);
                let (states, pushes) = self.forward(task, &change, part);
                let better = before - self.priced(task, &states, &pushes);
                if promised >= 0.0 && better >= 1e-4 * promised {
                    (self.states, self.pushes) = (states, pushes);
                    (taken, won) = (part, better);
                }
                part *= 0.5;
            }
            if taken > 0.0 {
                self.gains = change.gains;
            }
        }
        // Less caution after a good round, and much more if nothing helped.
        self.caution = if taken == 0.0 {
            (10.0 * self.caution).max(1e-3)
        } else if self.caution > 1e-6 {
            0.2 * self.caution
        } else {
            0.0
        };
        let settled = taken > 0.0 && won <= 1e-4 * (1.0 + before.abs());
        let round = Round {
            cost: self.cost(task),
            broken: self.broken(task),
            part: taken,
            raised: settled || self.caution > 1e6,
        };
        if round.raised {
            self.raise(task, round.broken);
        }
        round
    }

    /// Sets each price to what the plan pays now for its last step over the limit. If that did not
    /// help enough since the last time, the cost beyond the limits gets steeper too.
    fn raise(&mut self, task: &Task<N, M, K>, broken: f64) {
        let limits = task.all_limits(&self.states, &self.pushes);
        for (prices, limits) in self.prices.iter_mut().zip(limits) {
            for (price, limit) in prices.iter_mut().zip(limits) {
                *price = (*price + self.penalty * limit).max(0.0);
            }
        }
        if task.arrive {
            let weight = self.end_weight(task);
            for i in 0..N {
                let miss = self.states[self.pushes.len()][i] - task.goal[i];
                self.end_prices[i] += weight[i] * miss;
            }
        }
        if broken > 0.25 * self.last_broken {
            self.penalty = (5.0 * self.penalty).min(1e6);
        }
        (self.last_broken, self.caution) = (broken, 0.0);
    }

    /// Rounds until the plan has settled and breaks no limit by more than `tolerance`, or `most`
    /// rounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::learning::cart_pole::CartPole;
    /// use algorithms::optimization::trajectory::{Plan, swing_up};
    ///
    /// // The pole hangs. Bring it up within 5 seconds, with at most 5 newtons.
    /// let hanging = [0.0, 0.0, std::f64::consts::PI, 0.0];
    /// let task = swing_up(CartPole::CLASSIC, 5.0, 2.0, 0.05);
    /// let mut plan = Plan::new(&task, hanging, vec![[0.0]; 100]);
    /// plan.solve(&task, 1e-4, 300);
    ///
    /// assert!(plan.states[100].iter().all(|x| x.abs() < 1e-3));
    /// assert!(plan.pushes.iter().all(|push| push[0].abs() < 5.001));
    /// ```
    pub fn solve(&mut self, task: &Task<N, M, K>, tolerance: f64, most: usize) -> Vec<Round> {
        let mut rounds = Vec::new();
        while rounds.len() < most {
            let round = self.round(task);
            rounds.push(round);
            if round.raised && round.broken <= tolerance {
                break;
            }
        }
        rounds
    }
}

/// The states and the pushes of a motion.
type Path<const N: usize, const M: usize> = (Vec<[f64; N]>, Vec<[f64; M]>);

/// A push plus what the gains add, because the state is not where the plan expected it.
fn corrected<const N: usize, const M: usize>(
    push: &[f64; M],
    gain: &[[f64; N]; M],
    planned: &[f64; N],
    state: &[f64; N],
) -> [f64; M] {
    let more = |i: usize| -> f64 { (0..N).map(|j| gain[i][j] * (state[j] - planned[j])).sum() };
    std::array::from_fn(|i| push[i] + more(i))
}

/// Brings a hanging pole up, and the cart back to the middle, with little force.
///
/// The limits are the force to the right and to the left in newtons, and the way of the cart to
/// the right and to the left in meters. A step takes `time` seconds.
#[must_use]
pub fn swing_up(cart: CartPole, force: f64, track: f64, time: f64) -> Task<4, 1, 4> {
    Task {
        motion: Box::new(move |state, push| cart.step(*state, push[0], time)),
        limits: Box::new(move |state, push| {
            [
                push[0] - force,
                -push[0] - force,
                state[0] - track,
                -state[0] - track,
            ]
        }),
        goal: [0.0; 4],
        state_weight: [0.0; 4],
        push_weight: [time],
        end_weight: [10.0, 1.0, 10.0, 1.0],
        arrive: true,
    }
}

/// Pushes that lead smoothly from a place at rest to another one, in a curve that goes `bend` meters
/// to the left of the straight line, or to the right if it is negative. A first guess for
/// [`flight`].
#[must_use]
pub fn curve(from: [f64; 2], to: [f64; 2], bend: f64, steps: usize, time: f64) -> Vec<[f64; 2]> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy).max(1e-9);
    let whole = steps as f64 * time;
    let push = |step: usize| {
        // Second derivatives of 3t² - 2t³ for the way ahead, and of 16t²(1 - t)² for the bend.
        let t = (step as f64 + 0.5) / steps as f64;
        let ahead = (6.0 - 12.0 * t) / (whole * whole);
        let aside = bend * 32.0 * (1.0 - 6.0 * t + 6.0 * t * t) / (whole * whole * length);
        [ahead * dx - aside * dy, ahead * dy + aside * dx]
    };
    (0..steps).map(push).collect()
}

/// Flies a drone to a goal, seen from above, around four circles. The state is the place and the
/// speed, both in two directions, and the motors set the acceleration.
///
/// The limits are the acceleration in m/s², the speed in m/s, and the distance to the edge of each
/// circle, which is given as its middle and its radius.
#[must_use]
pub fn flight(
    circles: [[f64; 3]; 4],
    goal: [f64; 2],
    strongest: f64,
    fastest: f64,
    time: f64,
) -> Task<4, 2, 6> {
    let half = 0.5 * time * time;
    Task {
        motion: Box::new(move |&[x, y, vx, vy], &[ax, ay]| {
            [
                x + time * vx + half * ax,
                y + time * vy + half * ay,
                vx + time * ax,
                vy + time * ay,
            ]
        }),
        limits: Box::new(move |&[x, y, vx, vy], &[ax, ay]| {
            let [a, b, c, d] = circles.map(|[cx, cy, radius]| radius - (x - cx).hypot(y - cy));
            [ax.hypot(ay) - strongest, vx.hypot(vy) - fastest, a, b, c, d]
        }),
        goal: [goal[0], goal[1], 0.0, 0.0],
        state_weight: [0.0; 4],
        push_weight: [time; 2],
        end_weight: [1.0; 4],
        arrive: true,
    }
}
