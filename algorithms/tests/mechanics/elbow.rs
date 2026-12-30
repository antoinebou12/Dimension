use algorithms::mechanics::muscle::elbow::*;
use algorithms::mechanics::muscle::flesh::Flesh;
use algorithms::mechanics::muscle::tendon::*;
use algorithms::mechanics::muscle::*;
use std::f64::consts::FRAC_PI_2;

const BICEPS: Muscle = Muscle {
    strength: 1000.0,
    fiber: 0.13,
    tendon: 0.15,
    fastest: 10.0,
};

#[test]
fn a_muscle_gives_its_full_force_at_rest_and_none_at_its_largest_speed() {
    for activation in [0.1, 0.5, 1.0] {
        let expected = activation * 1000.0;
        assert!((BICEPS.force(activation, 0.28, 0.0) - expected).abs() < 1e-9);
        // With an elastic tendon, at the length where the fibers end up at their best length.
        let whole = 0.13 + 0.15 * (1.0 + strain(activation));
        let mut unit = Unit::new(BICEPS, whole);
        for _ in 0..3000 {
            unit.advance(activation, whole, 1e-3);
        }
        assert!((unit.stretch() - 1.0).abs() < 1e-6);
        assert!((unit.force(whole) / expected - 1.0).abs() < 1e-5);
    }
    // 10 lengths of the fibers per second.
    assert!(BICEPS.force(1.0, 0.28, 1.3).abs() < 1e-9);
    assert!(BICEPS.force(1.0, 0.28, 1.2) > 0.0);
    // The tendon gets slack if its end moves faster than the fibers can follow.
    let mut unit = Unit::new(BICEPS, 0.285);
    unit.activation = 1.0;
    unit.settle(0.285);
    let mut whole = 0.285;
    for _ in 0..40 {
        whole -= 1.4e-3;
        unit.advance(1.0, whole, 1e-3);
    }
    assert!(unit.force(whole) < 1.0, "{}", unit.force(whole));
}

#[test]
fn halving_finds_the_length_where_fibers_and_tendon_pull_equally() {
    let mut unit = Unit::new(BICEPS, 0.29);
    unit.activation = 0.7;
    let mut after = unit;
    after.advance(0.7, 0.29, 1e-3);
    for (i, [low, high]) in unit.halvings(0.29, 1e-3, 20).iter().enumerate() {
        assert!((high - low - 0.29 / 2_f64.powi(i as i32)).abs() < 1e-12);
        assert!((*low..=*high).contains(&after.fiber));
    }
    let [fibers, tendon] = unit.compare(after.fiber, 0.29, 1e-3);
    assert!((fibers - tendon).abs() < 1e-6);
    assert!((tendon - after.force(0.29)).abs() < 1e-6);
}

#[test]
fn a_cord_takes_the_shortest_way_around_the_elbow() {
    let bar = Pulley {
        center: [0.0; 2],
        radius: 0.02,
        clockwise: true,
    };
    let (from, to) = ([0.03, 0.2, -0.05], [-0.01, -0.15, 0.04]);
    let way = over(from, to, bar);
    let spot = |angle: f64, z: f64| [0.02 * angle.cos(), 0.02 * angle.sin(), z];
    let far = |a: [f64; 3], b: [f64; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    let [first, last] = way.touch.unwrap();
    for i in 0..=60 {
        for k in 0..=60 {
            let [z, w] = [i, k].map(|v| -0.05 + 0.09 * f64::from(v) / 60.0);
            let around = (0.02 * (first - last)).hypot(w - z);
            let other = far(from, spot(first, z)) + around + far(spot(last, w), to);
            assert!(way.length <= other + 1e-12);
        }
    }
    // The lever of a muscle is how much shorter it gets when the elbow bends.
    for muscle in 0..2 {
        for i in 1..50 {
            let angle = 0.05 * f64::from(i);
            let long = |d: f64| Cord::new(muscle, angle + d).length;
            let slope = (long(-1e-6) - long(1e-6)) / 2e-6;
            assert!((slope - Cord::new(muscle, angle).moment_arm).abs() < 1e-6);
        }
    }
}

#[test]
fn the_arm_holds_a_weight_when_the_torques_are_equal() {
    for (angle, load) in [(0.8, 3.0), (FRAC_PI_2, 8.0), (2.0, 5.0)] {
        let mut arm = Elbow::new();
        arm.load = load;
        arm.nerves = Nerves::Hold {
            angle,
            tension: 0.0,
        };
        arm.advance(3.0);
        assert!((arm.angle - angle).abs() < 2e-3, "{angle} {}", arm.angle);
        // By hand: gravity pulls at the forearm (1.6 kg at 16 cm) and at the weight (34 cm).
        let needed = 9.81 * (1.6 * 0.16 + 0.34 * load) * angle.sin();
        let torque: f64 = arm.torques().iter().sum();
        assert!((torque - needed).abs() < 0.01 * needed);
        // With fixed signals that are weaker or stronger, it goes down or up.
        let signals = arm.signals();
        for (part, way) in [(0.8, -1.0), (1.2, 1.0)] {
            let mut arm = arm.clone();
            arm.nerves = Nerves::Signals(signals.map(|s| part * s));
            arm.advance(0.3);
            assert!(way * (arm.angle - angle) > 0.05, "{angle}: {}", arm.angle);
        }
    }
}

#[test]
fn two_muscles_that_pull_against_each_other_make_the_elbow_stiff() {
    // The signals stay the same during the blow, so only the muscles themselves work against it.
    let give = |tension: f64| {
        let mut arm = Elbow::new();
        (arm.angle, arm.load) = (FRAC_PI_2, 2.0);
        arm.nerves = Nerves::Hold {
            angle: FRAC_PI_2,
            tension,
        };
        arm.rest();
        arm.nerves = Nerves::Signals([arm.units[0].activation, arm.units[1].activation]);
        arm.push = -80.0;
        arm.advance(0.06);
        arm.push = 0.0;
        let mut most = 0.0_f64;
        for _ in 0..30 {
            arm.advance(0.01);
            most = most.max(FRAC_PI_2 - arm.angle);
        }
        most
    };
    let (loose, tense) = (give(0.0), give(0.5));
    assert!(tense < 0.6 * loose, "{tense} {loose}");
}

#[test]
fn both_bellies_keep_their_volume_and_lie_on_the_bone() {
    let mut arm = Elbow::new();
    arm.load = 5.0;
    let mut shape = Shape::new(&arm);
    let straight = shape.bellies.each_ref().map(Flesh::thickness);
    for goal in [2.3, 0.2] {
        arm.nerves = Nerves::Hold {
            angle: goal,
            tension: 0.1,
        };
        for _ in 0..90 {
            arm.advance(1.0 / 60.0);
            shape.follow(&arm, 1.0 / 60.0);
            for belly in &shape.bellies {
                assert!((belly.volume() - 1.0).abs() < 0.02, "{}", belly.volume());
            }
        }
        if goal > 2.0 {
            let bent = shape.bellies.each_ref().map(Flesh::thickness);
            assert!(bent[0] > 1.1 * straight[0], "{bent:?} {straight:?}");
        }
        // The bone has a radius of 12.5 mm here. Only the tendon at the lower end goes closer.
        for belly in &shape.bellies {
            let last = belly.points().len() - 17;
            let depths = belly.points()[..last].iter();
            let nearest = depths.map(|p| p[0].hypot(p[2])).fold(1.0, f64::min);
            assert!(nearest > 0.0105, "{nearest}");
        }
    }
}
