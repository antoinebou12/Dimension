use algorithms::learning::cart_pole::CartPole;
use algorithms::linear::solve_in_place;
use algorithms::more_statistic::Pcg32;
use algorithms::optimization::trajectory::{Plan, Round, Task, curve, flight, swing_up, toll};
use std::f64::consts::PI;

/// Steps of the linear problems.
const STEPS: usize = 12;

/// A cart on a rail that is pushed: the state is its place and its speed.
fn slide(limit: f64) -> Task<2, 1, 2> {
    Task {
        motion: Box::new(|x, u| [x[0] + 0.2 * x[1] + 0.02 * u[0], x[1] + 0.2 * u[0]]),
        limits: Box::new(move |_, u| [u[0] - limit, -u[0] - limit]),
        goal: [1.0, 0.0],
        state_weight: [0.5, 0.1],
        push_weight: [0.3],
        end_weight: [20.0, 8.0],
        arrive: false,
    }
}

/// The same problem written out as one matrix. The states are a linear function of all pushes, so
/// the cost is ½ uᵀ H u + gᵀ u + c. Returns H, g and c.
fn condensed(task: &Task<2, 1, 2>, start: [f64; 2]) -> (Vec<f64>, Vec<f64>, f64) {
    let follow = |pushes: &[f64; STEPS], start: [f64; 2]| {
        let mut states = vec![start];
        for push in pushes {
            states.push((task.motion)(&states[states.len() - 1], &[*push]));
        }
        states
    };
    let free = follow(&[0.0; STEPS], start);
    // How all states answer to one push.
    let answers: Vec<_> = (0..STEPS)
        .map(|i| {
            let mut pushes = [0.0; STEPS];
            pushes[i] = 1.0;
            follow(&pushes, [0.0; 2])
        })
        .collect();
    let mut matrix = vec![0.0; STEPS * STEPS];
    let mut slope = vec![0.0; STEPS];
    let mut constant = 0.0;
    for step in 0..=STEPS {
        let weight = if step < STEPS {
            task.state_weight
        } else {
            task.end_weight
        };
        for k in 0..2 {
            let miss = free[step][k] - task.goal[k];
            constant += 0.5 * weight[k] * miss * miss;
            for i in 0..STEPS {
                slope[i] += weight[k] * miss * answers[i][step][k];
                for j in 0..STEPS {
                    matrix[i * STEPS + j] += weight[k] * answers[i][step][k] * answers[j][step][k];
                }
            }
        }
    }
    for i in 0..STEPS {
        matrix[i * STEPS + i] += task.push_weight[0];
    }
    (matrix, slope, constant)
}

fn cost_of((matrix, slope, constant): &(Vec<f64>, Vec<f64>, f64), pushes: &[f64]) -> f64 {
    let mut cost = *constant;
    for i in 0..STEPS {
        let row: f64 = (0..STEPS).map(|j| matrix[i * STEPS + j] * pushes[j]).sum();
        cost += pushes[i] * (slope[i] + 0.5 * row);
    }
    cost
}

#[test]
fn one_round_solves_a_linear_problem_exactly() {
    let task = slide(1e9);
    let problem = condensed(&task, [-1.0, 0.5]);
    let mut exact: Vec<f64> = problem.1.iter().map(|x| -x).collect();
    solve_in_place(&mut problem.0.clone(), &mut exact).unwrap();

    let mut plan = Plan::new(&task, [-1.0, 0.5], vec![[0.0]; STEPS]);
    let round = plan.round(&task);
    assert_eq!(round.part, 1.0);
    for (ours, exact) in plan.pushes.iter().zip(&exact) {
        assert!((ours[0] - exact).abs() < 1e-7, "{ours:?} {exact}");
    }
    assert!((round.cost - cost_of(&problem, &exact)).abs() < 1e-9);
}

#[test]
fn with_a_limit_it_agrees_with_projected_gradient_descent() {
    let task = slide(0.9);
    let problem = condensed(&task, [-1.0, 0.5]);
    // A slow method that cannot go wrong: a small step downhill, then back into the limits.
    let steepest: f64 = (0..STEPS).map(|i| problem.0[i * STEPS + i]).sum();
    let mut exact = vec![0.0; STEPS];
    for _ in 0..200_000 {
        let slopes: Vec<f64> = (0..STEPS)
            .map(|i| {
                let row = (0..STEPS).map(|j| problem.0[i * STEPS + j] * exact[j]);
                problem.1[i] + row.sum::<f64>()
            })
            .collect();
        for (push, slope) in exact.iter_mut().zip(&slopes) {
            *push = (*push - slope / steepest).clamp(-0.9, 0.9);
        }
    }
    let mut plan = Plan::new(&task, [-1.0, 0.5], vec![[0.0]; STEPS]);
    let rounds = plan.solve(&task, 1e-8, 300);
    let last = rounds[rounds.len() - 1];
    assert!(last.broken <= 1e-8, "{last:?}");
    assert!((last.cost - cost_of(&problem, &exact)).abs() < 1e-6);
    for (ours, exact) in plan.pushes.iter().zip(&exact) {
        assert!((ours[0] - exact).abs() < 1e-5, "{ours:?} {exact}");
    }
    // Some pushes are at the limit, and only they have a price.
    let at_limit = exact.iter().filter(|push| push.abs() > 0.899_999).count();
    assert!((2..STEPS).contains(&at_limit));
    for (push, prices) in exact.iter().zip(&plan.prices) {
        let paid = prices[0] + prices[1];
        assert_eq!(paid > 1e-6, push.abs() > 0.899_999, "{push} {paid}");
    }
}

#[test]
fn a_price_tells_what_a_little_more_would_save() {
    let solve = |limit: f64| {
        let task = slide(limit);
        let mut plan = Plan::new(&task, [-1.0, 0.5], vec![[0.0]; STEPS]);
        let rounds = plan.solve(&task, 1e-9, 300);
        (rounds[rounds.len() - 1].cost, plan)
    };
    let (_, plan) = solve(0.9);
    let prices: f64 = plan.prices.iter().flatten().sum();
    let saved = (solve(0.899).0 - solve(0.901).0) / 0.002;
    assert!((prices - saved).abs() < 1e-3 * saved, "{prices} {saved}");
}

fn swing(force: f64, seconds: f64, track: f64) -> (Task<4, 1, 4>, Plan<4, 1, 4>, f64) {
    let task = swing_up(CartPole::CLASSIC, force, track, 0.05);
    let steps = (seconds / 0.05) as usize;
    let mut plan = Plan::new(&task, [0.0, 0.0, PI, 0.0], vec![[0.0]; steps]);
    let rounds = plan.solve(&task, 1e-4, 400);
    let broken = rounds[rounds.len() - 1].broken;
    (task, plan, broken)
}

#[test]
fn a_weak_motor_swings_the_pole_up_and_keeps_its_limits() {
    for (force, seconds, track) in [(4.0, 5.0, 1.6), (10.0, 5.0, 2.4), (3.0, 5.0, 2.4)] {
        let (_, plan, broken) = swing(force, seconds, track);
        assert!(broken <= 1e-4, "{force} N: {broken}");
        let end = plan.states[plan.pushes.len()];
        assert!(end.iter().all(|x| x.abs() <= 1e-4), "{end:?}");
        assert!(plan.pushes.iter().all(|push| push[0].abs() <= force + 1e-4));
        assert!(
            plan.states
                .iter()
                .all(|state| state[0].abs() <= track + 1e-4)
        );
        // A weak motor is at its limit for some of the time. The strong one never has to be.
        let full = plan.pushes.iter().any(|push| push[0].abs() > force - 1e-3);
        assert_eq!(full, force < 10.0);
    }
}

#[test]
fn the_gains_bring_a_disturbed_cart_back() {
    let (task, plan, _) = swing(4.0, 5.0, 1.6);
    let miss = |correct: bool| {
        let mut state = [0.0, 0.0, PI + 0.02, 0.0];
        for step in 0..plan.pushes.len() {
            let push = if correct {
                plan.advice(step, &state)
            } else {
                plan.pushes[step]
            };
            state = (task.motion)(&state, &push);
        }
        state[2].abs()
    };
    let (looks, blind) = (miss(true), miss(false));
    assert!(looks < 0.1 * blind, "{looks} {blind}");
}

const CIRCLES: [[f64; 3]; 4] = [
    [-1.6, 0.5, 1.1],
    [1.1, -1.1, 0.95],
    [1.5, 1.7, 0.75],
    [-1.2, -2.1, 0.6],
];

fn fly(
    circles: [[f64; 3]; 4],
    bend: f64,
    strongest: f64,
    fastest: f64,
) -> (Plan<4, 2, 6>, Vec<Round>) {
    let (start, goal) = ([-4.3, 0.1], [4.3, 0.2]);
    let task = flight(circles, goal, strongest, fastest, 0.1);
    let guess = curve(start, goal, bend, 60, 0.1);
    let mut plan = Plan::new(&task, [start[0], start[1], 0.0, 0.0], guess);
    let rounds = plan.solve(&task, 1e-4, 400);
    (plan, rounds)
}

#[test]
fn the_first_guess_arrives_and_rests() {
    let task = flight(CIRCLES, [4.0, -1.0], 1.0, 1.0, 0.1);
    let guess = curve([-3.0, 2.0], [4.0, -1.0], 1.5, 200, 0.1);
    let plan = Plan::new(&task, [-3.0, 2.0, 0.0, 0.0], guess);
    let [x, y, vx, vy] = plan.states[200];
    assert!((x - 4.0).abs() < 1e-3 && (y + 1.0).abs() < 1e-3, "{x} {y}");
    assert!(vx.abs() < 1e-3 && vy.abs() < 1e-3);
    // Half way, it is 1.5 meters to the left of the line.
    let [x, y, ..] = plan.states[100];
    let length = 7.0_f64.hypot(3.0);
    let aside = (7.0 * (y - 0.5) + 3.0 * (x - 0.5)) / length;
    assert!((aside - 1.5).abs() < 1e-3, "{aside}");
}

#[test]
fn a_path_around_circles_keeps_all_limits_and_pays_only_where_it_touches() {
    let (plan, rounds) = fly(CIRCLES, 1.0, 2.0, 2.2);
    let last = rounds[rounds.len() - 1];
    assert!(last.broken <= 1e-4, "{last:?}");
    let mut paid = 0;
    for (state, prices) in plan.states.iter().zip(&plan.prices) {
        for (circle, &price) in CIRCLES.iter().zip(&prices[2..]) {
            let gap = (state[0] - circle[0]).hypot(state[1] - circle[1]) - circle[2];
            assert!(gap >= -1e-4 && price >= 0.0);
            if price > 1e-3 {
                paid += 1;
                assert!(gap < 1e-3, "a price of {price} at {gap} m");
            }
        }
    }
    assert!(paid > 0);
}

#[test]
fn another_first_guess_ends_in_another_valley() {
    // One circle in the middle of the way. By symmetry, both ways around it cost the same.
    let circles = [
        [0.0, 0.15, 1.2],
        [0.0, 9.0, 0.1],
        [0.0, 9.0, 0.1],
        [0.0, 9.0, 0.1],
    ];
    let (left, a) = fly(circles, 1.0, 3.0, 4.0);
    let (right, b) = fly(circles, -1.0, 3.0, 4.0);
    let (a, b) = (a[a.len() - 1], b[b.len() - 1]);
    assert!(a.broken <= 1e-4 && b.broken <= 1e-4);
    assert!(left.states[30][1] > 1.3 && right.states[30][1] < -1.0);
    assert!(
        (a.cost - b.cost).abs() < 1e-2 * a.cost,
        "{} {}",
        a.cost,
        b.cost
    );
}

#[test]
fn worlds_without_a_solution_do_not_break_it() {
    // Random circles, also over the start and the goal, and limits that are much too low.
    let mut random = Pcg32::new(8);
    let mut solved = 0;
    for _ in 0..12 {
        let circles = std::array::from_fn(|_| {
            [
                8.0 * random.unit() - 4.0,
                5.0 * random.unit() - 2.5,
                0.3 + random.unit(),
            ]
        });
        let (plan, rounds) = fly(
            circles,
            1.0,
            0.5 + 3.0 * random.unit(),
            1.0 + 3.0 * random.unit(),
        );
        assert!(plan.states.iter().flatten().all(|x| x.is_finite()));
        solved += usize::from(rounds[rounds.len() - 1].broken <= 1e-4);
    }
    assert!(solved >= 3, "{solved} of 12");
}

#[test]
fn a_toll_starts_at_the_limit_and_grows() {
    // Without a price, there is nothing to pay below the limit. At the limit, a price is the slope.
    assert_eq!(toll(0.0, 2.0, -0.5), 0.0);
    assert_eq!(toll(0.0, 2.0, 0.5), 0.25);
    assert_eq!(toll(3.0, 2.0, 0.0), 0.0);
    assert!(((toll(3.0, 2.0, 1e-5) - toll(3.0, 2.0, -1e-5)) / 2e-5 - 3.0).abs() < 1e-6);
}
