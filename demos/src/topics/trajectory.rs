//! Bindings of `algorithms::optimization::trajectory` for the page about the best motion.

use algorithms::learning::cart_pole::{CartPole, State};
use algorithms::optimization::trajectory::{Plan, Round, Task, curve, flight, swing_up, toll};
use std::f64::consts::PI;
use wasm_bindgen::prelude::*;

/// Seconds of one step, for the pole and for the drone.
const TICK: f64 = 0.05;
const BEAT: f64 = 0.1;

/// Cost, worst broken limit, part of the change that was taken, and 1 if the prices went up.
fn numbers(round: Round) -> Vec<f64> {
    let raised = f64::from(u8::from(round.raised));
    vec![round.cost, round.broken, round.part, raised]
}

/// A plan that swings the pole up, and a cart that follows it.
#[wasm_bindgen]
pub struct SwingPlan {
    task: Task<4, 1, 4>,
    plan: Plan<4, 1, 4>,
    /// Gains that hold the pole up after the plan.
    hold: [f64; 4],
    cart: State,
    force: f64,
}

#[wasm_bindgen]
impl SwingPlan {
    /// The largest force in newtons, the way of the cart to each side in meters, and the time in
    /// seconds. The first guess is to do nothing.
    #[wasm_bindgen(constructor)]
    pub fn new(force: f64, track: f64, seconds: f64) -> Result<Self, String> {
        if !(force > 0.0 && track > 0.0 && (0.5..=20.0).contains(&seconds)) {
            return Err("force, track and time must be positive".into());
        }
        let hanging = [0.0, 0.0, PI, 0.0];
        let task = swing_up(CartPole::CLASSIC, force, track, TICK);
        let guess = vec![[0.0]; (seconds / TICK).round() as usize];
        // At the top, the same method finds the gains that keep the pole there: a long plan that
        // starts at the goal and pays for every step away from it.
        let mut still = swing_up(CartPole::CLASSIC, force, track, TICK);
        still.state_weight = [1.0, 0.1, 5.0, 0.1];
        still.push_weight = [0.05];
        let mut standing = Plan::new(&still, [0.0; 4], vec![[0.0]; 200]);
        standing.round(&still);
        Ok(Self {
            plan: Plan::new(&task, hanging, guess),
            task,
            hold: standing.gains[0][0],
            cart: hanging,
            force,
        })
    }

    /// One round. Returns cost, worst broken limit, part of the change, and 1 if prices went up.
    pub fn round(&mut self) -> Vec<f64> {
        numbers(self.plan.round(&self.task))
    }

    /// Place, speed, angle and turning at each moment.
    pub fn states(&self) -> Vec<f64> {
        self.plan.states.as_flattened().to_vec()
    }

    /// The force in each step.
    pub fn pushes(&self) -> Vec<f64> {
        self.plan.pushes.as_flattened().to_vec()
    }

    /// The price of the force limit in each step, positive for the limit to the right.
    pub fn prices(&self) -> Vec<f64> {
        let steps = self.plan.prices.iter().take(self.plan.pushes.len());
        steps.map(|prices| prices[0] - prices[1]).collect()
    }

    /// Puts the cart back to the start, with the pole a little away from hanging.
    pub fn restart(&mut self, away: f64) {
        self.cart = [0.0, 0.0, PI + away, 0.0];
    }

    /// Moves the cart by one step of the plan, or holds the pole up if the plan is over. With
    /// `correct`, the gains answer to every difference. `nudge` changes the speed at once, in m/s.
    /// Returns the state and the force.
    pub fn follow(&mut self, step: usize, correct: bool, nudge: f64) -> Vec<f64> {
        self.cart[1] += nudge.clamp(-5.0, 5.0);
        let force = if step < self.plan.pushes.len() {
            if correct {
                self.plan.advice(step, &self.cart)[0]
            } else {
                self.plan.pushes[step][0]
            }
        } else if correct {
            (0..4).map(|i| self.hold[i] * self.cart[i]).sum()
        } else {
            0.0
        };
        let force = force.clamp(-self.force, self.force);
        self.cart = CartPole::CLASSIC.step(self.cart, force, TICK);
        let mut out = self.cart.to_vec();
        out.push(force);
        out
    }
}

fn circles(flat: &[f64]) -> Result<[[f64; 3]; 4], String> {
    let circles: Vec<[f64; 3]> = flat.as_chunks::<3>().0.to_vec();
    circles
        .try_into()
        .map_err(|_| "four circles with three numbers each".into())
}

/// A plan for a drone among four circles.
#[wasm_bindgen]
pub struct FlightPlan {
    task: Task<4, 2, 6>,
    plan: Plan<4, 2, 6>,
}

#[wasm_bindgen]
impl FlightPlan {
    /// Four circles as x, y and radius, start and goal as four numbers, and the largest
    /// acceleration and speed. The first guess is a curve that goes `bend` meters to the left.
    #[wasm_bindgen(constructor)]
    pub fn new(
        round: &[f64],
        ends: &[f64],
        strongest: f64,
        fastest: f64,
        seconds: f64,
        bend: f64,
    ) -> Result<Self, String> {
        let &[x, y, gx, gy] = ends else {
            return Err("start and goal are four numbers".into());
        };
        if !(strongest > 0.0 && fastest > 0.0 && (1.0..=30.0).contains(&seconds)) {
            return Err("acceleration, speed and time must be positive".into());
        }
        let steps = (seconds / BEAT).round() as usize;
        let task = flight(circles(round)?, [gx, gy], strongest, fastest, BEAT);
        let guess = curve([x, y], [gx, gy], bend, steps, BEAT);
        let plan = Plan::new(&task, [x, y, 0.0, 0.0], guess);
        Ok(Self { task, plan })
    }

    /// Changes the world and keeps the pushes, so that the next rounds start from the old plan.
    pub fn change(
        &mut self,
        round: &[f64],
        ends: &[f64],
        strongest: f64,
        fastest: f64,
    ) -> Result<(), String> {
        let seconds = self.plan.pushes.len() as f64 * BEAT;
        let mut other = Self::new(round, ends, strongest, fastest, seconds, 0.0)?;
        let start = other.plan.states[0];
        other.plan = Plan::new(&other.task, start, self.plan.pushes.clone());
        *self = other;
        Ok(())
    }

    /// One round. Returns cost, worst broken limit, part of the change, and 1 if prices went up.
    pub fn round(&mut self) -> Vec<f64> {
        numbers(self.plan.round(&self.task))
    }

    /// Place and speed at each moment, four numbers each.
    pub fn states(&self) -> Vec<f64> {
        self.plan.states.as_flattened().to_vec()
    }

    /// The acceleration in each step, two numbers each.
    pub fn pushes(&self) -> Vec<f64> {
        self.plan.pushes.as_flattened().to_vec()
    }

    /// The prices of the four circles at each moment, four numbers each.
    pub fn prices(&self) -> Vec<f64> {
        let prices = self.plan.prices.iter();
        prices.flat_map(|p| [p[2], p[3], p[4], p[5]]).collect()
    }
}

/// The same method for a single number: get as close as possible to `wish`, but stay below `limit`.
/// Returns the number, its price and the penalty before each round, three numbers each.
#[wasm_bindgen(js_name = limitRounds)]
pub fn limit_rounds(wish: f64, limit: f64, penalty: f64, rounds: usize) -> Vec<f64> {
    let task: Task<1, 1, 1> = Task {
        motion: Box::new(|_, push| *push),
        limits: Box::new(move |_, push| [push[0] - limit]),
        goal: [wish],
        state_weight: [0.0],
        push_weight: [0.0],
        end_weight: [1.0],
        arrive: false,
    };
    let mut plan = Plan::new(&task, [wish], vec![[wish]]);
    plan.penalty = penalty.clamp(1e-3, 1e6);
    let mut out = Vec::new();
    for _ in 0..rounds.min(1000) {
        out.extend([plan.pushes[0][0], plan.prices[0][0], plan.penalty]);
        plan.round(&task);
    }
    out
}

/// What it costs to be over a limit by each of these amounts.
#[wasm_bindgen(js_name = limitToll)]
pub fn limit_toll(price: f64, penalty: f64, over: &[f64]) -> Vec<f64> {
    let penalty = penalty.max(1e-9);
    over.iter().map(|&x| toll(price, penalty, x)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The world that the page starts with.
    const CIRCLES: [f64; 12] = [
        -1.6, 0.5, 1.1, 1.1, -1.1, 0.95, 1.5, 1.7, 0.75, -1.2, -2.1, 0.6,
    ];
    const ENDS: [f64; 4] = [-4.3, 0.1, 4.3, 0.2];

    /// Repeats rounds as the page does. Returns cost and worst broken limit at the end.
    fn finish(mut round: impl FnMut() -> Vec<f64>) -> (f64, f64) {
        let mut last = vec![0.0; 4];
        for _ in 0..400 {
            last = round();
            if last[3] == 1.0 && last[1] <= 1e-4 {
                break;
            }
        }
        (last[0], last[1])
    }

    #[test]
    fn the_cart_follows_the_plan_only_if_it_looks() {
        let mut plan = SwingPlan::new(4.0, 0.8, 5.0).unwrap();
        let (_, broken) = finish(|| plan.round());
        assert!(broken <= 1e-4, "{broken}");
        // The end of the plan and three seconds more, with one push on the way.
        let mut angle = |correct: bool| {
            plan.restart(0.0);
            let mut worst = 0.0_f64;
            for step in 0..160 {
                let nudge = if step == 20 { 0.8 } else { 0.0 };
                let out = plan.follow(step, correct, nudge);
                assert!(out[4].abs() <= 4.0);
                if step >= 120 {
                    worst = worst.max(1.0 - out[2].cos());
                }
            }
            worst
        };
        let (looks, blind) = (angle(true), angle(false));
        assert!(looks < 0.01 && blind > 0.5, "{looks} {blind}");
    }

    #[test]
    fn every_slider_position_gives_finite_plans() {
        for force in [2.0, 15.0] {
            for track in [0.5, 2.4] {
                for seconds in [2.0, 8.0] {
                    let mut plan = SwingPlan::new(force, track, seconds).unwrap();
                    for _ in 0..12 {
                        assert!(plan.round().iter().all(|x| x.is_finite()));
                    }
                    assert!(plan.states().iter().all(|x| x.is_finite()));
                    assert_eq!(plan.prices().len(), plan.pushes().len());
                    for step in 0..plan.pushes().len() + 60 {
                        let out = plan.follow(step, true, 0.0);
                        assert!(out.iter().all(|x| x.is_finite()));
                    }
                }
            }
        }
        for (strongest, fastest) in [(0.5, 1.0), (6.0, 5.0)] {
            for (seconds, bend) in [(4.0, -4.0), (12.0, 4.0)] {
                let plan = FlightPlan::new(&CIRCLES, &ENDS, strongest, fastest, seconds, bend);
                let mut plan = plan.unwrap();
                for _ in 0..40 {
                    assert!(plan.round().iter().all(|x| x.is_finite()));
                }
                assert!(plan.states().iter().all(|x| x.is_finite()));
            }
        }
        assert!(SwingPlan::new(0.0, 1.0, 5.0).is_err());
        assert!(SwingPlan::new(1.0, 1.0, f64::NAN).is_err());
        assert!(FlightPlan::new(&CIRCLES[1..], &ENDS, 1.0, 1.0, 5.0, 0.0).is_err());
        assert!(FlightPlan::new(&CIRCLES, &ENDS[1..], 1.0, 1.0, 5.0, 0.0).is_err());
    }

    #[test]
    fn two_first_guesses_end_in_two_valleys() {
        let fly = |bend: f64| {
            let mut plan = FlightPlan::new(&CIRCLES, &ENDS, 2.0, 2.2, 6.0, bend).unwrap();
            let (cost, broken) = finish(|| plan.round());
            assert!(broken <= 1e-4, "{broken}");
            cost
        };
        let (up, down) = (fly(1.0), fly(-4.0));
        assert!((up - down).abs() > 0.5, "{up} {down}");
    }

    #[test]
    fn a_plan_survives_a_change_of_the_world() {
        let mut plan = FlightPlan::new(&CIRCLES, &ENDS, 2.0, 2.2, 6.0, 1.0).unwrap();
        finish(|| plan.round());
        let mut moved = CIRCLES;
        moved[1] += 0.3;
        plan.change(&moved, &ENDS, 2.0, 2.2).unwrap();
        let (_, broken) = finish(|| plan.round());
        assert!(broken <= 1e-4, "{broken}");
        assert_eq!(plan.states().len(), 4 * 61);
        assert_eq!(plan.prices().len(), plan.states().len());
    }

    #[test]
    fn the_price_of_a_number_becomes_the_slope_of_its_cost() {
        let flat = limit_rounds(2.5, 1.5, 1.0, 60);
        let last = flat.as_chunks::<3>().0.last().unwrap();
        assert!((last[0] - 1.5).abs() < 1e-3, "{last:?}");
        assert!((last[1] - 1.0).abs() < 1e-3, "{last:?}");
        assert_eq!(limit_toll(0.0, 2.0, &[-1.0, 3.0]), [0.0, 9.0]);
    }
}
