//! Every IK solver on the same poses, checked against the arm itself and not the solver's word.

use kinematics::{
    Armature, CcdIk, FabrikIk, FabrikSqpIk, Follower, HalleyIk, HessianIk, IkMethod, JacobianIk,
    JointData, JointVariant, PrismaticJoint, Revolute2dJoint, RevoluteJoint, SphericalJoint,
    hessian_snapshot,
};
use mathlib::cg::{matrix4f_identity, vector3};
use mathlib::{Matrix4f, Quat4f, Vector3f};

type Solve = fn(&mut Armature, usize, Vector3f) -> f32;

const SOLVERS: [(&str, Solve); 6] = [
    ("FABRIK", |a, e, t| {
        FabrikIk::new(a, e, t).with_max_iters(100).solve()
    }),
    ("FABRIK+SQP", |a, e, t| FabrikSqpIk::new(a, e, t).solve()),
    ("CCD", |a, e, t| {
        CcdIk::new(a, e, t).with_max_iters(200).solve()
    }),
    ("Jacobian", |a, e, t| {
        JacobianIk::new(a, e, t).with_max_iters(100).solve()
    }),
    ("Hessian", |a, e, t| {
        HessianIk::new(a, e, t).with_max_iters(100).solve()
    }),
    ("Halley", |a, e, t| {
        HalleyIk::new(a, e, pose(&t))
            .with_position_only(true)
            .with_max_iters(100)
            .solve()
    }),
];

fn pose(p: &Vector3f) -> Matrix4f {
    let mut m = matrix4f_identity();
    for i in 0..3 {
        m.set(i, 3, p.get(i));
    }
    m
}

fn chain(joints: impl IntoIterator<Item = JointVariant>) -> Armature {
    let mut joints = joints.into_iter().map(JointData::new);
    let mut arm = Armature::new(joints.next().unwrap());
    for (i, joint) in joints.enumerate() {
        arm.add_child(i, i + 1, joint);
    }
    arm.update_kinematics();
    arm
}

fn offset(i: usize) -> Vector3f {
    vector3(if i == 0 { 0.0 } else { 1.0 }, 0.0, 0.0)
}

fn planar(angles: &[f32]) -> Armature {
    let joint = |(i, a): (usize, &f32)| {
        JointVariant::Revolute2d(Revolute2dJoint::at(offset(i).get(0), 0.0, *a))
    };
    chain(angles.iter().enumerate().map(joint))
}

fn spherical(angles: &[[f32; 3]]) -> Armature {
    let joint = |(i, a): (usize, &[f32; 3])| {
        let q = Quat4f::from_euler_angles(a[0], a[1], a[2]);
        JointVariant::Spherical(SphericalJoint::new(offset(i), q))
    };
    chain(angles.iter().enumerate().map(joint))
}

/// Axes alternate between z, y and x, as in a robot arm.
fn robot(angles: &[f32]) -> Armature {
    let joint = |(i, a): (usize, &f32)| {
        let axis = [(0.0, 0.0, 1.0), (0.0, 1.0, 0.0), (1.0, 0.0, 0.0)][i % 3];
        JointVariant::Revolute(RevoluteJoint::new(offset(i), axis, *a))
    };
    chain(angles.iter().enumerate().map(joint))
}

fn distance(arm: &Armature, node: usize, target: &Vector3f) -> f32 {
    (&arm.end_effector_position(node) - target).norm()
}

/// Solves from `arm` to where the tip of `goal` is, and measures the real error.
fn check(name: &str, solve: Solve, arm: &Armature, goal: &Armature, limit: f32) {
    let tip = arm.tree().num_nodes() - 1;
    let target = goal.end_effector_position(tip);
    let mut arm = arm.clone();
    let reported = solve(&mut arm, tip, target.clone());
    let real = distance(&arm, tip, &target);
    assert!(real < limit, "{name} is {real} away from the target");
    assert!(
        (real - reported).abs() < 1e-4,
        "{name} reports {reported}, but is {real} away"
    );
}

#[test]
fn bent_planar_arms_reach_their_target() {
    for (name, solve) in SOLVERS {
        let start = planar(&[0.4, -0.7, 1.1, 0.3, 0.0]);
        let goal = planar(&[1.2, 0.5, 0.4, 0.6, 0.0]);
        check(name, solve, &start, &goal, 1e-2);
    }
}

#[test]
fn bent_spherical_arms_reach_their_target() {
    for (name, solve) in SOLVERS {
        let start = spherical(&[
            [0.9, 0.4, -0.7],
            [0.2, 1.0, 0.5],
            [-0.6, 0.3, 0.8],
            [0.0; 3],
        ]);
        let goal = spherical(&[
            [0.1, -0.8, 1.4],
            [0.7, 0.2, -0.5],
            [0.3, 0.9, 0.1],
            [0.0; 3],
        ]);
        check(name, solve, &start, &goal, 1e-2);
    }
}

#[test]
fn bent_robot_arms_reach_their_target() {
    for (name, solve) in SOLVERS {
        // FABRIK moves points freely and finds the hinge angles afterwards, so it gets close
        // but does not have to arrive when the axes differ.
        let limit = if name == "FABRIK" { 0.3 } else { 1e-2 };
        let start = robot(&[0.4, 0.5, -0.3, 0.9, -0.5, 0.2, 0.0]);
        let goal = robot(&[-0.3, 0.9, 0.4, 0.2, 0.6, -0.7, 0.0]);
        check(name, solve, &start, &goal, limit);
    }
}

#[test]
fn straight_arms_can_fold_back() {
    // Target on the line of the arm: every gradient and every rotation toward it is zero.
    for (name, solve) in SOLVERS {
        let mut arm = planar(&[0.0; 5]);
        solve(&mut arm, 4, vector3(2.5, 0.0, 0.0));
        let error = distance(&arm, 4, &vector3(2.5, 0.0, 0.0));
        assert!(error < 1e-2, "{name} stays {error} away");
    }
}

#[test]
fn limits_hold_and_the_rest_of_the_arm_makes_up_for_them() {
    let limited = |angles: [f32; 5]| {
        let mut arm = planar(&angles);
        for node in &mut arm.tree_mut().nodes[1..] {
            if let JointVariant::Revolute2d(r) = &mut node.data.joint {
                (r.angle_min, r.angle_max) = (Some(-0.6), Some(0.6));
            }
        }
        arm.update_kinematics();
        arm
    };
    for (name, solve) in SOLVERS {
        let start = limited([0.0, 0.1, 0.1, 0.1, 0.0]);
        let goal = limited([1.0, 0.6, 0.6, 0.2, 0.0]);
        let target = goal.end_effector_position(4);
        let mut arm = start.clone();
        solve(&mut arm, 4, target.clone());
        for angle in &arm.pack()[1..] {
            assert!(angle.abs() <= 0.6 + 1e-6, "{name} bends a joint to {angle}");
        }
        let limit = if name == "FABRIK" { 0.1 } else { 0.02 };
        let error = distance(&arm, 4, &target);
        assert!(error < limit, "{name} stays {error} away");
    }
}

#[test]
fn slides_may_extend_as_far_as_they_need() {
    for (name, solve) in SOLVERS {
        if name == "FABRIK" || name == "CCD" {
            continue; // They only turn joints.
        }
        let slide = PrismaticJoint::new(
            vector3(1.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            0.5,
        );
        let mut arm = chain([
            JointVariant::Revolute(RevoluteJoint::new(offset(0), (0.0, 0.0, 1.0), 0.3)),
            JointVariant::Prismatic(slide),
            JointVariant::Revolute(RevoluteJoint::new(offset(1), (0.0, 0.0, 1.0), 0.0)),
        ]);
        let target = vector3(2.0, 6.0, 0.0);
        solve(&mut arm, 2, target.clone());
        let error = distance(&arm, 2, &target);
        assert!(error < 1e-2, "{name} stays {error} away");
    }
}

#[test]
fn hessian_matches_second_differences() {
    let slide = PrismaticJoint::new(
        vector3(1.0, 0.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.3, 0.5, 0.0),
        0.2,
    );
    let mut arm = chain([
        JointVariant::Revolute(RevoluteJoint::new(offset(0), (0.0, 0.0, 1.0), 0.3)),
        JointVariant::Revolute(RevoluteJoint::new(offset(1), (0.0, 1.0, 0.0), -0.5)),
        JointVariant::Prismatic(slide),
        JointVariant::Revolute(RevoluteJoint::new(offset(1), (1.0, 0.0, 0.0), 0.7)),
        JointVariant::Revolute(RevoluteJoint::new(
            vector3(0.4, 0.9, 0.2),
            (0.0, 0.0, 1.0),
            0.0,
        )),
    ]);
    let target = vector3(0.5, 2.0, -1.0);
    let (hessian, n, _) = hessian_snapshot(&mut arm, 4, target.clone()).unwrap();
    let at = arm.pack();
    let mut value = |changes: [(usize, f32); 2]| {
        let mut theta = at.clone();
        for (i, by) in changes {
            theta[i] += by;
        }
        arm.unpack(&theta);
        0.5 * f64::from(distance(&arm, 4, &target)).powi(2)
    };
    let h = 0.03;
    for i in 0..n {
        for j in 0..n {
            let measured =
                (value([(i, h), (j, h)]) - value([(i, h), (j, -h)]) - value([(i, -h), (j, h)])
                    + value([(i, -h), (j, -h)]))
                    / (4.0 * f64::from(h * h));
            let got = hessian[i * n + j];
            assert!(
                (got - measured).abs() < 0.02,
                "H[{i}][{j}] is {got}, measured {measured}"
            );
        }
    }
}

/// Three sides of a triangle leave no choice for the angle of the elbow.
#[test]
fn an_arm_with_two_links_obeys_the_law_of_cosines() {
    let (a, b) = (1.0_f32, 0.7_f32);
    for method in IkMethod::ALL {
        for (x, y) in [(1.2, 0.4), (-0.3, 0.9), (0.5, -1.1)] {
            let hinge = |x: f32| JointVariant::Revolute2d(Revolute2dJoint::at(x, 0.0, 0.8));
            let mut arm = chain([hinge(0.0), hinge(a), hinge(b)]);
            let end = method.solve_to(&mut arm, 2, vector3(x, y, 0.0), 100, 1e-5);
            assert!(
                end.distance < 1e-4 && end.iterations <= 100,
                "{method:?}: {end:?}"
            );
            let cosine = (x * x + y * y - a * a - b * b) / (2.0 * a * b);
            let elbow = arm.pack()[1];
            assert!((elbow.cos() - cosine).abs() < 1e-3, "{method:?}: {elbow}");
        }
    }
}

#[test]
fn every_method_follows_a_moving_target() {
    for method in IkMethod::ALL {
        let mut arm = Follower::new(planar(&[0.5, 0.4, 0.4, 0.3, 0.0]), 4, method);
        let target = |step: usize| {
            let angle = 0.02 * step as f32;
            vector3(1.4 + 0.8 * angle.cos(), 1.6 + 0.8 * angle.sin(), 0.0)
        };
        for _ in 0..30 {
            arm.step(target(0));
        }
        let (mut iterations, mut jolt) = (0, 0.0_f32);
        for step in 1..=315 {
            let before = arm.arm().pack();
            arm.rehearse(target(step), 3);
            assert_eq!(before, arm.arm().pack(), "a rehearsal moves nothing");
            let end = arm.step(target(step));
            let real = distance(arm.arm(), 4, &target(step));
            assert!(
                real < 2e-3 && (real - end.distance).abs() < 1e-4,
                "{method:?}: {end:?}"
            );
            iterations += end.iterations;
            jolt = jolt.max(end.jolt);
        }
        // The target moves 16 mm at a time, so few iterations and small changes are enough.
        assert!(iterations <= 6 * 315, "{method:?}: {iterations}");
        // Newton's step is long along turns that hardly move the tip, so this method sometimes jumps
        // to another pose with the tip in the same place. No other one does.
        let calm = jolt < 0.05;
        assert_eq!(calm, method != IkMethod::Hessian, "{method:?}: {jolt}");
    }
}
