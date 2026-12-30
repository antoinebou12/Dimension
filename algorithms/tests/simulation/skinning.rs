use algorithms::simulation::skinning::rig::{Rig, RigWay};
use algorithms::simulation::skinning::{Movement, Skeleton, dual_quaternion, linear, shares};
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

#[test]
fn bones_take_along_the_bones_after_them() {
    let skel = Skeleton::humanoid_arm_chain();
    for bone in skel.skinning_palette(&[]) {
        assert!(near(bone.apply([0.25, -0.1, 0.05]), [0.25, -0.1, 0.05]));
    }
    // A turn at the shoulder takes along all bones after it.
    let lifted = skel.forward_kinematics(&[Movement::around([0.0; 3], Z, 1.0)]);
    let start = lifted[0].shift;
    for (now, before) in lifted.iter().zip(skel.forward_kinematics(&[])) {
        let far = before.shift[0] - start[0];
        let expected = [start[0] + far * 1.0_f64.cos(), far * 1.0_f64.sin(), 0.0];
        assert!(near(now.shift, expected));
    }
}

#[test]
fn a_helper_bone_makes_the_worst_twist_smaller() {
    let mut rig = Rig::new();
    let twist = 150_f64.to_radians();
    let mut last = 0.0;
    for share in [0.0, 0.25, 0.5] {
        rig.pose(0.2, 0.0, twist, share);
        assert!((rig.step - (1.0 - share) * twist).abs() < 1e-12);
        let thin = rig.thinnest(&rig.skin(RigWay::Linear));
        assert!(thin > last + 0.1, "{share}: {thin}");
        last = thin;
        // Quaternions do not need the helper.
        assert!(rig.thinnest(&rig.skin(RigWay::DualQuaternion)) > 0.99);
    }
    // The hand turns by the whole angle, with and without the helper.
    let hand = |share: f64| {
        let mut rig = Rig::new();
        rig.pose(0.2, 0.9, twist, share);
        rig.joints()[5]
    };
    assert!(near(hand(0.0), hand(1.0)));
}
