use algorithms::mechanics::constraints::*;

const G: f64 = 9.81;
const H: f64 = 1.0 / 60.0;

fn run(world: &mut World, seconds: f64) {
    for _ in 0..(seconds / H).round() as usize {
        world.step(H);
    }
}

/// Weight below each joint of a chain, in newtons.
fn weights(rods: usize, ratio: f64) -> Vec<f64> {
    (0..=rods)
        .map(|i| G * (ratio + (rods - i) as f64))
        .collect()
}

#[test]
fn a_push_keeps_the_momentum_of_two_bodies() {
    let mut a = Body::new([0.0, 0.0], 0.3, [0.2, 0.1], 1.0);
    let mut b = Body::new([0.7, 0.2], -0.8, [0.1, 0.3], 3.0);
    a.speed = [1.0, -2.0, 4.0];
    b.speed = [-0.5, 0.3, -2.0];
    let mut all = [a, b];
    // Momentum along x and y, and turning around the origin.
    let sum = |all: &[Body]| {
        all.iter().fold([0.0; 3], |[x, y, turn], b| {
            let [u, v, spin] = b.speed.map(|s| s * b.mass());
            let inertia = 1.0 / (b.give[2] * b.mass());
            let around = b.place[0] * v - b.place[1] * u + spin * inertia;
            [x + u, y + v, turn + around]
        })
    };
    let before = sum(&all);
    let mut rows = [Row::along(&all, [0, 1], [0.4, 0.15], [0.6, 0.8])];
    assert!(rows[0].rate(&all).abs() > 0.3);
    correct(&mut rows, 0, &mut all);
    assert!(rows[0].rate(&all).abs() < 1e-12);
    for (b, a) in before.iter().zip(sum(&all)) {
        assert!((a - b).abs() < 1e-12);
    }
}

#[test]
fn many_rounds_find_the_same_pushes_as_the_direct_solver() {
    let mut world = World::chain(6, 5.0);
    world.bodies[4].speed = [2.0, 0.5, -3.0]; // somebody has hit it
    world.begin(H);
    let mut direct = world.clone();
    direct.solve_joints().unwrap();
    for _ in 0..3000 {
        world.round();
    }
    for (a, b) in world.rows().iter().zip(direct.rows()) {
        assert!((a.push - b.push).abs() < 1e-6 * (1.0 + b.push.abs()));
    }
}

#[test]
fn a_joint_carries_what_hangs_below_it() {
    let mut world = World::chain(8, 20.0);
    world.method = Method::AtOnce;
    run(&mut world, 1.0);
    for (joint, weight) in world.joints.iter().zip(weights(8, 20.0)) {
        // The first body of the pair is above, and the push on it points down.
        let force = joint.push[1] / H;
        assert!((force - weight).abs() < 1e-6 * weight, "{force} {weight}");
        assert!(joint.push[0].abs() < 1e-9);
    }
    assert!(world.error() < 1e-9);
}

#[test]
fn a_heavy_weight_needs_more_rounds() {
    let rounds = |ratio: f64| {
        let mut world = World::chain(7, ratio);
        world.begin(H);
        let right = weights(7, ratio)[0] * H;
        (1..)
            .find(|_| {
                world.round();
                (world.rows()[1].push / right - 1.0).abs() < 0.01
            })
            .unwrap()
    };
    // The page tells these numbers.
    let [light, heavy] = [rounds(1.0), rounds(100.0)];
    assert_eq!(light, 114);
    assert!((3250..3350).contains(&heavy), "{heavy} rounds");
}

#[test]
fn the_pushes_of_the_last_step_are_a_good_start() {
    let gap = |warm_start| {
        let mut world = World::chain(8, 5.0);
        world.warm_start = warm_start;
        run(&mut world, 4.0);
        world.error()
    };
    let [cold, warm] = [gap(false), gap(true)];
    assert!(warm < 1e-3 && cold > 20.0 * warm, "{cold} and {warm}");
}

#[test]
fn a_soft_row_is_a_damped_spring() {
    // m·v' = m·v − h·(k·(x + h·v') + c·v') − h·m·g, solved for v'.
    let (mass, frequency, damping) = (3.0, 2.0, 0.4);
    let turn = std::f64::consts::TAU * frequency;
    let (k, c) = (mass * turn * turn, 2.0 * mass * damping * turn);
    let (mut x, mut v) = (0.3, 0.0);
    let wall = Body::fixed([0.0; 2], 0.0, [1.0; 2]);
    let mut all = [wall, Body::new([0.0, x], 0.0, [0.1; 2], mass)];
    for _ in 0..200 {
        v = (mass * v - H * k * x - H * mass * G) / (mass + H * H * k + H * c);
        x += H * v;
        all[1].speed[1] -= G * H;
        let middle = [0.0, all[1].place[1]];
        let mut rows = [Row::along(&all, [0, 1], middle, [0.0, 1.0])];
        let spring = Repair::Spring { frequency, damping };
        spring.aim(&mut rows[0], &all, middle[1], H);
        correct(&mut rows, 0, &mut all);
        all[1].place[1] += H * all[1].speed[1];
        assert!((all[1].place[1] - x).abs() < 1e-12);
    }
    assert!((x + mass * G / k).abs() < 1e-3);
}

#[test]
fn a_box_slides_when_the_slope_is_steeper_than_the_friction() {
    let slide = |angle: f64, friction: f64| {
        let ground = Body::fixed([0.0; 2], angle, [50.0, 1.0]);
        let middle = ground.to_world([0.0, 1.2]);
        let mut world = World::new(vec![ground, Body::new(middle, angle, [0.3, 0.2], 2.0)]);
        world.pairs = vec![[0, 1]];
        world.friction = friction;
        run(&mut world, 1.0);
        let [x, y, spin] = world.bodies[1].speed;
        assert!(spin.abs() < 0.02);
        x.hypot(y)
    };
    // The critical angle for μ = 0.5 is 26.6°.
    assert!(slide(0.44, 0.5) < 1e-3);
    let speed = slide(0.6, 0.5);
    let right = G * (0.6_f64.sin() - 0.5 * 0.6_f64.cos());
    assert!((speed / right - 1.0).abs() < 0.02, "{speed} {right}");
}

#[test]
fn boxes_touch_at_two_corners() {
    let floor = Body::fixed([0.0; 2], 0.0, [2.0, 1.0]);
    let mut lying = Body::new([1.8, 1.49], 0.0, [0.5; 2], 1.0);
    let both = touch(&floor, &lying, 0.02).map(Option::unwrap);
    for contact in both {
        assert!((contact.gap + 0.01).abs() < 1e-12);
        assert_eq!(contact.normal, [0.0, 1.0]);
        assert!((contact.place[1] - 0.995).abs() < 1e-12);
    }
    // One end hangs over the edge, so the contact ends there.
    let mut ends = both.map(|c| c.place[0]);
    ends.sort_by(f64::total_cmp);
    assert!((ends[0] - 1.3).abs() < 1e-12 && (ends[1] - 2.0).abs() < 1e-12);
    // The other way round, the normal turns around.
    let turned = touch(&lying, &floor, 0.02).map(Option::unwrap);
    assert!(turned.iter().all(|c| (c.normal[1] + 1.0).abs() < 1e-12));
    // On its corner, it touches once.
    lying.place = [0.0, 1.0 + 0.5_f64.sqrt(), 0.25 * std::f64::consts::PI];
    assert_eq!(touch(&floor, &lying, 0.02).iter().flatten().count(), 1);
    lying.place[1] += 0.1;
    assert_eq!(touch(&floor, &lying, 0.02), [None; 2]);
}

#[test]
fn a_tower_stands_and_each_box_carries_the_ones_above() {
    let mut world = World::stack(6, 1.0);
    run(&mut world, 5.0);
    for i in 0..6 {
        let below = world.contacts().iter().filter(|c| c.bodies == [i, i + 1]);
        let force: f64 = below.map(|c| c.push[0] / H).sum();
        assert!((force / (G * (6 - i) as f64) - 1.0).abs() < 0.03, "{force}");
        assert!(world.bodies[i + 1].place[0].abs() < 0.02);
    }
}

#[test]
fn a_heavy_box_on_top_needs_more_rounds() {
    let height = |rounds| {
        let mut world = World::stack(6, 10.0);
        world.method = Method::Rounds(rounds);
        run(&mut world, 10.0);
        world.bodies[6].place[1]
    };
    let [few, many] = [height(10), height(50)];
    assert!(few < 0.5, "the tower stands with 10 rounds: {few}");
    assert!((many - 1.65).abs() < 0.02, "{many}");
}

#[test]
fn small_steps_calm_a_swinging_chain() {
    // All joints are solved exactly. But a force keeps its direction for a whole step, and this is
    // too long for a light rod that a heavy weight pulls at.
    let gap = |steps: u32| {
        let mut world = World::chain(8, 100.0);
        world.method = Method::AtOnce;
        world.bodies[9].speed[0] = 1.5;
        let mut worst: f64 = 0.0;
        for _ in 0..240 * steps {
            world.step(H / f64::from(steps));
            worst = worst.max(world.error());
        }
        worst
    };
    let [one, four] = [gap(1), gap(4)];
    assert!(one > 0.05 && four < 1e-3, "{one} and {four}");
}

#[test]
fn without_repair_the_chain_drifts_apart() {
    let gap = |repair| {
        let mut world = World::chain(8, 1.0);
        world.repair = repair;
        for body in &mut world.bodies[1..] {
            body.speed[0] = 1.5;
        }
        run(&mut world, 20.0);
        world.error()
    };
    let never = gap(Repair::Never);
    let push = gap(Repair::Push(0.2));
    let spring = gap(Repair::Spring {
        frequency: 30.0,
        damping: 1.0,
    });
    assert!(
        never > 10.0 * push && never > 10.0 * spring,
        "{never} {push} {spring}"
    );
}

#[test]
fn springs_keep_a_bridge_calm() {
    let fastest = |repair| {
        let mut world = World::bridge(10, 2.0);
        world.repair = repair;
        run(&mut world, 10.0);
        let mut most: f64 = 0.0;
        for _ in 0..120 {
            world.step(H);
            let speeds = world.bodies.iter().map(|b| b.speed[0].hypot(b.speed[1]));
            most = speeds.fold(most, f64::max);
        }
        most
    };
    let push = fastest(Repair::Push(0.1));
    let spring = fastest(Repair::Spring {
        frequency: 30.0,
        damping: 1.0,
    });
    assert!(push > 0.5 && spring < 0.2, "{push} and {spring}");
}

#[test]
fn every_setting_of_the_page_stays_in_the_picture() {
    let spring = Repair::Spring {
        frequency: 30.0,
        damping: 1.0,
    };
    let survives = |scene: usize, ratio: f64| {
        for method in [Method::Rounds(1), Method::Rounds(20), Method::AtOnce] {
            for repair in [Repair::Never, Repair::Push(0.1), Repair::Push(1.0), spring] {
                for warm_start in [false, true] {
                    let mut world = match scene {
                        0 => World::chain(8, ratio),
                        1 => World::stack(6, ratio),
                        _ => World::bridge(8, ratio),
                    };
                    (world.method, world.repair) = (method, repair);
                    world.warm_start = warm_start;
                    let last = world.bodies.len() - 1;
                    for k in 0..120 {
                        // A hand pulls the last body to and fro.
                        let to = if k % 60 < 30 { [1.5, 2.0] } else { [-1.5, 0.5] };
                        world.hand = (k > 30).then_some((last, [0.05, 0.0], to));
                        world.step(H);
                    }
                    let far = |b: &Body| b.place.iter().any(|p| !p.is_finite() || p.abs() > 300.0);
                    let name = format!("{scene} {ratio} {method:?} {repair:?} {warm_start}");
                    assert!(!world.bodies.iter().any(far), "{name}");
                }
            }
        }
    };
    std::thread::scope(|all| {
        for scene in 0..3 {
            for ratio in [1.0, 100.0] {
                all.spawn(move || survives(scene, ratio));
            }
        }
    });
}
