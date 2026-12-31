use algorithms::simulation::mud::{GRAVITY, Mud};
use algorithms::simulation::mud_map::{Boot, MudMap};
use algorithms::simulation::sand_map::{Rake, Roller};

const STEP: f64 = 1.0 / 240.0;

fn tray(water: f64) -> MudMap {
    MudMap::new([100, 80], 0.004, 0.05, Mud::with_water(water))
}

#[test]
fn no_mud_gets_lost() {
    for water in [0.0, 0.2, 0.6, 0.75] {
        let mut map = tray(water);
        map.set_rim(0.07);
        map.pour([0.1, 0.1], 0.03, 2e-4);
        let before = map.volume();
        let rake = Rake {
            tip: 0.006,
            height: 0.03,
            count: 3,
            gap: 0.03,
        };
        map.rake([0.05, 0.2], [0.3, 0.22], &rake);
        map.set_tilt(0.3);
        let mut ball = Roller::ball([0.2, 0.1, 0.16], 0.02, 7850.0);
        for _ in 0..300 {
            map.roll(&mut ball, STEP);
            map.flow(STEP);
        }
        let after = map.volume() + map.spilled();
        assert!((after / before - 1.0).abs() < 1e-12, "{water}");
        assert!(map.heights().iter().all(|h| h.is_finite() && *h >= 0.0));
    }
}

#[test]
fn a_tilted_layer_flows_as_the_formula_says_or_stays() {
    let mud = Mud {
        viscosity: 40.0,
        ..Mud::with_water(0.63)
    };
    let edge = mud.steepest(0.05);
    for (tilt, flows) in [(0.95 * edge, false), (1.8 * edge, true)] {
        let mut map = MudMap::new([200, 3], 0.004, 0.05, mud);
        map.set_tilt(tilt);
        let half = |map: &MudMap| -> f64 {
            let row = &map.heights()[200..400];
            row[..100].iter().sum::<f64>() * 0.004
        };
        let before = half(&map);
        for _ in 0..60 {
            map.flow(STEP);
        }
        // Volume that crossed the middle, for one meter of width.
        let passed = before - half(&map);
        let expected = mud.layer(0.05, tilt).flux() * 60.0 * STEP;
        if flows {
            assert!(
                (passed / expected - 1.0).abs() < 0.05,
                "{passed} {expected}"
            );
        } else {
            assert_eq!(passed, 0.0);
        }
    }
}

#[test]
fn heaps_are_as_steep_as_their_kind_allows() {
    let slope = |water: f64| {
        let mut map = MudMap::new([100, 100], 0.004, 0.0, Mud::with_water(water));
        for _ in 0..200 {
            map.pour([0.2, 0.2], 0.02, 2e-6);
            for _ in 0..5 {
                map.flow(STEP);
            }
        }
        for _ in 0..2000 {
            map.flow(STEP);
        }
        let row = &map.heights()[5000..5100];
        let top = row.iter().fold(0.0, |a: f64, &b| a.max(b));
        let wide = row.iter().filter(|h| **h > 0.05 * top).count() as f64 * 0.004;
        (2.0 * top / wide).atan().to_degrees()
    };
    let [sand, stiff, soup] = [0.0, 0.5, 0.72].map(slope);
    assert!((30.0..37.0).contains(&sand), "{sand}");
    assert!(stiff > sand + 5.0, "{stiff}");
    assert!(soup < 12.0, "{soup}");
}

#[test]
fn a_ball_stays_on_top_or_sinks_or_swims() {
    let rest = |water: f64, density: f64| {
        let mut map = tray(water);
        let radius = 0.02;
        let mut ball = Roller::ball([0.2, 0.05 + radius + 0.001, 0.16], radius, density);
        for _ in 0..1500 {
            map.roll(&mut ball, STEP);
            map.flow(STEP);
        }
        0.05 + radius - ball.place[1]
    };
    let [sand, stiff, soup] = [0.0, 0.5, 0.75].map(|water| rest(water, 7850.0));
    assert!(sand > 0.002 && sand < 0.012, "{sand}");
    assert!(stiff < 0.012, "{stiff}");
    assert!(soup > 0.045, "it lies on the floor: {soup}");
    // Wood swims so deep that the mud below it weighs as much as the ball.
    let deep = rest(0.8, 600.0);
    let below = deep * deep * (3.0 * 0.02 - deep) / (4.0 * 0.02_f64.powi(3));
    let expected = 600.0 / Mud::with_water(0.8).density;
    assert!((below - expected).abs() < 0.12, "{below} and {expected}");
}

#[test]
fn a_boot_goes_in_easily_and_does_not_come_out() {
    // The largest pull that does not free the boot, compared to the weight that pushed it in.
    let pull = |water: f64| {
        let mut map = tray(water);
        let mut boot = Boot::new([0.2, 0.052, 0.16], 0.0, 0.2, 0.08, 2.0);
        for _ in 0..1200 {
            map.tread(&mut boot, 0.0, STEP);
            map.flow(STEP);
        }
        let (depth, weight) = (boot.depth(), boot.mass * GRAVITY);
        let mut lift = 0.0;
        while boot.touches() && lift < 400.0 {
            lift += 0.05;
            map.tread(&mut boot, lift, STEP);
            map.flow(STEP);
        }
        (depth, lift / weight)
    };
    let (_, sand) = pull(0.0);
    let (deep, mud) = pull(0.6);
    let (_, soup) = pull(0.8);
    assert!(sand < 1.3, "sand lets go: {sand}");
    assert!(deep > 0.002 && mud > 2.0, "mud holds: {mud}, {deep} deep");
    assert!(soup < mud, "{soup}");
}

#[test]
fn a_wheel_gets_stuck_in_soft_mud() {
    let way = |water: f64| {
        let mut map = tray(water);
        let mut wheel = Roller::wheel([0.06, 0.09, 0.16], 0.036, 0.026, 0.3);
        let mut slip = 0.0;
        for _ in 0..480 {
            slip = map.drive(&mut wheel, [0.34, 0.16], 0.15, STEP);
            map.flow(STEP);
        }
        (wheel.place[0] - 0.06, slip)
    };
    let ((stiff, _), (soft, spins)) = (way(0.5), way(0.66));
    assert!(stiff > 0.2, "{stiff}");
    assert!(
        soft < 0.5 * stiff && spins > 0.5,
        "{soft} with slip {spins}"
    );
}
