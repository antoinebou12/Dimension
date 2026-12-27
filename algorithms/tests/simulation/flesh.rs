use algorithms::simulation::flesh::Flesh;
use algorithms::simulation::skinning::{Movement, dual_quaternion, linear};
use std::f64::consts::PI;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

fn arm() -> Flesh {
    Flesh::arm([0.3, 0.04, 0.012], [20, 12, 2], 5e3)
}

/// Moves the forearm to an angle within `frames` frames, and waits as long.
fn bend(arm: &mut Flesh, axis: [f64; 3], angle: f64, frames: u32) -> [Movement; 2] {
    let pose = |part: f64| {
        [
            Movement::NONE,
            Movement::around([0.0; 3], axis, part * angle),
        ]
    };
    for frame in 1..=2 * frames {
        let part = (f64::from(frame) / f64::from(frames)).min(1.0);
        arm.step(1.0 / 60.0, pose(part));
    }
    pose(1.0)
}

/// The volume of the arm if a formula moves its skin.
fn skinned(arm: &Flesh, skin: impl Fn([f64; 3], &[f64]) -> [f64; 3]) -> f64 {
    let each = arm.start.iter().zip(&arm.shares);
    let points: Vec<_> = each.map(|(p, shares)| skin(*p, shares)).collect();
    arm.volume_at(&points)
}

#[test]
fn an_arm_at_rest_stays_at_rest() {
    let mut arm = arm();
    arm.step(0.5, [Movement::NONE; 2]);
    for (now, start) in arm.points.iter().zip(&arm.start) {
        assert!((0..3).all(|k| (now[k] - start[k]).abs() < 1e-12));
    }
}

#[test]
fn flesh_keeps_its_volume_where_a_linear_mix_loses_it() {
    for (axis, angle) in [(X, 0.8 * PI), (Z, 0.6 * PI)] {
        let mut arm = arm();
        let before = arm.volume();
        let bones = bend(&mut arm, axis, angle, 60);
        let thin = skinned(&arm, |p, shares| linear(p, &bones, shares)) / before;
        let round = skinned(&arm, |p, shares| dual_quaternion(p, &bones, shares)) / before;
        let flesh = arm.volume() / before;
        assert!((flesh - 1.0).abs() < 0.02, "{flesh}");
        assert!(thin < 0.97, "{thin}");
        assert!((round - 1.0).abs() < 0.5 * (1.0 - thin), "{round}");
    }
}

#[test]
fn flesh_swings_when_the_arm_stops() {
    let mut arm = arm();
    // A ring of the skin in the middle of the upper arm.
    let ring: Vec<_> = (0..12).map(|k| (5 * 3 + 2) * 12 + k).collect();
    // The whole arm moves sideways, and stops at once.
    let at = |y: f64| {
        let shift = Movement {
            shift: [0.0, y, 0.0],
            ..Movement::NONE
        };
        [shift, shift]
    };
    for frame in 1..=20 {
        arm.step(1.0 / 60.0, at(0.02 * f64::from(frame)));
    }
    let away = |arm: &Flesh| {
        let each = ring.iter().map(|&i| arm.points[i][1] - arm.start[i][1]);
        each.sum::<f64>() / 12.0 - 0.4
    };
    let (mut most, mut least) = (f64::MIN, f64::MAX);
    for _ in 0..60 {
        arm.step(1.0 / 60.0, at(0.4));
        most = most.max(away(&arm));
        least = least.min(away(&arm));
    }
    // It goes too far, and swings back.
    assert!(most > 0.001, "{most}");
    assert!(least < -0.001, "{least}");
    for _ in 0..600 {
        arm.step(1.0 / 60.0, at(0.4));
    }
    assert!(away(&arm).abs() < 1e-4);
}

#[test]
fn the_skin_of_a_bent_elbow_does_not_go_through_itself() {
    let nearest = |gap: bool| {
        let mut arm = Flesh::arm([0.3, 0.04, 0.012], [24, 12, 2], 5e3);
        let wanted = arm.gap;
        if !gap {
            arm.gap = 0.0;
        }
        bend(&mut arm, Z, 0.8 * PI, 60);
        let skin: Vec<_> = arm.skin.iter().map(|corners| corners[0]).collect();
        let distance = |points: &[[f64; 3]], a: usize, b: usize| {
            (0..3)
                .map(|k| (points[a][k] - points[b][k]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        let mut nearest = f64::MAX;
        for &a in &skin {
            for &b in &skin {
                if distance(&arm.start, a, b) > 2.5 * wanted {
                    nearest = nearest.min(distance(&arm.points, a, b) / wanted);
                }
            }
        }
        nearest
    };
    assert!(nearest(true) > 0.7, "{}", nearest(true));
    assert!(nearest(false) < 0.5, "{}", nearest(false));
}
