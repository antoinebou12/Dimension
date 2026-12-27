use std::f64::consts::PI;

use algorithms::mechanics::rolling::{Bed, Motion, Rolling, Wheel};
use algorithms::more_statistic::Pcg32;

const GRAVITY: f64 = 9.81;
const SHAPES: [f64; 3] = [Wheel::BALL, Wheel::CYLINDER, Wheel::RING];

fn close(a: f64, b: f64, relative: f64) {
    assert!(
        (a - b).abs() <= relative * b.abs().max(1e-12),
        "{a} is not {b}"
    );
}

fn wheel(inertia: f64, grip: f64, shift: f64) -> Wheel {
    Wheel {
        radius: 0.25,
        inertia,
        grip,
        shift,
    }
}

/// Lets a wheel run on a slope as long as it does something. Returns the time.
fn run(
    wheel: &Wheel,
    motion: &mut Motion,
    angle: f64,
    step: f64,
    go_on: impl Fn(Rolling) -> bool,
) -> f64 {
    let (pull, press) = (GRAVITY * angle.sin(), GRAVITY * angle.cos());
    for i in 1..1_000_000 {
        if !go_on(wheel.step(motion, pull, press, step).0) {
            return f64::from(i) * step;
        }
    }
    panic!("it never ends");
}

#[test]
fn a_ball_without_spin_keeps_five_sevenths_of_its_speed() {
    let parts = [5.0 / 7.0, 2.0 / 3.0, 1.0 / 2.0];
    for (inertia, part) in SHAPES.into_iter().zip(parts) {
        for grip in [0.05, 0.3, 1.2] {
            // Even with one long step.
            for step in [1e-4, 0.01, 100.0] {
                let ball = wheel(inertia, grip, 0.0);
                let mut motion = Motion {
                    speed: 4.0,
                    ..Motion::default()
                };
                run(&ball, &mut motion, 0.0, step, |s| s == Rolling::Slips);
                close(motion.speed, 4.0 * part, 1e-10);
                close(motion.spin * ball.radius, motion.speed, 1e-12);
                close(ball.rolling_speed(4.0, 0.0), 4.0 * part, 1e-12);
                // The share of the energy that is lost is as large as the share of the speed.
                close(motion.slip_heat, (1.0 - part) * 8.0, 1e-9);
            }
        }
    }
}

#[test]
fn the_slip_takes_as_long_as_the_formula_says() {
    // A ball slides for 2 v / 7 μ g and 12 v² / 49 μ g.
    let ball = wheel(Wheel::BALL, 0.2, 0.0);
    let mut motion = Motion {
        speed: 6.0,
        ..Motion::default()
    };
    let time = run(&ball, &mut motion, 0.0, 1e-5, |s| s == Rolling::Slips);
    close(time, 2.0 * 6.0 / (7.0 * 0.2 * GRAVITY), 1e-4);
    close(motion.place, 12.0 * 36.0 / (49.0 * 0.2 * GRAVITY), 1e-4);
}

#[test]
fn a_ball_with_backspin_comes_back() {
    let ball = wheel(Wheel::BALL, 0.3, 0.0);
    let mut motion = Motion {
        speed: 1.0,
        spin: -20.0,
        ..Motion::default()
    };
    run(&ball, &mut motion, 0.0, 1e-3, |s| s == Rolling::Slips);
    close(motion.speed, (1.0 - 0.4 * 5.0) / 1.4, 1e-12);
    assert!(motion.speed < 0.0);
}

#[test]
fn a_wheel_stops_where_its_energy_is_used_up() {
    for inertia in SHAPES {
        let wheel = wheel(inertia, 0.6, 0.01);
        close(wheel.resistance(), 0.04, 1e-12);
        let mut motion = Motion {
            speed: 3.0,
            spin: 3.0 / wheel.radius,
            ..Motion::default()
        };
        run(&wheel, &mut motion, 0.0, 1e-4, |s| s == Rolling::Rolls);
        assert_eq!((motion.speed, motion.spin), (0.0, 0.0));
        close(motion.place, wheel.stopping_distance(3.0, GRAVITY), 1e-4);
        // It never slipped, so all of the energy went into the ground under it.
        close(motion.roll_heat, 0.5 * 9.0 * (1.0 + inertia), 1e-9);
        assert!(motion.slip_heat.abs() < 1e-12);
        close(motion.angle * wheel.radius, motion.place, 1e-9);
    }
}

#[test]
fn a_steep_slope_makes_it_slip() {
    for (inertia, factor) in SHAPES.into_iter().zip([3.5, 3.0, 2.0]) {
        for shift in [0.0, 0.02] {
            let wheel = wheel(inertia, 0.25, shift);
            let limit = wheel.slip_angle();
            if shift == 0.0 {
                close(limit.tan(), factor * 0.25, 1e-12);
            }
            let after = |angle: f64| {
                let mut motion = Motion::default();
                let (pull, press) = (GRAVITY * angle.sin(), GRAVITY * angle.cos());
                let states: Vec<_> = (0..100)
                    .map(|_| wheel.step(&mut motion, pull, press, 0.01).0)
                    .collect();
                assert!(states.iter().all(|s| *s == states[0]), "{states:?}");
                (states[0], motion.speed)
            };
            let (state, speed) = after(limit - 1e-6);
            assert_eq!(state, Rolling::Rolls);
            // The acceleration of a rolling body, by its share of the energy.
            let pull = GRAVITY * ((limit - 1e-6).sin() - wheel.resistance() * limit.cos());
            close(speed, pull / (1.0 + inertia), 1e-5);
            assert_eq!(after(limit + 1e-6).0, Rolling::Slips);
        }
    }
}

#[test]
fn a_flat_slope_lets_it_rest() {
    let wheel = wheel(Wheel::CYLINDER, 0.5, 0.0125);
    let limit = wheel.resting_angle();
    close(limit.tan(), 0.05, 1e-12);
    let mut motion = Motion::default();
    let go = |angle: f64, motion: &mut Motion| {
        (0..200)
            .map(|_| wheel.step(motion, GRAVITY * angle.sin(), GRAVITY * angle.cos(), 0.01))
            .next_back()
            .unwrap()
            .0
    };
    assert_eq!(go(limit - 1e-6, &mut motion), Rolling::Rests);
    assert_eq!(motion, Motion::default(), "it did not even tremble");
    // On the limit itself, a wheel that already rolls keeps its speed.
    let mut moving = Motion {
        speed: 1.0,
        spin: 1.0 / wheel.radius,
        ..Motion::default()
    };
    assert_eq!(go(limit, &mut moving), Rolling::Rolls);
    close(moving.speed, 1.0, 1e-9);
    assert_eq!(go(limit + 1e-3, &mut motion), Rolling::Rolls);
}

/// The slow way to the same answer: change friction and moment in turns, each as if the other one
/// were known, until nothing changes.
#[test]
fn a_step_is_the_balance_of_both_limits() {
    let mut random = Pcg32::new(4);
    let mut seen = [0; 3];
    for _ in 0..3000 {
        let mut between = |low: f64, high: f64| low + (high - low) * random.unit();
        let wheel = Wheel {
            radius: between(0.1, 2.0),
            inertia: between(0.1, 1.0),
            grip: between(0.0, 1.0),
            shift: between(0.0, 0.2),
        };
        let mut motion = Motion {
            speed: between(-1.0, 1.0),
            spin: between(-2.0, 2.0),
            ..Motion::default()
        };
        let (pull, press, step) = (between(-9.0, 9.0), between(0.0, 9.0), between(0.0, 0.2));
        let (most, drag) = (wheel.grip * press * step, wheel.resistance() * press * step);
        let (free, rim) = (motion.speed + pull * step, motion.spin * wheel.radius);
        let (mut friction, mut moment) = (0.0_f64, 0.0_f64);
        for _ in 0..4000 {
            // Friction that would end the slip, and the moment that would end the spin.
            let turning = rim - (friction + moment) / wheel.inertia;
            let slip = free + friction - turning;
            friction = (friction - slip / (1.0 + 1.0 / wheel.inertia)).clamp(-most, most);
            moment = (wheel.inertia * rim - friction).clamp(-drag, drag);
        }
        let (state, _) = wheel.step(&mut motion, pull, press, step);
        seen[state as usize] += 1;
        let turning = rim - (friction + moment) / wheel.inertia;
        assert!((motion.speed - free - friction).abs() < 1e-9, "{wheel:?}");
        assert!(
            (motion.spin * wheel.radius - turning).abs() < 1e-9,
            "{wheel:?}"
        );
    }
    assert!(seen.iter().all(|count| *count > 50), "{seen:?}");
}

#[test]
fn no_energy_gets_lost() {
    let mut random = Pcg32::new(9);
    for _ in 0..300 {
        let mut between = |low: f64, high: f64| low + (high - low) * random.unit();
        let wheel = wheel(between(0.1, 1.0), between(0.0, 1.5), between(0.0, 0.05));
        let angle = between(-1.2, 1.2);
        // Also steps that are far too long.
        let step = 10f64.powf(between(-4.0, 1.0));
        let mut motion = Motion {
            speed: between(-10.0, 10.0),
            spin: between(-100.0, 100.0),
            ..Motion::default()
        };
        let (pull, press) = (GRAVITY * angle.sin(), GRAVITY * angle.cos());
        let start = wheel.energy(&motion);
        let mut most = start;
        for _ in 0..200 {
            wheel.step(&mut motion, pull, press, step);
            let work = pull * motion.place;
            let now = wheel.energy(&motion) + motion.slip_heat + motion.roll_heat;
            most = most.max(now.abs()).max(work.abs());
            assert!(now.is_finite());
            assert!((now - start - work).abs() < 1e-9 * most, "{wheel:?}");
        }
    }
}

#[test]
fn on_flat_ground_the_energy_only_falls() {
    // The largest numbers of the page, and a tab that slept.
    let wheel = wheel(Wheel::RING, 1.0, 0.025);
    let mut motion = Motion {
        speed: 8.0,
        spin: -40.0,
        ..Motion::default()
    };
    let mut before = wheel.energy(&motion);
    for step in [1e-3, 0.1, 5.0, 1e4].into_iter().cycle().take(40) {
        wheel.step(&mut motion, 0.0, GRAVITY, step);
        assert!(wheel.energy(&motion) <= before);
        before = wheel.energy(&motion);
    }
    assert_eq!(before, 0.0);
}

#[test]
fn ice_lets_a_ball_slide_without_turning() {
    let ball = wheel(Wheel::BALL, 0.0, 0.0);
    let mut motion = Motion::default();
    for _ in 0..100 {
        let (state, friction) =
            ball.step(&mut motion, GRAVITY * 0.5, GRAVITY * 0.75f64.sqrt(), 0.01);
        assert_eq!((state, friction), (Rolling::Slips, 0.0));
    }
    assert_eq!(motion.angle, 0.0);
    close(motion.speed, 0.5 * GRAVITY, 1e-12);
}

/// The sums of the pressure, piece by piece: load, and moment around the middle.
fn sums(bed: &Bed, load: f64, radius: f64) -> (f64, f64) {
    let print = bed.footprint(load, radius);
    let count = 40_000;
    let step = 2.0 * print.half / f64::from(count);
    let mut sum = (0.0, 0.0);
    for i in 0..count {
        let ahead = -print.half + (f64::from(i) + 0.5) * step;
        let force = bed.pressure(&print, ahead) * bed.width * step;
        sum.0 += force;
        sum.1 += force * ahead;
    }
    sum
}

#[test]
fn the_ground_carries_the_load_in_front_of_the_middle() {
    for loss in [0.0, 0.3, 0.9] {
        let bed = Bed {
            stiffness: 1.4e7,
            width: 0.04,
            loss,
        };
        for (load, radius) in [(100.0, 0.1), (1000.0, 0.4)] {
            let print = bed.footprint(load, radius);
            let (force, moment) = sums(&bed, load, radius);
            close(force, load, 1e-6);
            assert!((moment - print.shift * load).abs() < 1e-6 * load * print.half);
            // The work of the moment is the work that the springs do not give back.
            let lost = bed.lost_per_meter(&print);
            assert!(
                (lost - print.shift * load / radius).abs() < 1e-9 * load,
                "{lost}"
            );
            assert_eq!(print.shift > 0.0, loss > 0.0);
            // From one side, the ground is as deep as the circle is high.
            close(print.depth, print.half * print.half / (2.0 * radius), 1e-12);
        }
    }
}

#[test]
fn a_spring_gives_back_what_is_left_of_the_work() {
    let bed = Bed {
        stiffness: 1.0,
        width: 1.0,
        loss: 0.4,
    };
    let print = bed.footprint(1.0, 1.0);
    // One spot of the ground: its depth and its pressure, while the wheel passes over it.
    let work = |from: f64, to: f64| {
        let count = 200_000;
        let depth = |t: f64| print.depth * (1.0 - t * t);
        (0..count)
            .map(|i| from + (to - from) * f64::from(i) / f64::from(count))
            .map(|t| {
                let next = t + (to - from) / f64::from(count);
                let middle = bed.pressure(&print, 0.5 * (t + next) * print.half);
                middle * (depth(next) - depth(t))
            })
            .sum::<f64>()
    };
    let (pressed, back) = (work(1.0, 0.0), -work(0.0, -1.0));
    close(back / pressed, 0.6, 1e-6);
    close(pressed - back, bed.lost_per_meter(&print), 1e-6);
}

#[test]
fn a_large_wheel_rolls_more_easily() {
    let bed = Bed {
        stiffness: 1.4e7,
        width: 0.04,
        loss: 0.5,
    };
    let resistance = |radius: f64| bed.footprint(400.0, radius).shift / radius;
    // Eight times the radius makes b twice as long, so b / R becomes a quarter.
    close(resistance(0.05) / resistance(0.4), 4.0, 1e-9);
    // For a small loss, b is 3/16 of the loss times half of the contact.
    let nearly = Bed { loss: 1e-4, ..bed };
    let print = nearly.footprint(400.0, 0.2);
    close(print.shift / print.half, 3.0 / 16.0 * 1e-4, 1e-3);
    // Exact integral for the power 3: 16/35. So b = half · 1/8 / (2/3 + 16/35).
    let print = bed.footprint(400.0, 0.2);
    close(
        print.shift / print.half,
        0.125 / (2.0 / 3.0 + 16.0 / 35.0),
        1e-12,
    );
    assert!(PI * print.half < 1.0);
}
