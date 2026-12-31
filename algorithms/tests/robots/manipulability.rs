use super::chain::anywhere;
use algorithms::robots::chain::Chain;
use algorithms::robots::manipulability::{Damping, Ellipsoid, Moment, drive, reach};
use algorithms::statistic::Pcg32;

fn columns(chain: &Chain, at: &[f64]) -> Vec<[f64; 3]> {
    let all = chain.jacobian(at);
    all.iter().map(|c| [c[0], c[1], c[2]]).collect()
}

#[test]
fn the_ellipsoid_has_the_volume_of_the_formula_and_holds_all_speeds() {
    let [upper, fore] = [0.5, 0.4];
    let chain = Chain::elbow(0.3, upper, fore);
    let mut random = Pcg32::new(5);
    for _ in 0..200 {
        let at = anywhere(&chain, &mut random);
        let columns = columns(&chain, &at);
        let speeds = Ellipsoid::of_speeds(&columns);
        // It is flat if the elbow is straight, and if the hand is right above the waist.
        let over = upper * at[1].cos() + fore * (at[1] + at[2]).cos();
        let formula = (upper * fore * at[2].sin() * over).abs();
        assert!((speeds.measure() - formula).abs() < 1e-9, "{at:?}");

        let joints = [0; 3].map(|_| 2.0 * random.unit() - 1.0);
        let size = joints.iter().map(|x| x * x).sum::<f64>().sqrt();
        let hand: [f64; 3] =
            std::array::from_fn(|k| (0..3).map(|j| columns[j][k] * joints[j] / size).sum());
        let along = |axis: [f64; 3]| axis.iter().zip(hand).map(|(a, b)| a * b).sum::<f64>();
        let sizes = speeds.axes.iter().zip(speeds.sizes);
        let edge: f64 = sizes
            .map(|(axis, size)| (along(*axis) / size).powi(2))
            .sum();
        assert!((edge - 1.0).abs() < 1e-6, "{edge}");
    }
}

#[test]
fn an_arm_stretches_toward_a_point_that_is_too_far_away() {
    let chain = Chain::elbow(0.3, 0.5, 0.4);
    let mut at = vec![0.5, 1.0, -1.35];
    for to in [[2.0, 0.0, 0.3], [0.9, 1.2, 1.1], [0.3, -0.2, 2.5]] {
        at = reach(&chain, &at, to, 60);
        // The shoulder is 0.3 above the ground. The straight arm points from there to the target.
        let away = [to[0], to[1], to[2] - 0.3];
        let far = away.iter().map(|x| x * x).sum::<f64>().sqrt();
        let hand = chain.hand(&at).place;
        for k in 0..3 {
            let best = away[k] / far * 0.9 + [0.0, 0.0, 0.3][k];
            assert!((hand[k] - best).abs() < 1e-3, "{to:?}: {hand:?}");
        }
        assert!(Ellipsoid::of_speeds(&columns(&chain, &at)).sizes[2] < 0.02);
        // A point within reach still works from there.
        at = reach(&chain, &at, [0.4, 0.3, 0.5], 60);
        let hand = chain.hand(&at).place;
        assert!((hand[0] - 0.4).hypot(hand[1] - 0.3).hypot(hand[2] - 0.5) < 1e-6);
    }
}

#[test]
fn a_hand_that_passes_the_waist_needs_damping() {
    let chain = Chain::elbow(0.3, 0.5, 0.4);
    // 2 cm beside the axis of the waist with 0.4 m/s.
    let (beside, speed) = (0.02, 0.4);
    let line = [[-0.4, beside, 0.7], [0.4, beside, 0.7]];
    let start = reach(&chain, &[3.0, 1.0, 1.2], line[0], 200);
    let steps = (4000, 0.8 / speed / 4000.0);
    let run = |damping| drive(&chain, &start, line, steps, damping, f64::INFINITY);

    let plain = run(Damping::Constant(0.0));
    let fastest = |run: &[Moment]| {
        let speeds = run.iter().flat_map(|m| m.speeds.clone());
        speeds.fold(0.0_f64, |m, v| m.max(v.abs()))
    };
    let worst = |run: &[Moment]| run.iter().map(|m| m.error).fold(0.0, f64::max);
    assert!(
        (fastest(&plain) / (speed / beside) - 1.0).abs() < 0.01,
        "{}",
        fastest(&plain)
    );
    assert!(worst(&plain) < 1e-3, "{}", worst(&plain));

    let damped = run(Damping::Constant(0.1));
    assert!(
        fastest(&damped) < 0.3 * fastest(&plain),
        "{}",
        fastest(&damped)
    );
    assert!(
        worst(&damped) > 0.005 && worst(&damped) < 0.1,
        "{}",
        worst(&damped)
    );
    // Damping that is only there where it is needed makes no error far from the axis.
    let near = run(Damping::Near {
        near: 0.1,
        most: 0.1,
    });
    assert!(fastest(&near) < 0.4 * fastest(&plain), "{}", fastest(&near));
    assert!(near[300].error < 0.1 * damped[300].error);
}
