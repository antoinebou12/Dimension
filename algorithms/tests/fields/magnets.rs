use algorithms::fields::magnetic::{PERMEABILITY, Wire, coil, field};
use algorithms::fields::magnets::*;
use algorithms::more_statistic::Pcg32;
use std::f64::consts::PI;

const BAR: Shape = Shape {
    radius: 0.005,
    balls: 4,
    density: 7500.0,
    remanence: 1.0,
};
const BALL: Shape = Shape { balls: 1, ..BAR };

fn add(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// A vector with parts from −1 to 1.
fn any(random: &mut Pcg32) -> [f64; 3] {
    [0; 3].map(|_| 2.0 * random.unit() - 1.0)
}

const DIRECTIONS: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[test]
fn a_dipole_is_a_small_loop_with_a_current() {
    // One ampere around a circle of 1 cm², seen from half a meter away.
    let wire = Wire {
        path: coil(0.0, (1e-4 / PI).sqrt(), 0.0, 1, 200),
        current: 1.0,
    };
    let mut random = Pcg32::new(3);
    for _ in 0..20 {
        let at = add([0.0; 3], any(&mut random), 0.5);
        let at = add([0.3, 0.3, 0.3], at, 1.0);
        let exact = field(std::slice::from_ref(&wire), at);
        let dipole = dipole_field([1e-4, 0.0, 0.0], at, 0.0);
        assert!(length(add(exact, dipole, -1.0)) < 5e-3 * length(exact));
    }
}

#[test]
fn the_force_agrees_with_the_textbooks() {
    // 3 μ₀ m² / 2π z⁴ on one line, half of it side by side, and then with the other sign.
    let unit = 3.0 * PERMEABILITY / (4.0 * PI * 0.1_f64.powi(4));
    let up = [0.0, 0.0, 1.0];
    let line = dipole_force(up, up, [0.0, 0.0, 0.1], 0.0);
    let side = dipole_force(up, up, [0.1, 0.0, 0.0], 0.0);
    assert!((line[2] / unit + 2.0).abs() < 1e-12 && (side[0] / unit - 1.0).abs() < 1e-12);
}

#[test]
fn force_and_torque_are_the_derivative_of_the_energy() {
    let mut random = Pcg32::new(1);
    let step = 1e-7;
    for round in 0..60 {
        // Some of them overlap, where the formula for the force is another one.
        let shape = if round % 2 == 0 { BAR } else { BALL };
        let reach = if round % 3 == 0 { 0.006 } else { 0.05 };
        let a = Magnet::at_rest(add([0.0; 3], any(&mut random), reach), any(&mut random));
        let b = Magnet::at_rest([0.0; 3], any(&mut random));
        let found = interaction(&shape, &a, &b);
        let size = energy(&shape, &a, &b).abs() / reach + length(found.force);
        for direction in DIRECTIONS {
            let slope = |change: &dyn Fn(f64) -> f64| (change(-step) - change(step)) / (2.0 * step);
            let moved = |s| {
                energy(
                    &shape,
                    &Magnet {
                        place: add(a.place, direction, s),
                        ..a
                    },
                    &b,
                )
            };
            assert!((slope(&moved) - dot(found.force, direction)).abs() < 1e-3 * size);
            for (own, torque) in [(a, found.torques[0]), (b, found.torques[1])] {
                let turned = |s| {
                    let axis = add(own.axis, cross(direction, own.axis), s);
                    let own = Magnet::at_rest(own.place, axis);
                    if own.place == a.place {
                        energy(&shape, &own, &b)
                    } else {
                        energy(&shape, &a, &own)
                    }
                };
                let error = slope(&turned) - dot(torque, direction);
                assert!(error.abs() < 1e-3 * size * 0.02, "{error}");
            }
        }
    }
}

#[test]
fn far_away_the_force_falls_with_the_fourth_power() {
    let bar = |place| Magnet::at_rest(place, [1.0, 0.0, 0.0]);
    let force = |place| length(interaction(&BAR, &bar(place), &bar([0.0; 3])).force);
    let slope = |from: [f64; 3], factor: f64| {
        (force(from.map(|v| factor * v)) / force(from)).ln() / factor.ln()
    };
    let (line, side) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let at = |direction: [f64; 3], distance| direction.map(|v| distance * v);
    assert!((slope(at(line, 0.5), 2.0) + 4.0).abs() < 0.02);
    assert!((slope(at(side, 0.5), 2.0) + 4.0).abs() < 0.02);
    // Bars that almost touch are not points. The distance of their middles tells less then.
    assert!(slope(at(line, 0.041), 1.01) < -8.0);
    assert!(slope(at(side, 0.02), 1.01) > -2.7);
}

/// Momentum, and angular momentum around the origin.
fn momentum(scene: &Magnets) -> [[f64; 3]; 2] {
    let mass = scene.shape.mass();
    let sum = |total: [[f64; 3]; 2], m: &Magnet| {
        let around = add(m.spin, cross(m.place, m.velocity), mass);
        [add(total[0], m.velocity, mass), add(total[1], around, 1.0)]
    };
    scene.magnets.iter().fold([[0.0; 3]; 2], sum)
}

fn cloud(shape: Shape, count: usize, reach: f64, seed: u64) -> Magnets {
    let mut random = Pcg32::new(seed);
    let mut scene = Magnets::new(shape);
    while scene.magnets.len() < count {
        let mut new = Magnet::at_rest(add([0.0; 3], any(&mut random), reach), any(&mut random));
        new.velocity = any(&mut random).map(|v| 0.3 * v);
        new.spin = any(&mut random).map(|v| 1e-5 * v);
        if scene.magnets.iter().all(|m| gap(&shape, m, &new) > 0.0) {
            scene.magnets.push(new);
        }
    }
    scene
}

#[test]
fn collisions_keep_both_momenta() {
    let mut scene = cloud(BAR, 8, 0.05, 5);
    scene.friction = 0.4;
    let [before, around] = momentum(&scene);
    scene.advance(1.0);
    let touching = (1..8).any(|i| gap(&BAR, &scene.magnets[0], &scene.magnets[i]) < 1e-5);
    assert!(touching, "nothing happened");
    let [after, around_after] = momentum(&scene);
    // The snap of two magnets is about 0.1 kg·m/s, and 1e-3 kg·m²/s around the middle.
    assert!(length(add(after, before, -1.0)) < 1e-13);
    assert!(length(add(around_after, around, -1.0)) < 1e-14);
}

#[test]
fn flying_magnets_keep_their_energy() {
    // They pass with a gap of 5 mm, turn each other, and never touch.
    let run = |step: f64| {
        let mut scene = Magnets::new(BAR);
        for side in [-1.0, 1.0] {
            let mut one = Magnet::at_rest([0.08 * side, 0.02 * side, 0.0], [0.3, side, 0.2]);
            one.velocity = [-1.5 * side, 0.0, 0.0];
            scene.magnets.push(one);
        }
        let start = scene.energy();
        let mut worst = 0.0_f64;
        for _ in 0..(0.1 / step) as usize {
            scene.step(step);
            worst = worst.max((scene.energy() / start - 1.0).abs());
        }
        assert!(scene.magnets[0].place[0] > 0.03, "they did not pass");
        assert!(length(scene.magnets[0].spin) > 1e-4, "they did not turn");
        worst
    };
    let (long, short) = (run(4e-4), run(1e-4));
    // The error falls with the square of the step.
    assert!(long < 2e-4 && short < long / 12.0, "{long} {short}");
}

#[test]
fn the_gap_is_the_smallest_distance() {
    let mut random = Pcg32::new(9);
    let half = BAR.half_length();
    for _ in 0..40 {
        let new =
            |random: &mut Pcg32| Magnet::at_rest(add([0.0; 3], any(random), 0.03), any(random));
        let (a, b) = (new(&mut random), new(&mut random));
        let place = |m: &Magnet, i: i32| add(m.place, m.axis, half * f64::from(i) / 100.0);
        let mut least = f64::INFINITY;
        for i in -100..=100 {
            for j in -100..=100 {
                least = least.min(length(add(place(&a, i), place(&b, j), -1.0)));
            }
        }
        let found = gap(&BAR, &a, &b) + 2.0 * BAR.radius;
        assert!(found <= least + 1e-12 && found > least - 3e-4);
    }
}

/// A room like on the page: 40 cm wide and 26 cm deep.
fn room(scene: &mut Magnets, height: f64) {
    let wall = |normal, offset| Wall { normal, offset };
    scene.walls = vec![
        wall([0.0, 1.0, 0.0], 0.0),
        wall([0.0, -1.0, 0.0], -height),
        wall([1.0, 0.0, 0.0], -0.2),
        wall([-1.0, 0.0, 0.0], -0.2),
        wall([0.0, 0.0, 1.0], -0.13),
        wall([0.0, 0.0, -1.0], -0.13),
    ];
}

#[test]
fn magnets_on_a_table_come_to_rest() {
    let mut scene = cloud(BAR, 6, 0.09, 4);
    for magnet in &mut scene.magnets {
        magnet.place[1] += 0.1;
    }
    room(&mut scene, 0.3);
    (scene.gravity, scene.friction, scene.drag) = ([0.0, -9.81, 0.0], 0.3, 0.8);
    scene.advance(3.0);
    for magnet in &scene.magnets {
        assert!(length(magnet.velocity) < 0.02, "{magnet:?}");
        let lowest = magnet.place[1] - magnet.axis[1].abs() * BAR.half_length();
        assert!((lowest - BAR.radius) > -1e-5, "{magnet:?}");
    }
}

#[test]
fn nothing_on_the_page_makes_the_magnets_explode() {
    // The strongest material, and a hand that pulls at any magnet to any place, as fast as it can.
    let strongest = Shape {
        remanence: 1.4,
        ..BAR
    };
    for (shape, count, gravity) in [
        (strongest, 6, 9.81),
        (strongest, 6, 0.0),
        (
            Shape {
                balls: 1,
                ..strongest
            },
            14,
            9.81,
        ),
        (
            Shape {
                remanence: 0.0,
                ..BAR
            },
            6,
            9.81,
        ),
    ] {
        let mut scene = cloud(shape, count, 0.08, 11);
        for magnet in &mut scene.magnets {
            magnet.place[1] += 0.11;
        }
        room(&mut scene, 0.25);
        (scene.gravity, scene.friction, scene.drag) = ([0.0, -gravity, 0.0], 0.6, 0.8);
        let mut random = Pcg32::new(12);
        for frame in 0..60 {
            if frame % 8 == 0 {
                let strength = 40.0;
                let magnet = random.below(count as u32) as usize;
                let along = (2.0 * random.unit() - 1.0) * shape.half_length();
                let target = add([0.0, 0.1, 0.0], any(&mut random), 0.5);
                scene.hand = Some(Hand {
                    magnet,
                    along,
                    target,
                    strength,
                });
            }
            // A slow computer gives long pictures. Longer ones are cut by the page.
            scene.advance(if frame % 40 == 39 { 0.1 } else { 1.0 / 60.0 });
            for (i, magnet) in scene.magnets.iter().enumerate() {
                assert!(length(magnet.velocity) < 12.0, "{frame} {magnet:?}");
                for wall in &scene.walls {
                    let depth = wall.offset - dot(magnet.place, wall.normal);
                    assert!(depth < 0.0, "{frame} {magnet:?}");
                }
                for other in &scene.magnets[..i] {
                    let gap = gap(&shape, magnet, other);
                    assert!(gap > -0.2 * shape.radius, "{frame}: {gap}");
                }
            }
        }
    }
}

#[test]
fn a_ray_finds_the_magnet_in_front() {
    let mut scene = Magnets::new(BAR);
    for z in [-0.1, 0.0] {
        let bar = Magnet::at_rest([0.0, 0.0, z], [1.0, 0.0, 0.0]);
        scene.magnets.push(bar);
    }
    let (found, along) = scene.pick([0.01, 0.0, 1.0], [0.0, 0.0, -1.0]).unwrap();
    assert!(found == 1 && (along - 0.01).abs() < 1e-12);
    assert_eq!(scene.pick([0.01, 0.02, 1.0], [0.0, 0.0, -1.0]), None);
    assert_eq!(scene.pick([0.01, 0.0, -1.0], [0.0, 0.0, -1.0]), None);
}

#[test]
fn one_magnet_or_none_is_fine() {
    let mut scene = Magnets::new(BALL);
    assert!(scene.advance(0.0) > 0);
    scene
        .magnets
        .push(Magnet::at_rest([0.0; 3], [0.0, 2.0, 0.0]));
    scene.advance(1.0);
    assert_eq!(scene.magnets[0], Magnet::at_rest([0.0; 3], [0.0, 1.0, 0.0]));
    // Two dipoles at the same place have no direction, but also no infinite force.
    let same = interaction(&BALL, &scene.magnets[0], &scene.magnets[0]);
    assert_eq!(same.force, [0.0; 3]);
}

#[test]
fn a_table_holds_magnets_until_the_pull_is_stronger_than_friction() {
    // Two bars in one line with μ = 0.3. Friction can hold μ m g, so the bars wait at a distance
    // where the pull is a bit weaker, and jump from one where it is a bit stronger.
    let table = 0.3 * 9.81;
    let pair =
        |distance: f64| [0.0, distance].map(|x| Magnet::at_rest([x, 0.0, 0.0], DIRECTIONS[0]));
    let force = |distance: f64| {
        let [a, b] = pair(distance);
        length(interaction(&BAR, &a, &b).force)
    };
    let mut distance = 0.04;
    while force(distance) > table * BAR.mass() {
        distance += 1e-4;
    }
    for (factor, jumps) in [(1.01, false), (0.98, true)] {
        let mut scene = Magnets::new(BAR);
        scene.table = table;
        scene.magnets.extend(pair(factor * distance));
        let before = scene.magnets.clone();
        scene.advance(2.0);
        let left = gap(&BAR, &scene.magnets[0], &scene.magnets[1]);
        if jumps {
            assert!(left.abs() < 1e-4, "{left}");
        } else {
            assert_eq!(scene.magnets, before);
        }
    }
}

#[test]
fn a_flat_scene_stays_exactly_flat() {
    // The strongest magnets of the page, and a hand that pulls one of them through all others.
    let shape = Shape {
        remanence: 1.4,
        ..BAR
    };
    let mut random = Pcg32::new(21);
    let mut scene = Magnets::new(shape);
    for i in 0..6 {
        let place = [
            0.05 * f64::from(i % 3) - 0.05,
            0.06 * f64::from(i / 3) - 0.03,
            0.0,
        ];
        let axis = [random.unit() - 0.5, random.unit() - 0.5, 0.0];
        scene.magnets.push(Magnet::at_rest(place, axis));
    }
    for normal in [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
    ] {
        let offset = -0.1;
        scene.walls.push(Wall { normal, offset });
    }
    (scene.friction, scene.table, scene.drag) = (0.3, 3.0, 0.8);
    for frame in 0..90 {
        let time = f64::from(frame) / 60.0;
        scene.hand = Some(Hand {
            magnet: 0,
            along: if frame < 45 { 0.015 } else { -0.015 },
            target: [0.15 * (9.0 * time).sin(), 0.15 * (7.0 * time).cos(), 0.0],
            strength: 40.0,
        });
        scene.advance(1.0 / 60.0);
        for (i, magnet) in scene.magnets.iter().enumerate() {
            let out = [magnet.place[2], magnet.axis[2], magnet.velocity[2]];
            assert_eq!(out, [0.0; 3], "{frame} {i}");
            assert!(length(magnet.velocity) < 12.0, "{frame} {magnet:?}");
            for other in &scene.magnets[..i] {
                assert!(gap(&shape, magnet, other) > -0.2 * shape.radius);
            }
        }
    }
}
