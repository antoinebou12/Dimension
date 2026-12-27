use algorithms::simulation::skinning::{Movement, dual_quaternion, linear, shares};
use std::f64::consts::PI;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-12)
}

#[test]
fn skin_of_one_bone_moves_with_it() {
    let bone = Movement::around([0.3, -0.2, 0.1], [1.0, 2.0, -0.5], 2.0);
    let point = [0.4, 0.5, -0.6];
    let bones = [bone, bone, bone];
    let mix = [0.2, 0.5, 0.3];
    assert!(near(linear(point, &bones, &mix), bone.apply(point)));
    assert!(near(
        dual_quaternion(point, &bones, &mix),
        bone.apply(point)
    ));
}

#[test]
fn two_movements_in_a_row_are_one_movement() {
    let first = Movement::around([0.3, 0.0, 0.0], Z, 0.7);
    let next = Movement::around([0.0, 0.5, 0.1], X, -1.2);
    let point = [0.4, 0.5, -0.6];
    let both = first.then(next);
    assert!(near(both.apply(point), next.apply(first.apply(point))));
}

#[test]
fn a_linear_mix_gets_thin_in_a_twist_and_dual_quaternions_do_not() {
    // A point at the joint listens to both bones. One of them turns around the arm.
    let point = [0.0, 0.05, 0.0];
    for step in 0..=17 {
        let angle = PI * f64::from(step) / 18.0;
        let bones = [Movement::NONE, Movement::around([0.0; 3], X, angle)];
        let radius = |p: [f64; 3]| p[1].hypot(p[2]);
        // Two places on a circle, and the middle between them.
        let thin = 0.05 * (0.5 * angle).cos();
        assert!((radius(linear(point, &bones, &[0.5, 0.5])) - thin).abs() < 1e-12);
        assert!((radius(dual_quaternion(point, &bones, &[0.5, 0.5])) - 0.05).abs() < 1e-12);
    }
}

#[test]
fn the_middle_of_two_movements_around_a_line_is_half_of_the_way() {
    // A door that one bone keeps closed, and the other one opens.
    let hinge = [0.2, 0.7, -0.3];
    let bones = [Movement::NONE, Movement::around(hinge, Z, 1.8)];
    let half = Movement::around(hinge, Z, 0.9);
    let point = [1.0, 0.4, 0.5];
    assert!(near(
        dual_quaternion(point, &bones, &[0.5, 0.5]),
        half.apply(point)
    ));
    // The long way around is the same movement, and has to give the same skin.
    let far = Movement {
        turn: bones[1].turn.map(|x| -x),
        ..bones[1]
    };
    let found = dual_quaternion(point, &[Movement::NONE, far], &[0.5, 0.5]);
    assert!(near(found, half.apply(point)));
}

#[test]
fn shares_add_up_and_the_nearest_bone_has_the_largest_one() {
    let bones = [
        [[-1.0, 0.0, 0.0], [0.0; 3]],
        [[0.0; 3], [1.0, 0.0, 0.0]],
        [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
    ];
    let each = shares([0.9, 0.6, 0.0], &bones, 3.0);
    assert!((each.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    assert!(each[2] > each[1] && each[1] > each[0]);
    // On the bone, only this bone counts.
    assert!(shares([-0.5, 0.0, 0.0], &bones, 3.0)[0] > 1.0 - 1e-9);
}
