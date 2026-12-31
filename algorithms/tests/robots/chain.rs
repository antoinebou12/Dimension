use algorithms::robots::chain::{Chain, product_of_exponentials};
use algorithms::robots::pose::{Pose, turn_from};
use algorithms::statistic::Pcg32;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

pub fn arms() -> [Chain; 6] {
    [
        Chain::flat(&[0.7, 0.4]),
        Chain::elbow(0.3, 0.5, 0.4),
        Chain::scara(),
        Chain::puma560(),
        Chain::ur5(),
        Chain::seven(),
    ]
}

/// Random positions of all joints within their limits.
pub fn anywhere(chain: &Chain, random: &mut Pcg32) -> Vec<f64> {
    let links = chain.links.iter();
    links
        .map(|link| link.range[0] + (link.range[1] - link.range[0]) * random.unit())
        .collect()
}

fn assert_same(a: &Pose, b: &Pose, limit: f64, what: &str) {
    let numbers = |pose: &Pose| [pose.place, pose.turn[0], pose.turn[1], pose.turn[2]].concat();
    for (x, y) in numbers(a).iter().zip(numbers(b)) {
        assert!((x - y).abs() < limit, "{what}: {a:?} and {b:?}");
    }
}

#[test]
fn a_flat_arm_follows_the_formula_of_the_textbook() {
    let [a, b] = [0.7, 0.4];
    for step in 0..50 {
        let (q, r) = (0.13 * f64::from(step), 2.0 - 0.21 * f64::from(step));
        let hand = Chain::flat(&[a, b]).hand(&[q, r]);
        let x = a * q.cos() + b * (q + r).cos();
        let y = a * q.sin() + b * (q + r).sin();
        assert_same(
            &hand,
            &Pose::new([x, y, 0.0], [0.0, 0.0, q + r]),
            1e-12,
            "flat",
        );
    }
}

/// The numbers come from the manual of P. Corke's Robotics Toolbox and from the maker of the UR5.
#[test]
fn known_robots_have_their_hands_where_their_makers_say() {
    let puma = Chain::puma560();
    let rest = puma.hand(&[0.0; 6]);
    assert_same(
        &rest,
        &Pose::new([0.4521, -0.15, 0.4318], [0.0; 3]),
        1e-4,
        "Puma at rest",
    );
    let ready = puma.hand(&[0.0, FRAC_PI_4, PI, 0.0, FRAC_PI_4, 0.0]);
    let want = Pose::new([0.5963, -0.1501, -0.0144], [0.0, FRAC_PI_2, 0.0]);
    assert_same(&ready, &want, 1e-4, "Puma at work");
    let [x, y, z] = Chain::ur5().hand(&[0.0; 6]).place;
    assert!(
        (x + 0.81725).abs() < 1e-9 && (y + 0.19145).abs() < 1e-9 && (z + 0.005_491).abs() < 1e-9
    );
}

#[test]
fn both_ways_lead_to_the_same_hand() {
    let mut random = Pcg32::new(3);
    for chain in arms() {
        let (screws, home) = chain.screws();
        for _ in 0..40 {
            let at = anywhere(&chain, &mut random);
            let hand = chain.hand(&at);
            assert_same(
                &hand,
                &product_of_exponentials(&screws, &home, &at),
                1e-12,
                "screws",
            );
            assert_same(&hand, &chain.frames(&at)[at.len()], 1e-12, "frames");
            for (link, at) in chain.links.iter().zip(&at) {
                assert_same(&link.pose(*at), &link.partly(*at, 4.0), 1e-12, "four moves");
            }
        }
    }
}

#[test]
fn the_jacobian_is_the_slope_of_the_hand() {
    let mut random = Pcg32::new(9);
    let small = 1e-5;
    for chain in arms() {
        let at = anywhere(&chain, &mut random);
        for (joint, column) in chain.jacobian(&at).iter().enumerate() {
            let moved = |by: f64| {
                let mut at = at.clone();
                at[joint] += by;
                chain.hand(&at)
            };
            let (before, after) = (moved(-small), moved(small));
            let turn = turn_from(&before.turn, &after.turn);
            for k in 0..3 {
                let shift = after.place[k] - before.place[k];
                assert!((shift / (2.0 * small) - column[k]).abs() < 1e-8);
                assert!((turn[k] / (2.0 * small) - column[3 + k]).abs() < 1e-8);
            }
        }
    }
}
