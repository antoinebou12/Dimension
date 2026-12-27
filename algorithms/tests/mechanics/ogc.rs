use algorithms::mechanics::ogc::{Method, SHARE, Shape, Threads, closest, push};
use algorithms::mechanics::vbd::Vec2;
use algorithms::more_statistic::random::Pcg32;
use std::f64::consts::TAU;

const FRAME: f64 = 1.0 / 60.0;
const SAFE: Method = Method {
    rounds: 12,
    circles: true,
};

fn line(from: Vec2, to: Vec2, count: usize) -> Vec<Vec2> {
    let at = |i: usize| {
        let t = i as f64 / (count - 1) as f64;
        [
            from[0] + t * (to[0] - from[0]),
            from[1] + t * (to[1] - from[1]),
        ]
    };
    (0..count).map(at).collect()
}

fn ring(center: Vec2, radius: f64, count: usize) -> Vec<Vec2> {
    let at = |i: usize| (TAU * i as f64 / count as f64).sin_cos();
    (0..count)
        .map(at)
        .map(|(s, c)| [center[0] + radius * c, center[1] + radius * s])
        .collect()
}

/// A box without a lid, three threads and a ring above its floor.
fn scene() -> Threads {
    let mut scene = Threads::new(0.03);
    scene.add(
        &[[-1.0, 1.0], [-1.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        Shape::Wall,
    );
    for k in 1..4 {
        let y = 0.2 * f64::from(k);
        scene.add(&line([-0.7, y], [0.7, y + 0.03], 16), Shape::Thread);
    }
    scene.add(&ring([0.0, 1.0], 0.15, 12), Shape::Ring);
    scene
}

#[test]
fn the_push_has_no_jumps() {
    let (radius, stiffness, d) = (0.2, 300.0, 1e-7);
    for distance in [0.01, 0.05, 0.1, 0.15, 0.2, 0.3] {
        let [_, slope, curvature] = push(distance, radius, stiffness);
        let [near, far] = [distance - d, distance + d].map(|x| push(x, radius, stiffness));
        assert!(((far[0] - near[0]) / (2.0 * d) - slope).abs() < 1e-3 * (1.0 + slope.abs()));
        if distance != radius {
            assert!(((far[1] - near[1]) / (2.0 * d) - curvature).abs() < 1e-3 * (1.0 + curvature));
        }
    }
}

#[test]
fn the_closest_place_is_on_the_edge() {
    let near = closest([1.0, 2.0], [0.0, 0.0], [4.0, 0.0]);
    assert_eq!(
        (near.distance, near.along, near.normal),
        (2.0, 0.25, [0.0, 1.0])
    );
    let end = closest([-3.0, 4.0], [0.0, 0.0], [4.0, 0.0]);
    assert_eq!((end.distance, end.along), (5.0, 0.0));
    assert_eq!(closest([1.0, 0.0], [1.0, 0.0], [1.0, 0.0]).distance, 0.0);
}

#[test]
fn threads_never_cross_however_wild_they_fly() {
    let mut random = Pcg32::new(8);
    for speed in [1.0, 30.0, 1000.0, 1e6] {
        let mut scene = scene();
        for frame in 0..40 {
            if frame % 10 == 0 {
                for point in 4..scene.points().len() {
                    scene.throw(point, [0, 1].map(|_| (random.unit() - 0.5) * speed));
                }
            }
            scene.step(FRAME, SAFE);
            assert_eq!(scene.crossings(), 0, "speed {speed}, picture {frame}");
            assert!(scene.smallest_gap() > 0.0);
            assert!(scene.points().iter().flatten().all(|x| x.is_finite()));
        }
    }
}

#[test]
fn a_hand_cannot_pull_a_thread_through_the_floor() {
    let mut scene = scene();
    for frame in 0..60 {
        // Fast circles that lead far through walls and other threads.
        let (sin, cos) = (0.4 * f64::from(frame)).sin_cos();
        scene.pull(Some((30, [3.0 * cos, 3.0 * sin])));
        scene.step(FRAME, SAFE);
        assert_eq!(scene.crossings(), 0, "picture {frame}");
    }
}

#[test]
fn without_circles_fast_threads_cross() {
    let mut scene = scene();
    for point in 4..20 {
        scene.throw(point, [0.0, 60.0]);
    }
    for _ in 0..30 {
        scene.step(
            FRAME,
            Method {
                circles: false,
                ..SAFE
            },
        );
    }
    assert!(scene.crossings() > 0);
}

#[test]
fn two_circles_together_are_smaller_than_the_gap() {
    let scene = scene();
    for &[a, b] in scene.edges() {
        for (p, &at) in scene
            .points()
            .iter()
            .enumerate()
            .filter(|&(p, _)| p != a && p != b)
        {
            if [p, a, b].iter().all(|&i| scene.is_fixed(i)) {
                continue;
            }
            let gap = closest(at, scene.points()[a], scene.points()[b]).distance;
            let circles = scene.circles();
            let most = circles[p] + circles[a].max(circles[b]);
            assert!(
                most <= 2.0 * SHARE * gap + 1e-12,
                "{most} for a gap of {gap}"
            );
        }
    }
}

#[test]
fn everything_comes_to_rest_on_the_floor() {
    let mut scene = scene();
    for _ in 0..240 {
        scene.step(FRAME, SAFE);
    }
    let before = scene.points().to_vec();
    scene.step(FRAME, SAFE);
    let moved = before
        .iter()
        .zip(scene.points())
        .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]));
    let fastest = moved.fold(0.0, f64::max) / FRAME;
    assert!(fastest < 0.3, "still {fastest} m/s");
    // The zones may be pressed, but not flat.
    let gap = scene.smallest_gap();
    assert!(gap > 0.3 * scene.radius(), "gap {gap}");
}

#[test]
fn one_limit_for_all_stops_everybody() {
    let scene = scene();
    let mut moves = vec![[0.0, 0.0]; scene.points().len()];
    // The lowest thread falls to the floor, and the ring flies away.
    moves[4..20].fill([0.0, -0.4]);
    moves[52..].fill([0.0, 0.02]);
    let all = scene.shares(&moves, true);
    assert!(all.iter().all(|&s| (s - all[0]).abs() < 1e-15) && all[0] < 0.6);
    let own = scene.shares(&moves, false);
    assert!(own[4] < 0.6);
    assert_eq!(own[60], 1.0);
}
