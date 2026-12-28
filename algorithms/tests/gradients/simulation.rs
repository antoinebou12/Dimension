use algorithms::gradients::simulation::{
    GRAVITY, HAND, Method, Wall, Yard, aim, aim_by_luck, find_air, fly, miss, slide,
};
use algorithms::gradients::tape::Tape;
use algorithms::statistic::Pcg32;

const AIR: [f64; 3] = [0.05, -4.0, 6.0];
const TARGETS: [[f64; 2]; 4] = [[14.0, 0.0], [20.0, 6.0], [8.0, -8.0], [6.0, 3.0]];

#[test]
fn a_throw_without_air_is_a_parabola() {
    let tape = Tape::silent();
    let flight = fly(tape.inputs([8.0, 6.0, 2.0]), tape.inputs([0.0; 3]));
    let time = (6.0 + (36.0 + 2.0 * GRAVITY * HAND).sqrt()) / GRAVITY;
    // The steps make the flight a little shorter than in the world.
    assert!((flight.landing[0].value - 8.0 * time).abs() < 0.2);
    assert!((flight.landing[1].value / flight.landing[0].value - 0.25).abs() < 1e-12);
}

#[test]
fn a_throw_writes_about_1700_lines_of_24_bytes() {
    let tape = Tape::new();
    let _ = fly(tape.inputs([8.0, 6.0, 0.0]), tape.inputs(AIR));
    assert!((1650..1800).contains(&tape.len()), "{}", tape.len());
    assert_eq!(size_of::<algorithms::gradients::tape::Step>(), 24);
}

#[test]
fn both_ways_find_the_same_slope_of_the_miss() {
    let mut random = Pcg32::new(2);
    for _ in 0..200 {
        let mut between = |low: f64, high: f64| low + (high - low) * random.unit();
        let speed = [between(2.0, 20.0), between(1.0, 15.0), between(-10.0, 10.0)];
        let air = [
            between(0.0, 0.3),
            between(-15.0, 15.0),
            between(-15.0, 15.0),
        ];
        let target = [between(2.0, 25.0), between(-10.0, 10.0)];
        let (a, exact) = miss(speed, air, target, Method::Tape);
        let (b, near) = miss(speed, air, target, Method::Differences);
        assert_eq!(a, b);
        for (exact, near) in exact.iter().zip(near) {
            assert!(
                (exact - near).abs() < 1e-3,
                "{speed:?} {air:?} {exact} {near}"
            );
        }
    }
}

#[test]
fn slopes_need_fewer_throws_than_differences_and_differences_fewer_than_luck() {
    for target in TARGETS {
        let start = [8.0, 6.0, 0.0];
        let count = |tries: &[algorithms::gradients::simulation::Try]| {
            let last = tries.last().unwrap();
            assert!(last.miss < 0.01, "{target:?}: {last:?}");
            last.throws
        };
        let tape = count(&aim(start, AIR, target, Method::Tape, 60));
        let differences = count(&aim(start, AIR, target, Method::Differences, 60));
        let luck = (0..5).map(|seed| {
            let tries = aim_by_luck(start, AIR, target, 3000, &mut Pcg32::new(seed));
            count(&tries)
        });
        assert!(tape <= 15, "{tape}");
        assert_eq!(differences, 4 * tape);
        assert!(luck.min().unwrap() > differences);
    }
}

#[test]
fn every_throw_of_the_page_ends_with_numbers() {
    for drag in [0.0, 0.3] {
        for wind in [-15.0, 0.0, 15.0] {
            for target in [[2.0, -10.0], [25.0, 10.0]] {
                let air = [drag, wind, -wind];
                for method in [Method::Tape, Method::Differences] {
                    let tries = aim([8.0, 6.0, 0.0], air, target, method, 60);
                    for one in &tries {
                        assert!(one.miss.is_finite() && one.miss < 100.0, "{air:?} {one:?}");
                        assert!(one.speed.iter().all(|v| v.abs() < 1e3));
                    }
                }
            }
        }
    }
}

#[test]
fn the_way_of_a_ball_tells_the_wind() {
    let speed = [12.0, 10.0, 0.0];
    let truth = [0.06, -3.0, 5.0];
    let tape = Tape::silent();
    let path = fly(tape.inputs(speed), tape.inputs(truth)).path;
    let seen: Vec<[f64; 3]> = path
        .iter()
        .skip(5)
        .step_by(5)
        .map(|place| place.map(|v| v.value))
        .collect();
    let guesses = find_air(speed, &seen, 5, [0.02, 0.0, 0.0], 15);
    let (found, off) = guesses[guesses.len() - 1];
    assert!(off < 1e-6, "{off}");
    for (found, truth) in found.iter().zip(truth) {
        assert!((found - truth).abs() < 1e-4, "{found} {truth}");
    }
    // Without drag, the wind does not touch the ball, and nobody can know it.
    let path = fly(tape.inputs(speed), tape.inputs([0.0, -3.0, 5.0])).path;
    let seen = path.iter().skip(5).step_by(5);
    let seen: Vec<[f64; 3]> = seen.map(|place| place.map(|v| v.value)).collect();
    let guesses = find_air(speed, &seen, 5, [0.02, 0.0, 0.0], 15);
    let (found, off) = guesses[guesses.len() - 1];
    assert!(off < 1e-2 && found[0] < 1e-3, "{found:?} {off}");
    assert!(found.iter().all(|v| v.is_finite()));
}

/// The end of the puck and its slope, for many starts.
fn ends(wall: Wall, step: f64) -> Vec<(f64, f64, f64)> {
    let steps = (1.6 / step).round() as usize;
    let starts = (0..300).map(|i| 0.4 + 0.0013 * f64::from(i));
    starts
        .map(|start| {
            let tape = Tape::new();
            let from = tape.input(start);
            let end = slide(from, 1.0, wall, step, steps)[steps];
            (start, end.value, tape.backward(end).of(from))
        })
        .collect()
}

#[test]
fn a_bounce_that_waits_for_the_next_step_has_the_wrong_slope() {
    for step in [0.1, 0.02, 0.001] {
        let naive = ends(Wall::EachStep, step);
        let steps = (1.6 / step).round();
        for (start, end, slope) in &naive {
            assert_eq!(*slope, 1.0);
            // And still the end is right, up to the way of two steps.
            assert!((end - (steps * step - start)).abs() <= 2.0 * step + 1e-9);
        }
        // From the first start to the last, the end goes down like in the world.
        let (first, last) = (naive[0], naive[naive.len() - 1]);
        assert!(last.1 - first.1 < -0.38 + 2.0 * step);
        for (start, end, slope) in ends(Wall::ExactMoment, step) {
            assert!((slope + 1.0).abs() < 1e-12);
            assert!((end - (steps * step - start)).abs() < 1e-9);
        }
    }
}

#[test]
fn a_soft_wall_has_the_right_slope_if_the_steps_are_short_enough() {
    // The way of one step is at most the softness.
    for (length, step) in [(0.05, 0.05), (0.05, 0.01), (0.02, 0.02), (0.01, 0.01)] {
        for (_, _, slope) in ends(Wall::Soft(length), step) {
            assert!((slope + 1.0).abs() < 0.02, "{length} {step} {slope}");
        }
    }
    // Twice as far, and the slope is anything.
    let slopes: Vec<f64> = ends(Wall::Soft(0.01), 0.02).iter().map(|e| e.2).collect();
    assert!(slopes.iter().any(|s| *s > 1.0) && slopes.iter().any(|s| *s < -3.0));
    // The largest steps and the hardest wall of the page still give numbers.
    for (_, end, slope) in ends(Wall::Soft(0.04), 0.1) {
        assert!(
            (-0.5..3.0).contains(&end) && slope.abs() < 1e3,
            "{end} {slope}"
        );
    }
}

const YARD: Yard = Yard {
    speed: 12.0,
    wall: 8.0,
    height: 3.0,
};

#[test]
fn behind_the_wall_no_slope_tells_of_the_jump() {
    let at = |degrees: f64| YARD.at(degrees.to_radians());
    assert_eq!(at(30.0), (8.0, 0.0));
    assert!(at(45.0).0 > 14.0);
    // The best angle without a wall is 45 degrees.
    assert!(at(45.0).1.abs() < 1e-9);
    let path = YARD.path(30_f64.to_radians(), 20);
    assert_eq!(path[path.len() - 1], [8.0, 0.0]);
    assert!(path.iter().all(|[x, y]| *x <= 8.0 + 1e-9 && *y >= 0.0));

    // The average over many throws has a slope, and only the distances know it.
    let angle = 35_f64.to_radians();
    let average = |angle: f64| YARD.average(angle, 0.1).0;
    let truth = (average(angle + 1e-3) - average(angle - 1e-3)) / 2e-3;
    let exact = YARD.average(angle, 0.1).1;
    assert!((exact.from_distances - truth).abs() < 0.02 * truth);
    assert!(exact.from_slopes < 0.05 * truth);
}

#[test]
fn many_random_throws_give_the_exact_estimates() {
    let angle = 35_f64.to_radians();
    let exact = YARD.average(angle, 0.1).1;
    let (_, many) = YARD.estimate(angle, 0.1, 200_000, &mut Pcg32::new(4));
    assert!((many.from_distances / exact.from_distances - 1.0).abs() < 0.03);
    assert!((many.from_slopes - exact.from_slopes).abs() < 0.05);
}

#[test]
fn only_the_distances_lead_over_the_wall() {
    let start = 25_f64.to_radians();
    for seed in 0..10 {
        let climb = |from_slopes| {
            let random = &mut Pcg32::new(seed);
            let angles = YARD.climb(start, 0.1, 30, 80, from_slopes, random);
            angles[angles.len() - 1].to_degrees()
        };
        assert!((45.0..58.0).contains(&climb(false)), "{}", climb(false));
        assert!(climb(true) < 40.0, "{}", climb(true));
    }
}

#[test]
fn friction_autodiff_hits_target_and_recovers_mu() {
    use algorithms::gradients::simulation::{identify_friction_params, optimize_friction_shot};
    let shot = optimize_friction_shot(2.0, 0.32, 0.55, 0.0, 12.0, 5.5, 25);
    let last = shot.last().unwrap();
    assert!(
        (last[1] - 5.5).abs() < 0.25,
        "friction shot missed target: {last:?}"
    );
    let fit = identify_friction_params(0.18, 0.3, 0.42, 0.65, 0.0, 4.2, 35);
    let fit_end = fit.last().unwrap();
    assert!(
        fit_end[2] < fit[0][2] * 0.35,
        "fit failed to reduce error: {fit_end:?} vs {:?}",
        fit[0]
    );
}
