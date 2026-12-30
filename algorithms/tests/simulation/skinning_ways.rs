//! Eight ways to move the same skin, against what must hold for all of them.

use algorithms::simulation::skinning::arm::{Arm, Way};
use algorithms::simulation::skinning::centers::centers;
use algorithms::simulation::skinning::mush::{DirectMush, Mush};
use algorithms::simulation::skinning::twist::take_apart;
use algorithms::simulation::skinning::{Movement, linear};
use std::f64::consts::PI;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];
const RADIUS: f64 = 0.045;

fn arm() -> Arm {
    Arm::new(|_, _| RADIUS, 0.28, 48, 20)
}

/// An arm that is thicker at some places, and not round.
fn bumpy() -> Arm {
    Arm::new(
        |x, a| 0.04 + 0.01 * (25.0 * x + 2.0 * a).sin(),
        0.28,
        48,
        20,
    )
}

fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn largest_gap(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| far(*a, *b))
        .fold(0.0, f64::max)
}

/// The forearm twists around itself, and then the elbow bends.
fn pose(elbow: f64, twist: f64) -> [Movement; 2] {
    let twist = Movement::around([0.0; 3], X, twist);
    [
        Movement::NONE,
        twist.then(Movement::around([0.0; 3], Z, elbow)),
    ]
}

#[test]
fn the_skin_rests_and_turns_with_the_whole_body() {
    let arm = bumpy();
    let whole = Movement::around([0.3, -0.2, 0.5], [1.0, -2.0, 0.7], 2.4);
    for way in Way::ALL {
        let rest = arm.posed(way, [Movement::NONE; 2]);
        assert!(largest_gap(&rest, &arm.points) < 1e-9, "{way:?}");
        assert!((arm.volume(&rest, 0.1) - 1.0).abs() < 1e-7, "{way:?}");
        // Straight, and with a bent and twisted elbow.
        for bones in [[Movement::NONE; 2], pose(1.3, 1.1)] {
            let still = arm.posed(way, bones);
            let expected: Vec<_> = still.iter().map(|p| whole.apply(*p)).collect();
            let found = arm.posed(way, bones.map(|b| b.then(whole)));
            assert!(largest_gap(&found, &expected) < 1e-9, "{way:?}");
        }
    }
}

#[test]
fn after_half_a_turn_only_linear_blending_collapses() {
    let arm = arm();
    // Not exactly half a turn, because then both ways around are the same.
    let bones = pose(0.0, 0.999 * PI);
    let left = |way: Way| arm.volume(&arm.posed(way, bones), RADIUS);
    // The points right at the joint land on the bone.
    let thinnest = |way: Way| {
        let points = arm.posed(way, bones);
        let middles = arm.middles(&points);
        let far = |i: usize| far(points[i], middles[i / 20]);
        (0..48 * 20).map(far).fold(f64::INFINITY, f64::min) / RADIUS
    };
    assert!(left(Way::Linear) < 0.1, "{}", left(Way::Linear));
    assert!(thinnest(Way::Linear) < 0.2, "{}", thinnest(Way::Linear));
    for way in [
        Way::DualQuaternion,
        Way::SphericalBlend,
        Way::BulgeFree,
        Way::TwistAndBend,
        Way::Centers,
    ] {
        assert!(left(way) > 0.95, "{way:?}: {}", left(way));
        assert!(thinnest(way) > 0.99, "{way:?}: {}", thinnest(way));
    }
    for way in [Way::DeltaMush, Way::DirectMush] {
        // They start from the thin skin and can only repair a part of it.
        assert!(left(way) > 0.6, "{way:?}: {}", left(way));
    }
}

/// How far the skin is away from the nearest bone, for the farthest point of the straight part.
fn thickness(arm: &Arm, points: &[[f64; 3]], elbow: f64) -> f64 {
    let bone = |p: [f64; 3], way: [f64; 2]| {
        let along = (p[0] * way[0] + p[1] * way[1]).clamp(0.0, 1.0);
        far(p, [along * way[0], along * way[1], 0.0])
    };
    let near = arm.points.iter().zip(points);
    let near = near.filter(|(rest, _)| rest[0].abs() < 0.2);
    let far = near.map(|(_, p)| bone(*p, [-1.0, 0.0]).min(bone(*p, [elbow.cos(), elbow.sin()])));
    far.fold(0.0, f64::max) / RADIUS
}

#[test]
fn only_dual_quaternions_get_thick_at_a_bent_elbow() {
    let arm = arm();
    let found = |way: Way| thickness(&arm, &arm.posed(way, pose(2.0, 0.0)), 2.0);
    assert!(found(Way::DualQuaternion) > 1.25);
    assert!((found(Way::BulgeFree) - 1.0).abs() < 1e-3);
    for way in [Way::Linear, Way::TwistAndBend, Way::Centers] {
        assert!(found(way) < 1.12, "{way:?}: {}", found(way));
    }
}

#[test]
fn a_center_is_the_middle_of_the_points_with_the_same_shares() {
    let arm = arm();
    let all = centers(&arm.points, &arm.triangles, &arm.shares, 0.1);
    for (point, center) in arm.points.iter().zip(&all) {
        if point[0].abs() < 0.06 && point[1].hypot(point[2]) > 0.01 {
            // Right below the point, on the axis of the arm.
            assert!(center[1].hypot(center[2]) < 1e-3, "{center:?}");
            assert!((center[0] - point[0]).abs() < 0.01, "{center:?} {point:?}");
        }
    }
}

#[test]
fn a_turn_is_a_twist_and_then_a_bend() {
    for (twist, bend) in [(0.0, 1.0), (3.0, 0.4), (-2.5, 2.0), (1.0, 0.0)] {
        let whole = pose(bend, twist)[1];
        let (angle, rest) = take_apart(whole.turn, X);
        assert!((angle - twist).abs() < 1e-9, "{angle} {twist}");
        let rest = Movement {
            turn: rest,
            shift: [0.0; 3],
        };
        let again = Movement::around([0.0; 3], X, angle).then(rest);
        let point = [0.3, -0.7, 0.2];
        assert!(far(again.apply(point), whole.apply(point)) < 1e-12);
        // Both signs of a quaternion are the same turn.
        let (other, _) = take_apart(whole.turn.map(|x| -x), X);
        assert!((other - angle).abs() < 1e-9);
    }
}

#[test]
fn smoothing_repairs_a_skin_that_is_torn_at_the_joint() {
    // A skin where each point listens to one bone only, so it tears at the joint.
    let arm = arm();
    let hard: Vec<Vec<f64>> = arm
        .points
        .iter()
        .map(|p| {
            if p[0] < 0.0 {
                vec![1.0, 0.0]
            } else {
                vec![0.0, 1.0]
            }
        })
        .collect();
    let bones = pose(1.2, 0.0);
    let torn: Vec<_> = arm
        .points
        .iter()
        .zip(&hard)
        .map(|(p, s)| linear(*p, &bones, s))
        .collect();
    let longest = |points: &[[f64; 3]]| {
        let edges = arm.triangles.iter().flat_map(|[a, b, c]| [[a, b], [b, c]]);
        let torn = edges.filter(|[a, b]| arm.points[**a][0] * arm.points[**b][0] < 0.0);
        let lengths = torn.map(|[a, b]| far(points[*a], points[*b]));
        lengths.fold(0.0, f64::max)
    };
    let direct = DirectMush::new(&arm.points, &arm.triangles, &hard, 40, 0.8);
    let repaired = Mush::new(&arm.points, &arm.triangles, 40, 0.8).repair(&torn);
    assert!(longest(&torn) > 0.05);
    assert!(longest(&repaired) < 0.5 * longest(&torn));
    assert!(longest(&direct.posed(&bones)) < 0.5 * longest(&torn));
}
