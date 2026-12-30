use std::f64::consts::PI;

use algorithms::mechanics::suction_cup::{Cup, Hold, OUTSIDE, Pull, SuctionCup};

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not close to {b}");
}

/// A cup with a radius of 4 cm, pressed on until a share of the air is left.
fn pressed(left: f64) -> SuctionCup {
    SuctionCup::press(Cup::new(0.04), left)
}

fn pulled(left: f64, force: f64, degrees: f64) -> SuctionCup {
    SuctionCup {
        pull: Pull {
            force,
            angle: degrees.to_radians(),
        },
        ..pressed(left)
    }
}

#[test]
fn the_dome_is_in_balance_and_the_air_below_keeps_boyles_law() {
    for force in [0.0, 100.0, 300.0, 400.0] {
        let cup = pulled(0.1, force, 0.0);
        let volume = cup.cup.volume(cup.dome());
        close(cup.pressure() * volume, cup.air, 1e-9);
        let spring = cup.cup.stiffness * (cup.cup.dome - cup.dome());
        close(force + spring, 0.5 * cup.suction(), 1e-6);
        // A stronger pull makes the space larger and the air thinner.
        let weaker = pulled(0.1, force - 1.0, 0.0);
        assert!(cup.dome() > weaker.dome() && cup.pressure() < weaker.pressure());
    }
    // A cup that was not pressed keeps its shape and the pressure of the air.
    let loose = pressed(1.0);
    close(loose.dome(), loose.cup.dome, 1e-12);
    close(loose.pressure(), OUTSIDE, 1e-6);
}

#[test]
fn it_comes_off_when_the_pull_is_the_pressure_times_the_area() {
    let whole = OUTSIDE * Cup::new(0.04).area();
    close(whole, 509.3, 0.1);
    let mut last = whole;
    for left in [0.001, 0.1, 0.3, 0.6] {
        let [opens, _] = pressed(left).limits(0.0);
        let cup = pulled(left, opens, 0.0);
        // At this moment, the rim does not press on the plate anywhere.
        close(cup.suction(), opens, 1e-6 * whole);
        assert!(opens < last, "{opens}");
        last = opens;
    }
    let [best, _] = pressed(0.001).limits(0.0);
    assert!(best > 0.99 * whole);
}

#[test]
fn the_push_along_the_rim_carries_the_force_and_the_moment() {
    // Once with the whole rim on the plate, and once with an open side.
    for (force, open) in [(150.0, false), (330.0, true)] {
        let cup = pulled(0.1, force, 90.0);
        let rim = cup.rim().expect("it is still on");
        assert_eq!(rim.touching < PI, open, "{rim:?}");
        let count = 20_000;
        let part = 2.0 * PI / f64::from(count);
        let sum = |of: &dyn Fn(f64) -> f64| -> f64 {
            (0..count).map(|i| part * of(f64::from(i) * part)).sum()
        };
        let r = cup.cup.radius;
        close(sum(&|a| r * rim.push(a)), cup.suction(), 1e-3);
        let moment = sum(&|a| r * r * a.cos() * rim.push(a));
        close(moment, force * cup.cup.handle, 1e-4);
        // The far side is the one that lifts, and no place pushes and lifts at once.
        assert_eq!(rim.lift(PI) > 0.0, open);
        assert!(
            (0..60).all(|i| rim.push(0.1 * f64::from(i)) * rim.lift(0.1 * f64::from(i)) == 0.0)
        );
    }
}

#[test]
fn half_the_gap_holds_eight_times_as_long() {
    let time = |gap: f64| {
        let mut cup = pulled(0.1, 200.0, 0.0);
        cup.cup.gap = gap;
        cup.holds_for()
    };
    let (rough, smooth) = (time(2e-6), time(1e-6));
    close(smooth / rough, 8.0, 0.01);
    // The first drop of air, from the formula by hand.
    let cup = pulled(0.1, 200.0, 0.0);
    let squares = OUTSIDE.powi(2) - cup.pressure().powi(2);
    let by_hand = 2.0 * PI * 0.04 * 1e-18 * squares / (24.0 * 1.8e-5 * 0.0032);
    close(cup.leak() / by_hand, 1.0, 1e-9);
}

#[test]
fn a_leak_ends_in_a_cup_that_opens_from_one_side_and_falls_off() {
    let mut cup = pulled(0.1, 120.0, 60.0);
    let expected = cup.holds_for();
    let mut opened = None;
    while cup.hold() != Hold::Off {
        cup.step(0.02 * cup.fills_in());
        if cup.hold() == Hold::Opens {
            opened.get_or_insert(cup.time);
        }
        assert!(cup.time < 1e6, "{cup:?}");
    }
    let opened = opened.expect("the side opens first");
    close(opened / expected, 1.0, 0.03);
    // The opening starts with a height of zero, but it feeds itself: more air, less push, more opening.
    assert!(cup.time - opened < 0.02 * opened, "{opened} {}", cup.time);
}
