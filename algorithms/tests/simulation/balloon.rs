use algorithms::simulation::balloon::*;
use std::collections::HashMap;
use std::f32::consts::PI;

const FRAME: f32 = 1.0 / 60.0;
const RADIUS: f32 = 0.05;

/// A ball from an octahedron whose triangles are split into four again and again.
fn ball(height: f32, splits: usize) -> Balloon {
    let mut points: Vec<[f32; 3]> = vec![
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    let mut triangles = Vec::new();
    for (x, y, z) in [(0, 2, 4), (0, 3, 5), (1, 2, 5), (1, 3, 4)] {
        triangles.push([x, y, z]);
    }
    for (x, y, z) in [(0, 2, 5), (0, 3, 4), (1, 2, 4), (1, 3, 5)] {
        triangles.push([x, z, y]);
    }
    for _ in 0..splits {
        let mut middles = HashMap::new();
        let mut middle = |a: u32, b: u32| {
            *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let sum = [0, 1, 2].map(|k| points[a as usize][k] + points[b as usize][k]);
                let long = sum.iter().map(|v| v * v).sum::<f32>().sqrt();
                points.push(sum.map(|v| v / long));
                points.len() as u32 - 1
            })
        };
        let mut finer = Vec::new();
        for [a, b, c] in triangles {
            let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
            finer.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        triangles = finer;
    }
    let place = |p: &[f32; 3]| [RADIUS * p[0], height + RADIUS * p[1], RADIUS * p[2]];
    Balloon::new(
        points.iter().map(place).collect(),
        triangles,
        Rubber::default(),
    )
}

/// Pumps for a second. All the air at once would be an explosion.
fn pump(balloon: &mut Balloon, gas: f32) {
    let part = (gas - balloon.gas) / 60.0;
    for _ in 0..60 {
        balloon.gas += part;
        balloon.step(FRAME);
    }
}

#[test]
fn the_pressure_has_a_maximum_like_in_theory() {
    let mut balloon = ball(0.0, 3);
    balloon.gravity = [0.0; 3];
    let empty = balloon.volume();
    assert!((empty / (4.0 / 3.0 * PI * RADIUS.powi(3)) - 1.0).abs() < 0.03);
    let mut last = Vec::new();
    for stretch in [1.1_f32, 1.38, 2.0] {
        pump(&mut balloon, empty * stretch.powi(3));
        for _ in 0..40 {
            balloon.step(FRAME);
        }
        let real = (balloon.volume() / empty).cbrt();
        let theory = balloon.rubber.pressure(RADIUS, real);
        let part = balloon.pressure() / theory;
        assert!((part - 1.0).abs() < 0.03, "{part} of the theory at {real}");
        last.push(balloon.pressure());
    }
    assert!(last[1] > 1.1 * last[0] && last[1] > 1.2 * last[2]);
}

#[test]
fn the_plate_carries_the_pressure_on_its_area() {
    let mut balloon = ball(0.08, 4);
    balloon.floor = Some(0.0);
    let full = 5.0 * balloon.volume();
    pump(&mut balloon, full);
    for _ in 0..30 {
        balloon.step(FRAME);
    }
    let free = balloon.pressure();
    let mut plate = 0.18;
    while plate > 0.1 {
        plate -= 0.1 * FRAME;
        balloon.plate = Some(plate);
        balloon.step(FRAME);
    }
    for _ in 0..30 {
        balloon.step(FRAME);
    }
    assert!(balloon.pressure() > 1.1 * free, "no more than {free} Pa");
    // The border of the flat part is as wide as a triangle, so the area is not exact.
    let part = balloon.plate_force() / (balloon.pressure() * balloon.plate_area());
    assert!((0.95..1.25).contains(&part), "{part}");
}

#[test]
fn a_full_balloon_that_is_pressed_and_pulled_stays_calm() {
    let mut balloon = ball(0.12, 3);
    balloon.floor = Some(0.0);
    let full = 11.0 * balloon.volume();
    pump(&mut balloon, full);
    balloon.grab(20, 0.02);
    let mut fastest = 0.0_f32;
    for i in 0..150 {
        balloon.plate = Some((0.25 - 0.004 * i as f32).max(0.08));
        balloon.move_hand([0.35 * (0.4 * i as f32).sin(), 0.25, 0.3]);
        if i == 100 {
            balloon.release();
        }
        balloon.step(FRAME);
        let speed = |v: &[f32; 3]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
        fastest = balloon.velocities.iter().map(speed).fold(fastest, f32::max);
    }
    assert!(fastest < 60.0, "{fastest} m/s");
    let slow = balloon
        .velocities
        .iter()
        .all(|v| v.iter().all(|x| x.abs() < 3.0));
    assert!(slow && (1e3..8e3).contains(&balloon.pressure()));
}

#[test]
fn a_small_balloon_blows_up_a_large_one() {
    let ball = |r: f32| 4.0 / 3.0 * PI * r.powi(3);
    let start = |s: [f32; 2]| Pair {
        rubber: Rubber::default(),
        radius: RADIUS,
        volumes: s.map(|s| ball(s * RADIUS)),
    };
    let after = |mut pair: Pair| {
        let all: f32 = pair.volumes.iter().sum();
        for _ in 0..1200 {
            pair.flow(1e-6, FRAME);
        }
        let [a, b] = pair.pressures();
        assert!((a - b).abs() < 5.0, "{a} and {b} Pa");
        assert!((pair.volumes.iter().sum::<f32>() / all - 1.0).abs() < 1e-3);
        pair.stretches()
    };
    let [small, large] = after(start([1.6, 1.9]));
    assert!(small < 1.38 && large > 2.0, "{small} and {large}");
    // Before the maximum, both become equal.
    let [a, b] = after(start([1.05, 1.25]));
    assert!((a - b).abs() < 0.01, "{a} and {b}");
}
