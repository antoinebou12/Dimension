use algorithms::mechanics::muscle::arm::*;
use algorithms::mechanics::muscle::flesh::Flesh;
use algorithms::mechanics::muscle::*;
use algorithms::more_statistic::Pcg32;

#[test]
fn the_curves_have_the_shape_that_was_measured() {
    // Strongest at its best length, and weaker on both sides.
    assert_eq!(by_length(1.0), 1.0);
    assert!(by_length(0.5) < 0.6 && by_length(1.6) < 0.5);
    assert_eq!(passive(0.8), 0.0);
    assert!((passive(1.6) - 1.0).abs() < 1e-12);
    // A muscle only gets weaker when it gets faster.
    let speeds: Vec<f64> = (0..=300).map(|i| -1.5 + 0.01 * f64::from(i)).collect();
    assert!(speeds.windows(2).all(|w| by_speed(w[0]) >= by_speed(w[1])));
    // The curve has no corner at rest.
    let slope = |at: f64| (by_speed(at + 1e-6) - by_speed(at - 1e-6)) / 2e-6;
    assert!((slope(-1e-5) - slope(1e-5)).abs() < 0.01);
}

#[test]
fn a_muscle_that_gets_shorter_follows_hills_equation() {
    // (force + a) · (speed + b) is the same everywhere.
    let (a, b) = (0.25, 0.25);
    for i in 0..=10 {
        let speed = 0.1 * f64::from(i);
        let product = (by_speed(speed) + a) * (speed + b);
        assert!((product - (1.0 + a) * b).abs() < 1e-12, "{product}");
    }
}

#[test]
fn a_muscle_wakes_up_faster_than_it_relaxes() {
    let half = |mut a: f64, signal: f64| {
        let mut time = 0.0;
        while (a - signal).abs() > 0.5 {
            a = excite(a, signal, 1e-4);
            time += 1e-4;
        }
        time
    };
    let [up, down] = [half(0.0, 1.0), half(1.0, 0.0)];
    assert!((0.003..0.02).contains(&up), "{up}");
    assert!((0.01..0.05).contains(&down) && down > 2.0 * up, "{down}");
    // Any step is fine, also a very long one.
    assert!((excite(0.0, 0.7, 10.0) - 0.7).abs() < 1e-12);
}

/// The shortest way around a circle, by pulling a string with many knots tight.
fn string(from: Vec2, to: Vec2, radius: f64, clockwise: bool) -> f64 {
    let turn = if clockwise { -1.0 } else { 1.0 };
    let angle = |p: Vec2| p[1].atan2(p[0]);
    let all = (turn * (angle(to) - angle(from))).rem_euclid(std::f64::consts::TAU);
    let count = 60;
    let far = 5.0 * radius;
    let mut knots: Vec<Vec2> = (0..=count)
        .map(|i| {
            let a = angle(from) + turn * all * f64::from(i) / f64::from(count);
            [far * a.cos(), far * a.sin()]
        })
        .collect();
    knots[0] = from;
    knots[count as usize] = to;
    for _ in 0..20_000 {
        for i in 1..count as usize {
            let middle = [0, 1].map(|k| 0.5 * (knots[i - 1][k] + knots[i + 1][k]));
            let r = middle[0].hypot(middle[1]);
            let out = (radius / r).max(1.0);
            knots[i] = middle.map(|x| x * out);
        }
    }
    let pieces = knots.windows(2);
    pieces
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

#[test]
fn a_muscle_lies_around_a_joint_like_a_tight_string() {
    let mut random = Pcg32::new(4);
    let mut touched = 0;
    for _ in 0..12 {
        let mut place = |low: f64| {
            let (r, a) = (low + 0.1 * random.unit(), 6.3 * random.unit());
            [r * a.cos(), r * a.sin()]
        };
        let [from, to] = [place(0.03), place(0.03)];
        for clockwise in [false, true] {
            let pulley = Pulley {
                center: [0.0; 2],
                radius: 0.02,
                clockwise,
            };
            let way = path(from, to, pulley);
            let tight = string(from, to, 0.02, clockwise);
            assert!((way.length / tight - 1.0).abs() < 2e-3, "{way:?} {tight}");
            touched += usize::from(way.touch.is_some());
        }
    }
    assert!((4..22).contains(&touched), "{touched}");
}

fn random_angles(random: &mut Pcg32) -> Vec2 {
    LIMITS.map(|[low, high]| low + 0.05 + (high - low - 0.1) * random.unit())
}

#[test]
fn a_moment_arm_is_how_much_shorter_the_muscle_gets() {
    let mut random = Pcg32::new(1);
    for tied in muscles() {
        for _ in 0..200 {
            let angles = random_angles(&mut random);
            let lie = tied.lie(angles);
            for k in 0..2 {
                let at = |d: f64| {
                    let mut angles = angles;
                    angles[k] += d;
                    tied.lie(angles).length
                };
                let slope = (at(-1e-6) - at(1e-6)) / 2e-6;
                let name = tied.name;
                assert!((slope - lie.arms[k]).abs() < 1e-6, "{name} at {angles:?}");
            }
            // The line for the picture has the same length.
            let line = tied.line(angles);
            let pieces = line.windows(2);
            let sum: f64 = pieces
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum();
            assert!((sum / lie.length - 1.0).abs() < 2e-3);
        }
    }
}

#[test]
fn each_muscle_turns_its_joints_to_one_side_only() {
    let mut random = Pcg32::new(2);
    for tied in muscles() {
        for _ in 0..500 {
            let angles = random_angles(&mut random);
            let lie = tied.lie(angles);
            let sign = if tied.front { 1.0 } else { -1.0 };
            for (k, arm) in lie.arms.into_iter().enumerate() {
                assert!(sign * arm >= 0.0, "{} at {angles:?}: {arm}", tied.name);
                // A few centimeters, as in real arms.
                assert!(
                    arm == 0.0 || (0.005..0.06).contains(&arm.abs()),
                    "{k} {arm}"
                );
            }
            // The biceps and the long triceps pass two joints. If both joints are bent all the way,
            // they are slack, as in real arms.
            let least = if tied.points.len() == 3 { 0.0 } else { 0.35 };
            let stretch = tied.muscle.stretch(lie.length);
            assert!((least..1.9).contains(&stretch), "{} {stretch}", tied.name);
        }
    }
}

#[test]
fn an_arm_without_muscles_keeps_its_energy() {
    let mut arm = Arm::new();
    arm.muscles.clear();
    arm.activations.clear();
    arm.load = 1.0;
    arm.angles = [1.2, 0.9];
    let before = arm.energy();
    // Friction in the joints takes a little away, and nothing else does.
    let mut lost = 0.0;
    for _ in 0..30_000 {
        let [v, w] = arm.speeds;
        arm.swing(1e-5);
        lost += 0.3 * 1e-5 * (v * v + w * w);
        assert!(arm.angles[1] > 0.01 && arm.angles[1] < 2.49, "at the limit");
    }
    let error = arm.energy() + lost - before;
    assert!(lost > 0.05 && error.abs() < 2e-3, "{lost} {error}");
}

#[test]
fn reaching_finds_the_angles() {
    let mut random = Pcg32::new(7);
    for _ in 0..300 {
        let angles = random_angles(&mut random);
        let [_, hand] = joints(angles);
        let [_, found] = joints(reach(hand));
        let off = (found[0] - hand[0]).hypot(found[1] - hand[1]);
        assert!(off < 1e-9, "{angles:?} {hand:?} {found:?}");
    }
    // Too far away: the arm is straight and points there.
    let [shoulder, elbow] = reach([3.0, 0.0]);
    assert!(elbow == 0.0 && (shoulder - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
}

#[test]
fn no_other_way_to_share_the_work_is_easier() {
    let mut random = Pcg32::new(5);
    for _ in 0..300 {
        let mut torque = || 60.0 * random.unit() - 30.0;
        let torques: Vec<Vec2> = (0..6).map(|_| [torque(), torque()]).collect();
        // Something that is possible for sure.
        let some: Vec<f64> = (0..6).map(|_| random.unit()).collect();
        let sum = |a: &[f64]| {
            let mut out = [0.0; 2];
            for (c, a) in torques.iter().zip(a) {
                out[0] += c[0] * a;
                out[1] += c[1] * a;
            }
            out
        };
        let needed = sum(&some);
        let best = share_work(&torques, needed, 0.0);
        let found = sum(&best);
        let off = (found[0] - needed[0]).hypot(found[1] - needed[1]);
        assert!(off < 1e-3, "{off}");
        let effort = |a: &[f64]| a.iter().map(|x| x * x).sum::<f64>();
        assert!(effort(&best) <= effort(&some) + 1e-4);
        assert!(best.iter().all(|a| (0.0..=1.0).contains(a)));
    }
}

#[test]
fn muscles_that_are_too_weak_do_what_they_can() {
    let active = share_work(&[[0.0, 40.0], [0.0, 20.0], [0.0, -30.0]], [0.0, 500.0], 0.0);
    assert_eq!(active, [1.0, 1.0, 0.0]);
    // With tension, the other side pulls as well, and the sum is still right.
    let active = share_work(&[[0.0, 40.0], [0.0, -30.0]], [0.0, 10.0], 0.2);
    assert!((active[1] - 0.2).abs() < 1e-12);
    assert!((40.0 * active[0] - 30.0 * 0.2 - 10.0).abs() < 1e-3);
}

#[test]
fn the_hand_gets_to_its_goal_and_stays_there() {
    for load in [0.0, 4.0, 8.0] {
        for goal in [[0.3, 0.0], [0.45, -0.2], [0.25, 0.4], [0.1, -0.5]] {
            let mut arm = Arm::new();
            arm.load = load;
            arm.goal = goal;
            arm.advance(3.0);
            let [x, y] = arm.hand();
            let off = (x - goal[0]).hypot(y - goal[1]);
            let speed = arm.speeds[0].hypot(arm.speeds[1]);
            assert!(
                off < 0.01 && speed < 0.02,
                "{load} kg to {goal:?}: {off} {speed}"
            );
            // The muscles hold exactly what gravity pulls.
            let mut torque = arm.needed().map(|t| -t);
            for (tied, force) in arm.muscles.iter().zip(arm.forces()) {
                let arms = tied.lie(arm.angles).arms;
                torque[0] += force * arms[0];
                torque[1] += force * arms[1];
            }
            assert!(torque[0].hypot(torque[1]) < 0.5, "{torque:?}");
        }
    }
}

#[test]
fn a_muscle_pulls_much_harder_than_the_weight_that_it_holds() {
    let mut arm = Arm::new();
    arm.load = 5.0;
    // The upper arm hangs down, and the lower arm is level.
    arm.goal = [0.34, -0.30];
    arm.advance(3.0);
    let forces = arm.forces();
    let bends = forces[2] + forces[3];
    assert!(bends > 8.0 * 5.0 * 9.81, "{bends}");
    // Both help each other, and the triceps rests.
    assert!(arm.activations[2] > 0.05 && arm.activations[3] > 0.05);
    assert!(arm.activations[5] < 0.02);
}

#[test]
fn too_much_weight_pulls_the_arm_down() {
    let mut arm = Arm::new();
    arm.load = 40.0;
    arm.goal = [0.6, 0.0];
    let (mut lowest, mut strongest) = (0.0_f64, 0.0_f64);
    for _ in 0..40 {
        arm.advance(0.1);
        lowest = lowest.min(arm.hand()[1]);
        strongest = arm.activations.iter().copied().fold(strongest, f64::max);
    }
    assert!(lowest < -0.3 && strongest > 0.99, "{lowest} {strongest}");
    // Without a signal from the nerves, the empty arm hangs down.
    arm.awake = false;
    arm.load = 0.0;
    arm.advance(12.0);
    assert!(arm.activations.iter().all(|a| *a < 1e-6));
    assert!(arm.hand()[1] < -0.55, "{:?}", arm.hand());
}

#[test]
fn tense_muscles_hold_the_arm_tighter() {
    let push = |tension: f64| {
        let mut arm = Arm::new();
        arm.goal = [0.4, -0.2];
        arm.tension = tension;
        arm.advance(2.0);
        let before = arm.hand();
        arm.push = [0.0, -25.0];
        arm.advance(0.08);
        arm.push = [0.0; 2];
        let mut most = 0.0_f64;
        for _ in 0..50 {
            arm.advance(0.01);
            let now = arm.hand();
            most = most.max((now[0] - before[0]).hypot(now[1] - before[1]));
        }
        most
    };
    let [slack, tense] = [push(0.0), push(0.4)];
    assert!(tense < 0.8 * slack, "{slack} {tense}");
}

#[test]
fn an_active_muscle_gets_short_and_thick() {
    let mut muscle = Flesh::new(0.2, 0.025, 14, 5.0);
    assert!((muscle.length() - 1.0).abs() < 1e-12 && (muscle.volume() - 1.0).abs() < 1e-12);
    muscle.advance(1.0);
    let slack = muscle.length();
    assert!(slack > 1.0, "the weight pulls it longer: {slack}");
    muscle.activation = 0.7;
    muscle.advance(1.5);
    let (length, thick, volume) = (muscle.length(), muscle.thickness(), muscle.volume());
    assert!(length < 0.85 * slack && thick > 1.05, "{length} {thick}");
    assert!((volume - 1.0).abs() < 0.03, "{volume}");
    // Not more than physics allows: length times cross section stays about the same.
    assert!(thick * thick * length < 1.25, "{thick} {length}");
}

#[test]
fn without_a_fixed_volume_a_muscle_does_not_bulge() {
    let mut muscle = Flesh::new(0.2, 0.025, 14, 5.0);
    muscle.keeps_volume = false;
    muscle.activation = 0.7;
    muscle.advance(1.5);
    assert!(muscle.volume() < 0.85, "{}", muscle.volume());
}

#[test]
fn more_activation_holds_more_weight() {
    let length = |activation: f64, load: f64| {
        let mut muscle = Flesh::new(0.2, 0.025, 10, load);
        muscle.activation = activation;
        muscle.advance(1.5);
        muscle.length()
    };
    assert!(length(0.3, 10.0) > length(0.6, 10.0));
    assert!(length(0.6, 10.0) > length(1.0, 10.0));
    assert!(length(0.6, 20.0) > length(0.6, 5.0));
}

#[test]
fn the_surface_is_closed_and_points_outward() {
    let muscle = Flesh::new(0.2, 0.025, 8, 0.0);
    let points = muscle.points();
    let mut volume = 0.0;
    let mut edges = std::collections::HashMap::new();
    for [a, b, c] in muscle.surface() {
        let [p, q, r] = [points[a], points[b], points[c]];
        volume += p[0] * (q[1] * r[2] - q[2] * r[1])
            + p[1] * (q[2] * r[0] - q[0] * r[2])
            + p[2] * (q[0] * r[1] - q[1] * r[0]);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *edges.entry((from, to)).or_insert(0) += 1;
        }
    }
    assert!(volume > 0.0);
    assert!(
        edges
            .iter()
            .all(|((a, b), n)| *n == 1 && edges.contains_key(&(*b, *a)))
    );
    assert_eq!(
        muscle.fibers().len() * muscle.fibers()[0].len(),
        points.len()
    );
}
