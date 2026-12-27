use algorithms::mechanics::friction::{
    Limit, Puck, Pulled, StickSlip, Support, Surface, slip_angle, stopping_distance,
};
use algorithms::more_statistic::Pcg32;
use std::f64::consts::PI;

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

#[test]
fn block_on_a_slope_slips_at_atan_mu() {
    let gravity = 9.81;
    for mu in [0.1, 0.35, 0.7, 1.2] {
        let angle = slip_angle(mu);
        assert!((angle.tan() - mu).abs() < 1e-12);
        let floor = Surface::even(mu);
        // Slightly below the slip angle, a resting block stays at zero velocity.
        let low = angle - 1e-3;
        let below = floor.step(
            [0.0, 0.0],
            [gravity * low.sin(), 0.0],
            gravity * low.cos(),
            0.01,
        );
        assert!(below.sticks(), "mu={mu}, v={:?}", below.velocity);
        // Slightly above the slip angle, the block begins to slide downhill.
        let high = angle + 1e-3;
        let above = floor.step(
            [0.0, 0.0],
            [gravity * high.sin(), 0.0],
            gravity * high.cos(),
            0.01,
        );
        assert!(!above.sticks() && above.velocity[0] > 0.0);
    }
}

#[test]
fn stopping_distance_matches_v_squared_over_two_mu_g() {
    let gravity = 9.81;
    let speed = 3.0;
    let mu = 0.4;
    let floor = Surface::even(mu);
    let step = 1e-4;
    let mut v = [speed, 0.0];
    let mut x = 0.0;
    for _ in 0..20_000 {
        let done = floor.step(v, [0.0, 0.0], gravity, step);
        x += step * 0.5 * (v[0] + done.velocity[0]);
        v = done.velocity;
        if done.sticks() {
            break;
        }
    }
    let analytic = stopping_distance(speed, mu, gravity);
    assert_eq!(v, [0.0, 0.0]);
    assert!((x - analytic).abs() < 2e-3, "got {x}, expected {analytic}");
}

#[test]
fn friction_never_adds_energy_across_directions_and_shapes() {
    let mut random = Pcg32::new(42);
    let shapes = [
        Limit::circle(0.5),
        Limit::ellipse(0.2, 0.8),
        Limit::ellipse(0.9, 0.15),
        Limit::one_way(0.15, 0.75, 0.4),
        Limit::one_way(0.8, 0.1, 0.25),
        Limit::one_way(0.0, 0.6, 0.3),
    ];
    for sliding in shapes {
        let surface = Surface {
            resting: sliding.scaled(1.4),
            sliding,
        };
        for _ in 0..100 {
            let v = [20.0 * random.unit() - 10.0, 20.0 * random.unit() - 10.0];
            let press = 0.5 + 30.0 * random.unit();
            let h = 10.0_f64.powf(-4.0 + 4.5 * random.unit());
            let done = surface.step(v, [0.0, 0.0], press, h);
            let before = dot(v, v);
            let after = dot(done.velocity, done.velocity);
            assert!(
                after <= before + 1e-12 * before.max(1.0),
                "gained energy: before={before}, after={after}, v={v:?}, shape={sliding:?}"
            );
            // Dissipation rate -f . v_new must be non-negative.
            let diss = -dot(done.friction, done.velocity);
            assert!(diss >= -1e-11, "negative dissipation {diss}");
            // And the friction force itself stays inside the limit curve (scaled by press).
            let force = [done.friction[0] / press, done.friction[1] / press];
            // Friction points opposite to motion, so check -force against the limit.
            assert!(
                sliding.holds([-force[0] * (1.0 - 1e-9), -force[1] * (1.0 - 1e-9)]),
                "outside limit: {force:?} for {sliding:?}"
            );
        }
    }
}

#[test]
fn a_block_at_rest_stays_exactly_at_rest() {
    // On a slope a bit below the angle of slip, the block does not creep, whatever the step is.
    let surface = Surface {
        resting: Limit::circle(0.5),
        sliding: Limit::circle(0.35),
    };
    let (sin, cos) = (slip_angle(0.5) - 1e-6).sin_cos();
    for step in [1e-4, 0.01, 0.1] {
        let (mut place, mut velocity) = ([0.0; 2], [0.0; 2]);
        for _ in 0..1000 {
            let done = surface.step(velocity, [9.81 * sin, 0.0], 9.81 * cos, step);
            velocity = done.velocity;
            place = [0, 1].map(|k| place[k] + step * velocity[k]);
            // Static friction is as large as the pull, and not larger.
            assert!((done.friction[0] + 9.81 * sin).abs() < 1e-12);
        }
        assert_eq!((place, velocity), ([0.0; 2], [0.0; 2]));
    }
}

#[test]
fn the_naive_step_trembles_and_creeps() {
    let floor = Surface::even(0.5);
    let (mut good, mut naive) = ([0.12, 0.0], [0.12, 0.0]);
    let mut turns = 0;
    for _ in 0..40 {
        good = floor.step(good, [0.0, 0.0], 9.81, 0.02).velocity;
        let next = floor.naive_step(naive, [0.0, 0.0], 9.81, 0.02).velocity;
        turns += usize::from(next[0] * naive[0] < 0.0);
        naive = next;
    }
    assert_eq!(good, [0.0, 0.0]);
    // It jumps to the other side of zero in nearly each step, and keeps some speed for all time.
    assert!(turns > 35 && naive[0].abs() > 0.01, "{turns} {naive:?}");

    // On a slope of 10°, where friction could hold it, the naive block moves down.
    let (sin, cos) = 10.0_f64.to_radians().sin_cos();
    let pull = [9.81 * sin, 0.0];
    let (mut naive, mut place) = ([0.0; 2], 0.0);
    for _ in 0..100 {
        naive = floor.naive_step(naive, pull, 9.81 * cos, 0.02).velocity;
        place += 0.02 * naive[0];
        let good = floor.step([0.0; 2], pull, 9.81 * cos, 0.02);
        assert!(good.sticks());
    }
    assert!(place > 0.01, "{place}");
}

#[test]
fn a_block_turns_towards_the_easy_direction() {
    // Along the grain, friction is 0.2, and across it 0.7. A block that starts at 40° to the grain
    // ends almost along the grain. On an even surface, it goes straight.
    let wood = Surface {
        resting: Limit::ellipse(0.2, 0.7),
        sliding: Limit::ellipse(0.2, 0.7),
    };
    for (surface, bends) in [(wood, true), (Surface::even(0.4), false)] {
        let start = [40.0_f64.to_radians().cos(), 40.0_f64.to_radians().sin()];
        let mut velocity = start.map(|v| 3.0 * v);
        let mut last = velocity;
        while velocity != [0.0; 2] {
            last = velocity;
            velocity = surface.step(velocity, [0.0; 2], 9.81, 1e-3).velocity;
        }
        let end = last[1].atan2(last[0]).to_degrees();
        if bends {
            assert!(end.abs() < 1.0, "{end}");
        } else {
            assert!((end - 40.0).abs() < 1e-6, "{end}");
        }
    }
}

#[test]
fn the_nearest_point_beats_all_others() {
    let mut random = Pcg32::new(5);
    for round in 0..200 {
        let mut any = |low: f64, high: f64| low + (high - low) * random.unit();
        let limit = Limit {
            along: [any(0.01, 1.0), any(0.01, 1.0)],
            across: [any(0.01, 1.0), any(0.01, 1.0)],
        };
        // Points that lie almost on an axis are the hard ones for Newton's method.
        let small = [1.0, 1e-6, 1e-15, 0.0][round % 4];
        let point = [any(-2.0, 2.0), small * any(-2.0, 2.0)];
        let found = limit.nearest(point);
        let distance = |p: [f64; 2]| (p[0] - point[0]).hypot(p[1] - point[1]);
        assert!(limit.holds(found.map(|v| v * (1.0 - 1e-9))));
        for force in limit.curve(300) {
            // The curve shows forces, and `nearest` the motion that they stop.
            let other = force.map(|v| -v);
            assert!(
                distance(found) <= distance(other) + 1e-9,
                "{limit:?} {point:?}"
            );
        }
        // The force for sliding is a point of the curve.
        let [x, y] = limit.sliding([point[0], point[1] + 0.1]).map(|v| -v);
        assert!(!limit.holds([x * 1.0001, y * 1.0001]) && limit.holds([x * 0.9999, y * 0.9999]));
    }
}

#[test]
fn equal_axis_ellipse_equals_circle() {
    let mut random = Pcg32::new(7);
    let circle = Limit::circle(0.55);
    let ellipse = Limit::ellipse(0.55, 0.55);
    let one_way = Limit::one_way(0.55, 0.55, 0.55);
    for _ in 0..50 {
        let v = [10.0 * random.unit() - 5.0, 10.0 * random.unit() - 5.0];
        let [fc, fe, fo] = [circle, ellipse, one_way].map(|l| l.sliding(v));
        let [nc, ne, no] = [circle, ellipse, one_way].map(|l| l.nearest(v));
        for k in 0..2 {
            assert!((fc[k] - fe[k]).abs() < 1e-12);
            assert!((fc[k] - fo[k]).abs() < 1e-12);
            assert!((nc[k] - ne[k]).abs() < 1e-12);
            assert!((nc[k] - no[k]).abs() < 1e-12);
        }
    }
}

#[test]
fn maximum_dissipation_matches_sampled_limit_curve() {
    let limit = Limit::one_way(0.2, 0.8, 0.5);
    let mut random = Pcg32::new(19);
    for _ in 0..30 {
        let v = [4.0 * random.unit() - 2.0, 4.0 * random.unit() - 2.0];
        if dot(v, v) < 1e-6 {
            continue;
        }
        let chosen = limit.sliding(v);
        let best_diss = -dot(chosen, v);
        // Sample the boundary of all four ellipse quarters densely.
        for i in 0..720 {
            let theta = 2.0 * PI * i as f64 / 720.0;
            let (c, s) = (theta.cos(), theta.sin());
            let a = if c >= 0.0 {
                limit.along[0]
            } else {
                limit.along[1]
            };
            let b = if s >= 0.0 {
                limit.across[0]
            } else {
                limit.across[1]
            };
            let candidate = [-a * c, -b * s];
            assert!(
                -dot(candidate, v) <= best_diss + 1e-10,
                "candidate beat sliding force"
            );
        }
    }
}

#[test]
fn stick_slip_matches_analytic_stick_and_slip_times() {
    let rig = StickSlip {
        mass: 1.0,
        stiffness: 16.0,
        speed: 0.2,
        still: 5.0,
        sliding: 2.5,
    };
    let [stick, slip] = rig.measure(1e-5, 20.0).expect("the block sticks again");
    assert!((stick - rig.stick_time()).abs() < 1e-3, "{stick}");
    assert!((slip - rig.slip_time()).abs() < 1e-3, "{slip}");
    // 2 · 2.5 N / (16 N/m · 0.2 m/s)
    assert!((rig.stick_time() - 1.5625).abs() < 1e-12);

    // The first jump starts when the spring reaches the static limit.
    let mut state = Pulled::default();
    while state.velocity == 0.0 {
        rig.step(&mut state, 1e-5);
    }
    assert!((rig.spring(&state) - 5.0).abs() < 1e-3);
}

#[test]
fn extreme_slider_values_stay_finite() {
    let shapes = [
        Limit::circle(0.0),
        Limit::ellipse(0.0, 2.0),
        Limit::one_way(2.0, 0.0, 2.0),
        Limit::circle(2.0),
    ];
    let cases = shapes.map(|sliding| Surface {
        resting: sliding.scaled(3.0),
        sliding,
    });
    for surface in cases {
        for h in [0.0, 1e-6, 0.1, 10.0] {
            for press in [0.0, 9.81, 100.0] {
                let done = surface.step([10.0, -7.0], [50.0, -30.0], press, h);
                assert!(done.velocity.iter().all(|v| v.is_finite()));
                assert!(done.friction.iter().all(|f| f.is_finite()));
            }
        }
    }
    // Stick-slip with zero sliding friction and large step stays finite.
    let rig = StickSlip {
        mass: 0.1,
        stiffness: 200.0,
        speed: 5.0,
        still: 10.0,
        sliding: 0.0,
    };
    let mut state = Pulled::default();
    for _ in 0..200 {
        rig.step(&mut state, 0.1);
        assert!(state.place.is_finite() && state.velocity.is_finite() && state.end.is_finite());
    }
}

#[test]
fn strange_coefficients_count_as_no_friction() {
    let smooth = Limit::circle(0.0);
    let v = [3.0, -4.0];
    for bad in [-0.5, f64::NAN, f64::NEG_INFINITY] {
        for limit in [Limit::circle(bad), Limit::one_way(bad, bad, bad)] {
            assert_eq!(limit.sliding(v), smooth.sliding(v));
            assert!(!limit.holds(v) && limit.holds([0.0, 0.0]));
            assert_eq!(limit.nearest(v), [0.0, 0.0]);
        }
        // Only the bad side is smooth.
        let half = Limit::one_way(bad, 0.5, 0.5);
        assert_eq!(half.sliding([1.0, 0.0]), [0.0, 0.0]);
        assert_eq!(half.sliding([-1.0, 0.0]), [0.5, 0.0]);
        let done = Surface::even(bad).step(v, [0.0, 0.0], 9.81, 0.1);
        assert_eq!(done.velocity, v);
    }
}

#[test]
fn static_friction_below_the_kinetic_one_does_no_harm() {
    let surface = Surface {
        resting: Limit::circle(0.1),
        sliding: Limit::circle(0.5),
    };
    // The larger limit counts: a pull of 0.4 holds, and one of 0.6 does not.
    for (pull, sticks) in [(0.4, true), (0.6, false)] {
        let done = surface.step([0.0; 2], [pull, 0.0], 1.0, 0.1);
        assert_eq!(done.sticks(), sticks);
        assert!(done.velocity[0] >= 0.0 && done.friction[0] <= 0.0);
    }
}

#[test]
fn stick_slip_formulas_hold_at_their_edges() {
    let rig = StickSlip {
        mass: 1.0,
        stiffness: 16.0,
        speed: 0.2,
        still: 5.0,
        sliding: 2.5,
    };
    // Nobody pulls: the block sticks forever. If it could slip, it would take half a swing.
    let calm = StickSlip { speed: 0.0, ..rig };
    assert_eq!(calm.stick_time(), f64::INFINITY);
    assert!((calm.slip_time() - PI / 4.0).abs() < 1e-12);
    // Friction that does not drop, or even rises: no time of sticking, and a full swing.
    for sliding in [5.0, 7.0] {
        for speed in [0.0, 0.2] {
            let even = StickSlip {
                sliding,
                speed,
                ..rig
            };
            assert_eq!(even.stick_time(), 0.0);
            assert!((even.slip_time() - PI / 2.0).abs() < 1e-12);
        }
    }
    // A spring without stiffness never pulls.
    let loose = StickSlip {
        stiffness: 0.0,
        ..rig
    };
    assert_eq!(loose.stick_time(), f64::INFINITY);
    assert_eq!(loose.slip_time(), f64::INFINITY);
    assert_eq!(loose.measure(1e-2, 10.0), None);
    for step in [0.0, -1.0, f64::NAN] {
        assert_eq!(rig.measure(step, 10.0), None);
    }
}

#[test]
fn the_spring_limits_the_step() {
    let rig = StickSlip {
        mass: 1.0,
        stiffness: 16.0,
        speed: 0.2,
        still: 5.0,
        sliding: 2.5,
    };
    let longest = 2.0 * (rig.mass / rig.stiffness).sqrt();
    for (factor, calm) in [(0.95, true), (1.05, false)] {
        // The block starts with a jump, so friction is not what keeps it calm.
        let mut state = Pulled {
            velocity: 20.0,
            ..Pulled::default()
        };
        for _ in 0..300 {
            rig.step(&mut state, factor * longest);
        }
        let stretched = rig.spring(&state).abs() / rig.stiffness;
        assert_eq!(stretched < 20.0, calm, "{factor}: {stretched}");
    }
}

const CENTER: Support = Support::Center;
const FACE: Support = Support::Ring(0.0);
const RIM: Support = Support::Ring(1.0);

/// 1 kg with a radius of 10 cm on a flat floor, so its moment of inertia is 0.005 kg m².
fn puck(support: Support) -> Puck {
    Puck {
        mass: 1.0,
        radius: 0.1,
        press: 9.81,
        friction: 0.1,
        support,
    }
}

#[test]
fn a_puck_on_its_rim_stops_first() {
    // Support, torque, time of the stop, speed after 1.6 s, energy lost and angle after 3 s.
    let expected = [
        (CENTER, 0.0, None, 30.0, 0.0, 90.0),
        (FACE, 0.0654, Some(2.293_578), 9.072, 2.25, 34.403_669_72),
        (RIM, 0.0981, Some(1.529_052), 0.0, 2.25, 22.935_779_82),
    ];
    for (support, torque, stop, speed, lost, angle) in expected {
        let puck = puck(support);
        assert!((puck.inertia() - 0.005).abs() < 1e-15);
        assert!((puck.torque().unwrap() - torque).abs() < 1e-12);
        let early = puck.spin(30.0, 1.6).unwrap();
        let late = puck.spin(30.0, 3.0).unwrap();
        assert_eq!(early.stop, late.stop);
        assert_eq!(early.stop.is_some(), stop.is_some());
        if let (Some(found), Some(stop)) = (early.stop, stop) {
            assert!((found - stop).abs() < 1e-6, "{support:?}: {found}");
            // It rests from then on, and does not turn any more.
            assert_eq!(puck.spin(30.0, 30.0), Some(late));
            assert_eq!(late.speed, 0.0);
        }
        assert!((early.speed - speed).abs() < 1e-9, "{support:?}: {early:?}");
        assert!((late.lost - lost).abs() < 1e-10, "{support:?}: {late:?}");
        assert!((late.angle - angle).abs() < 1e-7, "{support:?}: {late:?}");
    }
}

#[test]
fn the_lever_is_the_sum_over_all_pieces_of_the_area() {
    // Cuts the ring into small pieces and adds up what the limit curve says for each of them.
    let floor = Limit::circle(0.3);
    let (radii, angles) = (400, 24);
    for q in [0.0, 0.25, 0.5, 0.9, 0.999] {
        let (mut force, mut torque, mut area) = ([0.0; 2], 0.0, 0.0);
        for i in 0..radii {
            let r = q + (1.0 - q) * (f64::from(i) + 0.5) / f64::from(radii);
            for k in 0..angles {
                let (sin, cos) = (2.0 * PI * f64::from(k) / f64::from(angles)).sin_cos();
                let place = [r * cos, r * sin];
                // The piece moves around the middle, and its area grows with the radius.
                let [x, y] = floor.sliding([-place[1], place[0]]).map(|v| r * v);
                force = [force[0] + x, force[1] + y];
                torque += place[0] * y - place[1] * x;
                area += r;
            }
        }
        let lever = Support::Ring(q).lever().unwrap();
        assert!((-torque / area / 0.3 - lever).abs() < 1e-5, "{q}: {lever}");
        // The forces cancel out, so a puck that only turns stays at its place.
        assert!(force[0].hypot(force[1]) / area < 1e-12);
    }
    // The lever grows with the hole, and does not jump when the ring gets thin.
    let levers: Vec<_> = (0..=1000)
        .map(|i| Support::Ring(f64::from(i) / 1000.0).lever().unwrap())
        .collect();
    assert!(levers.windows(2).all(|w| w[0] < w[1] && w[1] - w[0] < 1e-3));
}

#[test]
fn a_puck_stops_without_a_tremble_and_keeps_the_books() {
    for support in [CENTER, Support::Ring(0.4), FACE, RIM] {
        let puck = puck(support);
        let energy = |speed: f64| 0.5 * puck.inertia() * speed * speed;
        let mut before = puck.spin(30.0, 0.0).unwrap();
        assert_eq!((before.angle, before.speed, before.lost), (0.0, 30.0, 0.0));
        for i in 1..=3000 {
            let now = puck.spin(30.0, f64::from(i) * 1e-3).unwrap();
            assert!((energy(now.speed) + now.lost - 2.25).abs() < 1e-10);
            assert!(now.speed >= 0.0 && now.speed <= before.speed);
            assert!(now.lost >= before.lost && now.angle >= before.angle);
            before = now;
        }
        // Right around the stop, where rounding could turn it back.
        if let Some(stop) = before.stop {
            for time in [stop.next_down(), stop, stop.next_up()] {
                let now = puck.spin(30.0, time).unwrap();
                assert!(now.speed >= 0.0 && now.speed < 1e-12, "{now:?}");
            }
        }
    }
}

#[test]
fn a_puck_agrees_with_steps_of_any_length() {
    // The spin follows the same rule as the speed of a block. So the implicit step has to give the
    // same speeds, with the steps of a slow, a normal and a fast screen.
    for support in [FACE, RIM] {
        let puck = puck(support);
        let slowing = puck.torque().unwrap() / puck.inertia();
        for rate in [30, 60, 120] {
            let step = 1.0 / f64::from(rate);
            let mut speed = 30.0;
            for i in 1..=3 * rate {
                let done = Surface::even(1.0).step([speed, 0.0], [0.0; 2], slowing, step);
                speed = done.velocity[0];
                let exact = puck.spin(30.0, f64::from(i) * step).unwrap();
                assert!((speed - exact.speed).abs() < 1e-9, "{rate} Hz, step {i}");
            }
            assert_eq!(speed, 0.0);
        }
    }
}

#[test]
fn a_puck_follows_its_direction_and_the_friction() {
    for support in [CENTER, FACE, RIM] {
        let normal = puck(support);
        for time in [0.0, 0.7, 1.6, 5.0] {
            let [left, right] = [30.0, -30.0].map(|start| normal.spin(start, time).unwrap());
            assert_eq!((left.angle, left.speed), (-right.angle, -right.speed));
            assert_eq!((left.lost, left.stop), (right.lost, right.stop));
        }
        // At rest, there is nothing to stop.
        let rest = normal.spin(0.0, 2.0).unwrap();
        assert_eq!((rest.angle, rest.speed, rest.lost), (0.0, 0.0, 0.0));
        assert_eq!(rest.stop, Some(0.0));
        // Without friction or without weight, it turns forever.
        let (mut smooth, mut light) = (normal, normal);
        (smooth.friction, light.press) = (0.0, 0.0);
        for free in [smooth, light] {
            let free = free.spin(-30.0, 1000.0).unwrap();
            assert_eq!((free.speed, free.lost, free.stop), (-30.0, 0.0, None));
            assert_eq!(free.angle, -30_000.0);
        }
    }
    // Twice the friction, half the time.
    for support in [FACE, RIM] {
        let mut rough = puck(support);
        rough.friction *= 2.0;
        let [normal, rough] =
            [puck(support), rough].map(|p| p.spin(30.0, 0.0).unwrap().stop.unwrap());
        assert!((normal / rough - 2.0).abs() < 1e-12);
    }
}

#[test]
fn impossible_pucks_give_no_answer() {
    let good = puck(FACE);
    let with = |change: fn(&mut Puck, f64), value: f64| {
        let mut puck = good;
        change(&mut puck, value);
        puck.spin(30.0, 1.0)
    };
    let mass = |p: &mut Puck, v: f64| p.mass = v;
    let radius = |p: &mut Puck, v: f64| p.radius = v;
    let press = |p: &mut Puck, v: f64| p.press = v;
    let friction = |p: &mut Puck, v: f64| p.friction = v;
    let ring = |p: &mut Puck, v: f64| p.support = Support::Ring(v);
    assert!(good.spin(30.0, 1.0).is_some());
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        for change in [mass, radius, press, friction, ring] {
            assert_eq!(with(change, bad), None, "{bad}");
        }
        assert_eq!(good.spin(30.0, bad), None);
    }
    // A thing without size or mass has no moment of inertia, even if only rounding makes it 0.
    for nothing in [0.0, 1e-300] {
        assert_eq!(with(radius, nothing), None);
    }
    assert_eq!(with(mass, 0.0), None);
    assert_eq!(with(ring, 1.000_001), None);
    for start in [f64::NAN, f64::INFINITY] {
        assert_eq!(good.spin(start, 1.0), None);
    }
    // The angle is too large for a number.
    assert_eq!(puck(CENTER).spin(1e200, 1e200), None);
}
