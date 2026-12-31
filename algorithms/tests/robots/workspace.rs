use algorithms::robots::chain::{Chain, Link};
use algorithms::robots::workspace::{FlatArm, ReachMap};
use algorithms::statistic::Pcg32;
use std::f64::consts::{FRAC_PI_2, PI};

/// The formulas against trying all directions one after the other.
#[test]
fn the_rings_of_a_flat_arm_are_where_poses_exist() {
    let mut random = Pcg32::new(2);
    let tries = 720;
    for _ in 0..150 {
        let arm = FlatArm {
            lengths: [0; 3].map(|_| 0.1 + random.unit()),
        };
        let distance = 2.5 * random.unit();
        let mut count = 0;
        for i in 0..tries {
            let direction = 2.0 * PI * (f64::from(i) + 0.5) / f64::from(tries);
            let Some([a, b, c]) = arm.pose([distance, 0.0], direction, 1.0) else {
                continue;
            };
            count += 1;
            let hand = Chain::flat(&arm.lengths).hand(&[a, b, c]);
            assert!((hand.place[0] - distance).abs() < 1e-6 && hand.place[1].abs() < 1e-6);
        }
        let tried = f64::from(count) / f64::from(tries);
        let range = arm.directions(distance);
        let share = range.map_or(0.0, |[low, high]| (high - low) / PI);
        assert!(
            (tried - share).abs() < 0.01,
            "{arm:?} {distance}: {tried} {share}"
        );
        let inside = |ring: [f64; 2]| distance >= ring[0] && distance <= ring[1];
        assert_eq!(inside(arm.reachable()), range.is_some());
        let everywhere = arm.dexterous().into_iter().any(inside);
        assert_eq!(everywhere, share > 1.0 - 1e-9, "{arm:?} {distance}");
    }
}

/// With three free axes that meet in the wrist, the rings of the flat arm are balls in space.
#[test]
fn random_poses_fill_the_same_regions_in_space() {
    let [upper, fore, hand] = [0.5, 0.35, 0.12];
    let arm = Chain {
        links: vec![
            Link::hinge(0.0, FRAC_PI_2, 0.0, PI),
            Link::hinge(upper, 0.0, 0.0, PI),
            Link::hinge(0.0, FRAC_PI_2, 0.0, PI),
            Link::hinge(0.0, FRAC_PI_2, fore, PI),
            Link::hinge(0.0, -FRAC_PI_2, 0.0, PI),
            Link::hinge(0.0, 0.0, hand, PI),
        ],
    };
    let flat = FlatArm {
        lengths: [upper, fore, hand],
    };
    let mut map = ReachMap::new([0.0; 3], 1.0, 10, 1);
    map.add(&arm, 400_000);
    let reach = flat.reachable()[1];
    let ring = flat.dexterous()[0];
    let half = 0.5 * map.size() * 3.0_f64.sqrt();
    let (mut full, mut outside) = (0, 0);
    for i in 0..1000 {
        let at = [i % 10, i / 10 % 10, i / 100].map(|k| -0.9 + 0.2 * f64::from(k));
        let far = at.iter().map(|x| x * x).sum::<f64>().sqrt();
        if far - half > ring[0] && far + half < ring[1] {
            full += 1;
            assert!(map.share(at) > 0.9, "{at:?}: {}", map.share(at));
        } else if far - half > reach {
            outside += 1;
            assert_eq!(map.share(at), 0.0);
        }
    }
    assert!(full > 20 && outside > 100, "{full} {outside}");
}
