use std::f64::consts::{PI, TAU};

use algorithms::mechanics::ogc::{Method, SHARE};
use algorithms::mechanics::ogc_3d::{Sheets, Vec3, closest_on_triangle, crossing};
use algorithms::statistic::random::Pcg32;

const FRAME: f64 = 1.0 / 60.0;
const SAFE: Method = Method {
    rounds: 10,
    circles: true,
};

fn distance(a: Vec3, b: Vec3) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// A square sheet with `count × count` points, `spacing` meters apart.
fn sheet(count: usize, spacing: f64, height: f64) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let at = |i: usize| (i as f64 - 0.5 * (count - 1) as f64) * spacing;
    let points = (0..count * count)
        .map(|i| [at(i % count), height, at(i / count)])
        .collect();
    let mut triangles = Vec::new();
    for j in 0..count - 1 {
        for i in 0..count - 1 {
            let k = j * count + i;
            triangles.push([k, k + count, k + 1]);
            triangles.push([k + 1, k + count, k + count + 1]);
        }
    }
    (points, triangles)
}

/// A ball with its middle at the origin.
fn ball(radius: f64, rings: usize, sectors: usize) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let mut points = vec![[0.0, radius, 0.0]];
    for ring in 1..rings {
        for sector in 0..sectors {
            let (a, b) = (
                PI * ring as f64 / rings as f64,
                TAU * sector as f64 / sectors as f64,
            );
            points.push([
                radius * a.sin() * b.cos(),
                radius * a.cos(),
                radius * a.sin() * b.sin(),
            ]);
        }
    }
    points.push([0.0, -radius, 0.0]);
    let at = |ring: usize, sector: usize| 1 + (ring - 1) * sectors + sector % sectors;
    let last = points.len() - 1;
    let mut triangles = Vec::new();
    for s in 0..sectors {
        triangles.push([0, at(1, s + 1), at(1, s)]);
        triangles.push([last, at(rings - 1, s), at(rings - 1, s + 1)]);
        for ring in 1..rings - 1 {
            triangles.push([at(ring, s), at(ring, s + 1), at(ring + 1, s)]);
            triangles.push([at(ring, s + 1), at(ring + 1, s + 1), at(ring + 1, s)]);
        }
    }
    (points, triangles)
}

/// Two sheets above a ball.
fn scene() -> (Sheets, usize) {
    let mut scene = Sheets::new(0.016);
    let (points, triangles) = ball(0.12, 9, 16);
    scene.add(&points, &triangles, true);
    let first = points.len();
    for height in [0.15, 0.2] {
        let (points, triangles) = sheet(11, 0.045, height);
        scene.add(&points, &triangles, false);
    }
    (scene, first)
}

fn wild(scene: &mut Sheets, first: usize, speed: f64, random: &mut Pcg32) {
    for point in first..scene.points().len() {
        scene.throw(point, [0; 3].map(|_| (random.unit() - 0.5) * speed));
    }
}

#[test]
fn sheets_never_cross_however_wild_they_fly() {
    let mut random = Pcg32::new(5);
    for speed in [3.0, 100.0, 1e5] {
        let (mut scene, first) = scene();
        for frame in 0..40 {
            if frame % 8 == 0 {
                wild(&mut scene, first, speed, &mut random);
            }
            scene.step(FRAME, SAFE);
            assert!(
                scene.crossings().is_empty(),
                "speed {speed}, picture {frame}"
            );
            assert!(scene.points().iter().flatten().all(|x| x.is_finite()));
        }
    }
}

#[test]
fn without_balls_they_cross() {
    let (mut scene, first) = scene();
    let mut random = Pcg32::new(5);
    let push = Method {
        circles: false,
        ..SAFE
    };
    for _ in 0..5 {
        wild(&mut scene, first, 60.0, &mut random);
        scene.step(FRAME, push);
    }
    assert!(!scene.crossings().is_empty());
}

#[test]
fn a_ball_is_smaller_than_half_of_each_distance() {
    let (mut scene, _) = scene();
    (0..30).for_each(|_| scene.step(FRAME, SAFE));
    scene.check();
    let points = scene.points();
    for corners in scene.triangles() {
        for (p, &at) in points
            .iter()
            .enumerate()
            .filter(|(p, _)| !corners.contains(p))
        {
            let triangle = corners.map(|c| points[c]);
            let shares = closest_on_triangle(at, triangle);
            let place = [0, 1, 2].map(|k| (0..3).map(|c| shares[c] * triangle[c][k]).sum());
            let gap = distance(at, place);
            let balls = scene.balls();
            let most = balls[p] + corners.map(|c| balls[c]).into_iter().fold(0.0, f64::max);
            assert!(most <= 2.0 * SHARE * gap + 1e-12 || p < 130 && corners[0] < 130);
        }
    }
}

#[test]
fn both_sheets_come_to_rest_on_the_ball() {
    let (mut scene, first) = scene();
    (0..300).for_each(|_| scene.step(FRAME, SAFE));
    let before = scene.points().to_vec();
    scene.step(FRAME, SAFE);
    let moved = before
        .iter()
        .zip(scene.points())
        .map(|(a, b)| distance(*a, *b));
    let fastest = moved.fold(0.0, f64::max) / FRAME;
    assert!(fastest < 0.1, "still {fastest} m/s");
    let top = |sheet: usize| scene.points()[first + 121 * sheet + 60];
    assert!(
        top(0)[1] > 0.12 && top(1)[1] > top(0)[1] + 0.005,
        "{:?} {:?}",
        top(0),
        top(1)
    );
    assert!(scene.smallest_gap() > 0.003, "{}", scene.smallest_gap());
}

#[test]
fn the_counter_sees_a_line_that_goes_through_a_triangle() {
    let mut random = Pcg32::new(1);
    for _ in 0..2000 {
        let mut place = || [0; 3].map(|_| random.unit());
        let triangle = [place(), place(), place()];
        let line = [place(), place()];
        // The same question answered another way: does a place on the line touch the triangle?
        let nearest = (0..=4000)
            .map(|i| {
                let t = f64::from(i) / 4000.0;
                let p = [0, 1, 2].map(|k| line[0][k] + t * (line[1][k] - line[0][k]));
                let shares = closest_on_triangle(p, triangle);
                distance(
                    p,
                    [0, 1, 2].map(|k| (0..3).map(|c| shares[c] * triangle[c][k]).sum()),
                )
            })
            .fold(f64::INFINITY, f64::min);
        if crossing(line, triangle).is_some() {
            assert!(nearest < 1e-3, "{nearest}");
        } else {
            assert!(nearest > 0.0);
        }
    }
}

#[test]
fn temporary_times() {
    let (mut scene, _) = scene();
    for part in 0..5 {
        let (mut checks, mut count, mut cross) = (0, 0, 0.0);
        let clock = std::time::Instant::now();
        for _ in 0..30 {
            scene.step(FRAME, SAFE);
            checks += scene.checks();
            let c = std::time::Instant::now();
            count += scene.crossings().len();
            cross += c.elapsed().as_secs_f64();
        }
        let all = clock.elapsed().as_secs_f64();
        let c = std::time::Instant::now();
        (0..10).for_each(|_| scene.check());
        let check = c.elapsed().as_secs_f64() / 10.0;
        println!(
            "part {part}: step {:.2} ms, checks {:.1}, one check {:.2} ms, crossings {:.2} ms, {count}, pairs {}",
            1e3 * (all - cross) / 30.0,
            checks as f64 / 30.0,
            1e3 * check,
            1e3 * cross / 30.0,
            scene.pairs()
        );
    }
}
