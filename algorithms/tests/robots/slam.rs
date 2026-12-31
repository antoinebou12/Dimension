use algorithms::robots::slam::graph::{Graph, Link};
use algorithms::robots::slam::map::walk;
use algorithms::robots::slam::matching::{align, marks};
use algorithms::robots::slam::practice::{Laser, World, feel, steer};
use algorithms::robots::slam::{Method, Pose2, Settings, Slam};
use algorithms::statistic::Pcg32;
use std::f64::consts::{FRAC_PI_2, TAU};

/// A corridor around a block of rooms, with some furniture.
fn building() -> World {
    let mut world = World::default();
    world.add_box([0.0, 0.0], [14.0, 10.0]);
    world.add_box([2.5, 2.5], [11.5, 7.5]);
    world.add_box([5.0, 0.0], [5.6, 0.7]);
    world.add_box([13.2, 4.0], [14.0, 5.2]);
    world.add_box([7.6, 9.4], [9.0, 10.0]);
    world.add_box([0.0, 5.8], [0.5, 6.6]);
    world
}

const ROUTE: [[f64; 2]; 4] = [[12.6, 1.25], [12.75, 8.75], [1.25, 8.75], [1.25, 1.25]];

struct Lap {
    slam: Slam,
    truth: Pose2,
    wheels: Pose2,
    /// The largest error of the guess after the first scan.
    worst: f64,
    loops: usize,
}

/// Drives around the block, and compares the guess with the truth.
fn drive(settings: Settings, laser: Laser, laps: usize, seed: u64) -> Lap {
    let world = building();
    let mut random = Pcg32::new(seed);
    let truth = Pose2::new(1.25, 1.25, 0.0);
    let mut lap = Lap {
        slam: Slam::new(settings, truth),
        truth,
        wheels: truth,
        worst: 0.0,
        loops: 0,
    };
    lap.slam
        .step(Pose2::default(), &laser.scan(&world, &truth, &mut random));
    for goal in std::iter::repeat_n(ROUTE, laps).flatten() {
        while (lap.truth.x - goal[0]).hypot(lap.truth.y - goal[1]) > 0.2 {
            let [ahead, turn] = steer(&lap.truth, goal);
            let motion = Pose2::new(0.1 * ahead, 0.0, 0.12 * turn);
            lap.truth = lap.truth.then(&motion);
            let felt = feel(&motion, 0.06, &mut random);
            lap.wheels = lap.wheels.then(&felt);
            let beams = laser.scan(&world, &lap.truth, &mut random);
            let progress = lap.slam.step(felt, &beams);
            lap.loops += usize::from(progress.recognized.is_some());
            lap.worst = lap.worst.max(lap.truth.to(&lap.slam.pose()).length());
        }
    }
    lap
}

#[test]
fn a_robot_finds_its_way_where_its_wheels_get_lost() {
    for seed in 1..=4 {
        let lap = drive(Settings::default(), Laser::default(), 2, seed);
        let lost = lap.truth.to(&lap.wheels).length();
        assert!(lost > 1.0, "the wheels are too good for a test: {lost}");
        assert!(lap.worst < 0.25, "seed {seed}: off by {}", lap.worst);
        let without = Settings {
            method: Method::Matching,
            ..Settings::default()
        };
        let without = drive(without, Laser::default(), 2, seed);
        let drift = without.truth.to(&without.slam.pose()).length();
        assert!(
            drift < 0.1 * lost && drift > 0.1,
            "matching drifts by {drift}"
        );

        let end = lap.truth.to(&lap.slam.pose());
        assert!(end.length() < 0.06 && end.angle.abs() < 0.02, "{end:?}");
        assert!(lap.loops > 0);

        // The map shows the walls, and not the space between them.
        let map = lap.slam.map();
        for wall in [[7.0, 2.5], [2.5, 5.0], [11.5, 6.0], [6.0, 7.5]] {
            let near = [-1, 0, 1].map(|k| 0.1 * f64::from(k));
            let around = near
                .iter()
                .flat_map(|x| near.map(|y| [wall[0] + x, wall[1] + y]));
            let best = around.map(|place| map.chance(place)).fold(0.0, f64::max);
            assert!(best > 0.9, "no wall at {wall:?}: {best}");
        }
        for free in [[8.0, 1.3], [12.7, 6.5], [6.0, 8.6], [1.3, 4.0]] {
            assert!(map.chance(free) < 0.1, "{free:?}");
        }
        assert_eq!(
            map.chance([7.0, 5.0]),
            0.5,
            "no beam gets inside of the block"
        );
    }
}

#[test]
fn known_ground_needs_no_new_key_frames() {
    let frames = |laps| {
        let lap = drive(Settings::default(), Laser::default(), laps, 9);
        lap.slam.graph().poses.len()
    };
    let (two, five) = (frames(2), frames(5));
    assert!(five < two + two / 3, "{two} {five}");
}

/// A camera that measures distances looks ahead only, and still helps.
#[test]
fn a_narrow_view_is_enough() {
    let camera = Laser {
        beams: 160,
        view: 100_f64.to_radians(),
        range: 6.0,
        noise: 0.02,
    };
    let lap = drive(Settings::default(), camera, 1, 3);
    let lost = lap.truth.to(&lap.wheels).length();
    let off = lap.truth.to(&lap.slam.pose()).length();
    assert!(off < 0.4 * lost, "{off} {lost}");
}

#[test]
fn a_scan_slides_back_onto_its_walls() {
    let (world, laser, mut random) = (building(), Laser::default(), Pcg32::new(5));
    let pose = Pose2::new(1.4, 1.3, 0.3);
    let walls = marks(&laser.scan(&world, &pose, &mut random));
    for k in 0..12 {
        let angle = f64::from(k) * TAU / 12.0;
        let moved = Pose2::new(0.2 * angle.cos(), 0.2 * angle.sin(), 0.1 * angle.sin());
        let scan = marks(&laser.scan(&world, &pose.then(&moved), &mut random));
        let fit = align(&scan, &walls, Pose2::default(), None, 0.5, laser.noise);
        let off = moved.to(&fit.expect("there are walls").pose);
        assert!(off.length() < 0.02 && off.angle.abs() < 0.01, "{off:?}");
    }
}

/// Between two endless walls, only the direction across is known.
#[test]
fn a_corridor_leaves_one_direction_open() {
    let world = World {
        walls: vec![[[-50.0, 1.0], [50.0, 1.0]], [[-50.0, -1.0], [50.0, -1.0]]],
    };
    let mut random = Pcg32::new(2);
    let mut scan = || marks(&Laser::default().scan(&world, &Pose2::default(), &mut random));
    let (walls, scan) = (scan(), scan());
    let fit = align(&scan, &walls, Pose2::default(), None, 0.5, 0.02).expect("there are walls");
    let [[along, ..], [_, across, _], _] = fit.weight;
    assert!(along < 0.02 * across, "{along} {across}");
}

/// A square whose last corner is off. All sides are equally sure, so they share the error.
#[test]
fn a_closed_loop_shares_its_error() {
    let side = Pose2::new(2.0, 0.0, FRAC_PI_2);
    let wrong = Pose2::new(2.0, 0.0, FRAC_PI_2 + 0.04);
    let link = |from, to, motion| Link {
        from,
        to,
        motion,
        weight: [[100.0, 0.0, 0.0], [0.0, 100.0, 0.0], [0.0, 0.0, 100.0]],
        closes: to < from,
    };
    let mut graph = Graph {
        poses: (0..3).fold(vec![Pose2::default()], |mut poses, _| {
            poses.push(poses[poses.len() - 1].then(&wrong));
            poses
        }),
        links: vec![
            link(0, 1, wrong),
            link(1, 2, wrong),
            link(2, 3, wrong),
            link(3, 0, wrong),
        ],
    };
    let before = graph.total_tension();
    graph.relax(20);
    assert!(graph.total_tension() < 0.5 * before);
    // By symmetry, the best answer is an exact square: each corner gives back its 0.04.
    for k in 0..4 {
        let is = graph.poses[k].to(&graph.poses[(k + 1) % 4]);
        assert!((is.angle - side.angle).abs() < 1e-6, "{is:?}");
        assert!((is.length() - 2.0).abs() < 0.05, "{is:?}");
    }
    // Nothing is left to win: a small push in any direction makes it worse.
    let best = graph.total_tension();
    for place in 1..4 {
        for push in [[1e-3, 0.0, 0.0], [0.0, 1e-3, 0.0], [0.0, 0.0, 1e-3]] {
            for sign in [-1.0, 1.0] {
                let mut other = graph.clone();
                let [x, y, angle] = push.map(|v| sign * v);
                other.poses[place] = other.poses[place].then(&Pose2::new(x, y, angle));
                assert!(other.total_tension() > best);
            }
        }
    }
}

#[test]
fn a_beam_visits_each_cell_on_its_way() {
    let mut random = Pcg32::new(7);
    for _ in 0..300 {
        let mut any = || 20.0 * random.unit() - 10.0;
        let (from, to) = ([any(), any()], [any(), any()]);
        let mut cells = Vec::new();
        walk(from, to, |cell| cells.push(cell));
        cells.push(to.map(|v| v.floor() as i64));
        assert_eq!(cells[0], from.map(|v| v.floor() as i64));
        for pair in cells.windows(2) {
            let step = (pair[1][0] - pair[0][0]).abs() + (pair[1][1] - pair[0][1]).abs();
            assert_eq!(step, 1);
        }
        for k in 0..=1000 {
            let t = f64::from(k) / 1000.0;
            let on = [0, 1].map(|i| (from[i] + t * (to[i] - from[i])).floor() as i64);
            assert!(cells.contains(&on));
        }
    }
}
