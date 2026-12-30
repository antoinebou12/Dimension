use algorithms::simulation::sand_map::{DENSITY, Rake, Roller, SandMap, Shape, bearing};
use std::f64::consts::PI;

const DEPTH: f64 = 0.04;

fn sand() -> SandMap {
    SandMap::new(120, 90, 0.004, DEPTH)
}

#[test]
fn sand_is_kept_and_no_slope_stays_too_steep() {
    let mut sand = sand();
    let before = sand.volume();
    sand.pour([0.1, 0.1], 0.02, 2e-4);
    let rake = Rake {
        tip: 0.006,
        height: 0.02,
        count: 5,
        gap: 0.03,
    };
    sand.rake([0.05, 0.2], [0.4, 0.25], &rake);
    let mut wheel = Roller::wheel([0.1, 0.09, 0.1], 0.04, 0.03, 0.4);
    for _ in 0..400 {
        wheel.drive([0.4, 0.3], 0.3, 1.0 / 480.0);
        wheel.step(&mut sand, 1.0 / 480.0);
        sand.slide();
    }
    sand.release();
    for angle in [32.0, 20.0] {
        sand.set_angle(angle);
        assert!(sand.settle(20_000) < 20_000);
        assert!(sand.steepest() <= angle + 2.0, "{}", sand.steepest());
        assert!((sand.volume() / (before + 2e-4) - 1.0).abs() < 1e-12);
    }
    assert!(sand.heights().iter().all(|&h| h >= 0.0));
}

#[test]
fn a_heap_is_a_cone_with_the_angle_of_rest() {
    for volume in [1e-4_f64, 4e-4] {
        let mut sand = SandMap::new(120, 90, 0.004, 0.0);
        for _ in 0..100 {
            sand.pour([0.24, 0.18], 0.012, volume / 100.0);
            sand.settle(20);
        }
        sand.settle(20_000);
        let height = sand.heights().iter().fold(0.0, |a: f64, &b| a.max(b));
        let slope = 32_f64.to_radians().tan();
        let cone = (3.0 * volume * slope * slope / PI).cbrt();
        assert!((height / cone - 1.0).abs() < 0.08, "{height} and {cone}");
    }
}

#[test]
fn sand_carries_like_a_liquid_that_is_many_times_as_heavy() {
    let radius = 0.03_f64;
    for angle in [25.0, 35.0] {
        for deep in [0.008_f64, 0.016] {
            let mut sand = sand();
            sand.set_angle(angle);
            let at = [0.24, DEPTH + radius - deep, 0.18];
            let [x, up, z] = sand.press(&Shape::Ball { radius }, at);
            let below = PI * deep * deep * (3.0 * radius - deep) / 3.0;
            let expected = bearing(angle) * DENSITY * 9.81 * below;
            assert!((up / expected - 1.0).abs() < 0.05, "{up} and {expected}");
            assert!(x.abs() < 0.03 * up && z.abs() < 0.03 * up);
        }
    }
}

#[test]
fn a_ball_leaves_a_track_with_banks_and_comes_to_rest() {
    let mut depths = Vec::new();
    for density in [600.0, 7850.0] {
        let mut sand = sand();
        let mut ball = Roller::ball([0.06, DEPTH + 0.026, 0.18], 0.025, density);
        ball.velocity[0] = 0.8;
        ball.spin[2] = -0.8 / 0.025;
        let all = |ball: &Roller| ball.energy() + ball.mass * 9.81 * ball.place[1];
        for _ in 0..1500 {
            let before = all(&ball);
            ball.step(&mut sand, 1.0 / 480.0);
            sand.slide();
            assert!(all(&ball) <= before + 1e-9 + 1e-4 * before);
        }
        sand.release();
        sand.settle(5000);
        assert!(ball.place[0] > 0.2 && ball.energy() < 1e-6);
        let across = |j: usize| sand.heights()[j * 120 + 45];
        let bank = (30..60).map(across).fold(0.0, f64::max);
        assert!(bank > DEPTH + 0.001, "{bank}");
        depths.push(DEPTH - across(45));
    }
    assert!(
        depths[0] > 0.0005 && depths[1] > 1.4 * depths[0],
        "{depths:?}"
    );
}
