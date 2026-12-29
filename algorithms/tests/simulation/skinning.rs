use algorithms::simulation::skinning::{
    Movement, Skeleton, bulge_free_dqs, dual_quaternion, evaluate_unreal_rig, linear, shares,
    spherical_blend,
};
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
fn sbs_and_bulge_free_dqs_preserve_twist_and_reduce_elbow_bulge() {
    let rest_bones = [[[-1.0, 0.0, 0.0], [0.0; 3]], [[0.0; 3], [1.0, 0.0, 0.0]]];
    let p_twist = [0.0, 0.12, 0.0];
    let twist_bones = [Movement::NONE, Movement::around([0.0; 3], X, PI)];
    let w = [0.5, 0.5];
    let rad = |p: [f64; 3]| p[1].hypot(p[2]);

    assert!(rad(linear(p_twist, &twist_bones, &w)) < 0.01);
    assert!((rad(dual_quaternion(p_twist, &twist_bones, &w)) - 0.12).abs() < 0.005);
    assert!((rad(spherical_blend(p_twist, &twist_bones, &w, [0.0; 3])) - 0.12).abs() < 0.005);
    assert!((rad(bulge_free_dqs(p_twist, &twist_bones, &w, &rest_bones)) - 0.12).abs() < 0.005);

    // Bend the elbow strongly and check that bulge_free_dqs reduces outer-elbow radius bloat.
    let bend_bones = [Movement::NONE, Movement::around([0.0; 3], Z, 1.9)];
    let outer = [0.0, -0.15, 0.0];
    let r_dqs = {
        let p = dual_quaternion(outer, &bend_bones, &w);
        p[0].hypot(p[1])
    };
    let r_bf = {
        let p = bulge_free_dqs(outer, &bend_bones, &w, &rest_bones);
        p[0].hypot(p[1])
    };
    assert!(
        r_bf <= r_dqs + 1e-9,
        "bulge_free_dqs ({r_bf}) should not bulge more than DQS ({r_dqs})"
    );
    assert!(
        (r_bf - 0.15).abs() < (r_dqs - 0.15).abs() + 1e-6,
        "bulge_free_dqs should stay closer to rest radius 0.15: bf={r_bf}, dqs={r_dqs}"
    );
}

#[test]
fn skeleton_inverse_bind_fk_and_twist_driver_work() {
    let skel = Skeleton::humanoid_arm_chain();
    assert_eq!(skel.bones.len(), 5);
    assert_eq!(skel.inv_bind.len(), 5);

    // At identity pose, skinning palette entries are all identity.
    let identity = vec![Movement::NONE; 5];
    let pal = skel.skinning_palette(&identity);
    let probe = [0.25, -0.1, 0.05];
    for m in pal {
        assert!(near(m.apply(probe), probe));
    }

    // FK preserves exact segment lengths under arbitrary rotations.
    let pose = [
        Movement::around([0.0; 3], Z, 0.3),
        Movement::around([0.0; 3], Z, -0.4),
        Movement::around([0.0; 3], X, 0.7),
        Movement::around([0.0; 3], Z, 0.9),
        Movement::around([0.0; 3], Z, 0.2),
    ];
    let world = skel.forward_kinematics(&pose);
    for (i, bone) in skel.bones.iter().enumerate() {
        if let Some(p) = bone.parent {
            let a = world[p].shift;
            let b = world[i].shift;
            let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
            let rest_len = (bone.rest_local.shift[0].powi(2)
                + bone.rest_local.shift[1].powi(2)
                + bone.rest_local.shift[2].powi(2))
            .sqrt();
            assert!((d - rest_len).abs() < 1e-12);
        }
    }

    // Twist share 0.5 halves the elbow twist step.
    let full = evaluate_unreal_rig(15.0, 50.0, 120.0, 0.0, 5.0);
    let split = evaluate_unreal_rig(15.0, 50.0, 120.0, 0.5, 5.0);
    assert!((full.elbow_twist_step_deg - 120.0).abs() < 1e-9);
    assert!((split.elbow_twist_step_deg - 60.0).abs() < 1e-9);
    assert_eq!(split.joints.len(), 5);
    assert_eq!(split.names.len(), 5);
    assert_eq!(split.linear_top.len(), 19);
    assert_eq!(split.bf_top.len(), 19);
}
