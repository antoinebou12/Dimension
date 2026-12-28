use algorithms::learning::cart_pole::CartPole;
use algorithms::learning::network::{Network, Trace};
use algorithms::learning::policy_gradient::{
    FORCE, Method, Settings, Step, TIME, Task, Training, advantages, chance_right, gain,
    mean_reward, senses,
};
use algorithms::more_statistic::Pcg32;

fn step(reward: f32, worth: f32, ahead: f32, last: bool) -> Step {
    Step {
        state: [0.0; 4],
        right: true,
        chance: 0.5,
        reward,
        worth,
        ahead,
        last,
    }
}

#[test]
fn advantages_agree_with_the_sum_of_the_paper() {
    // Two episodes in one list, and the second one is not over yet.
    let mut random = Pcg32::new(1);
    let mut steps: Vec<Step> = (0..12)
        .map(|i| {
            step(
                random.unit_f32(),
                random.unit_f32(),
                random.unit_f32(),
                i == 4,
            )
        })
        .collect();
    steps[4].ahead = 0.0;
    let (discount, blend) = (0.9_f32, 0.7_f32);
    let ours = advantages(&steps, discount, blend);
    for (i, &ours) in ours.iter().enumerate() {
        let end = if i <= 4 { 5 } else { 12 };
        let sum: f32 = (i..end)
            .map(|k| {
                let surprise = steps[k].reward + discount * steps[k].ahead - steps[k].worth;
                (discount * blend).powi((k - i) as i32) * surprise
            })
            .sum();
        assert!((ours - sum).abs() < 1e-5);
    }
    // With a blend of 0, only the next step counts.
    let short = advantages(&steps, discount, 0.0);
    assert_eq!(
        short[0],
        steps[0].reward + discount * steps[0].ahead - steps[0].worth
    );
}

#[test]
fn the_slope_of_the_gain_agrees_with_small_differences() {
    for right in [true, false] {
        for weight in [2.0, -1.5] {
            for output in [-2.0_f32, -0.6, -0.1, 0.1, 0.3, 1.5] {
                for clip in [0.2, f32::INFINITY] {
                    let step = Step {
                        right,
                        ..step(1.0, 0.0, 0.0, false)
                    };
                    let value = |output: f32| gain(output, &step, weight, clip).0;
                    let measured = (value(output + 0.01) - value(output - 0.01)) / 0.02;
                    let (_, slope) = gain(output, &step, weight, clip);
                    assert!((slope - measured).abs() < 2e-3, "{slope} {measured}");
                }
            }
        }
    }
    // A good action pulls until its chance has grown from 50% to 60%, and then not any more.
    let good = step(1.0, 0.0, 0.0, false);
    assert!(gain(0.40, &good, 1.0, 0.2).1 > 0.0);
    assert_eq!(gain(0.41, &good, 1.0, 0.2), (1.2, 0.0));
}

/// Adds up over all possible episodes of six steps, each with its chance: the mean reward, and the
/// mean of what REINFORCE would do to the weights.
fn over_all_episodes(policy: &Network, baseline: f32) -> (f64, Vec<f64>) {
    let mut trace = Trace::default();
    let mut mean = 0.0;
    let mut slopes = vec![0.0_f64; policy.weights.len()];
    for bits in 0..64 {
        let mut state = [0.3, 0.0, 2.0, 1.0];
        let mut likely = 1.0;
        let mut steps = Vec::new();
        for i in 0..6 {
            let right = bits >> i & 1 == 1;
            let to_right = chance_right(policy, state, &mut trace);
            let chance = if right { to_right } else { 1.0 - to_right };
            likely *= f64::from(chance);
            let force = if right { FORCE } else { -FORCE };
            let next = CartPole::CLASSIC.step(state, force, 5.0 * TIME);
            let reward = Task::SwingUp.reward(next);
            steps.push(Step {
                state,
                right,
                chance,
                ..step(reward, 0.0, 0.0, i == 5)
            });
            state = next;
        }
        let returns = advantages(&steps, 1.0, 1.0);
        mean += likely * f64::from(returns[0]);
        let mut own = vec![0.0; slopes.len()];
        for (step, earned) in steps.iter().zip(returns) {
            let output = policy.run(&senses(step.state), &mut trace)[0];
            let (_, slope) = gain(output, step, earned - baseline, f32::INFINITY);
            policy.back(&mut trace, &[slope], &mut own);
        }
        for (sum, own) in slopes.iter_mut().zip(own) {
            *sum += likely * f64::from(own);
        }
    }
    (mean, slopes)
}

#[test]
fn on_average_reinforce_goes_up_the_slope_of_the_mean_reward() {
    let policy = Network::new(&[5, 3, 1], 1.0, &mut Pcg32::new(9));
    let (_, slopes) = over_all_episodes(&policy, 0.0);
    for (i, slope) in slopes.iter().enumerate() {
        let mut other = policy.clone();
        other.weights[i] += 0.01;
        let more = over_all_episodes(&other, 0.0).0;
        other.weights[i] -= 0.02;
        let less = over_all_episodes(&other, 0.0).0;
        let measured = (more - less) / 0.02;
        assert!(
            (slope - measured).abs() < 2e-3,
            "weight {i}: {slope} {measured}"
        );
    }
    // Any constant can be taken off the rewards without changing the mean.
    let (_, with_baseline) = over_all_episodes(&policy, 5.0);
    for (a, b) in slopes.iter().zip(&with_baseline) {
        assert!((a - b).abs() < 1e-4);
    }
}

/// Steps of practice until the pole stays up for 475 of 500 steps, on average over 100 episodes.
fn needed(method: Method, seed: u64, most: usize) -> Option<usize> {
    let mut training = Training::new(Settings::usual(method, Task::Balance), seed);
    let mut next = 4000;
    while training.total < most {
        training.advance();
        if training.total >= next {
            next = training.total + 4000;
            let mut random = Pcg32::new(77);
            if mean_reward(&training.policy, Task::Balance, 100, &mut random) >= 475.0 {
                return Some(training.total);
            }
        }
    }
    None
}

#[test]
fn ppo_learns_to_balance_with_every_seed() {
    for seed in 1..=3 {
        let steps = needed(Method::Ppo, seed, 80_000);
        assert!(steps.is_some(), "seed {seed}");
    }
}

#[test]
fn lessons_do_not_lose_carts_or_steps() {
    for method in [Method::Reinforce, Method::Baseline, Method::Ppo] {
        let settings = Settings {
            carts: 3,
            ..Settings::usual(method, Task::Balance)
        };
        let mut training = Training::new(settings, 5);
        let mut moved = 0;
        for _ in 0..3000 {
            moved += usize::from(training.advance());
        }
        assert!(moved > 1000 && moved < 3000);
        assert!(training.total >= moved && training.total <= 3 * moved);
        let earned: f32 = training.episodes.iter().map(|(_, earned)| earned).sum();
        let open: f32 = training
            .carts
            .iter()
            .filter(|c| !c.waiting)
            .map(|c| c.earned)
            .sum();
        assert_eq!((earned + open) as usize, training.total);
        assert!(
            training
                .policy
                .weights
                .iter()
                .all(|weight| weight.is_finite())
        );
    }
}
