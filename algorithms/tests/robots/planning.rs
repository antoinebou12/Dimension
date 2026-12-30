use algorithms::robots::planning::{Arm, Obstacle, Planner, Rule, World, length};
use algorithms::statistic::Pcg32;
use std::f64::consts::{FRAC_PI_2, PI};

/// Many points on the piece, against a formula.
#[test]
fn distances_agree_with_trying_many_points() {
    let mut random = Pcg32::new(1);
    let mut any = |size: f64| size * (2.0 * random.unit() - 1.0);
    for i in 0..400 {
        let (a, b, middle) = (
            [any(3.0), any(3.0)],
            [any(3.0), any(3.0)],
            [any(1.0), any(1.0)],
        );
        let size = [0.2 + any(0.1), 0.5 + any(0.4)];
        let obstacle = if i % 2 == 0 {
            Obstacle::Circle {
                center: middle,
                radius: size[1],
            }
        } else {
            Obstacle::Box {
                low: [middle[0] - size[0], middle[1] - size[1]],
                high: [middle[0] + size[0], middle[1] + size[1]],
            }
        };
        let tried = (0..=2000).map(|k| {
            let t = f64::from(k) / 2000.0;
            let [x, y] = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            match obstacle {
                Obstacle::Circle { center, radius } => {
                    ((x - center[0]).hypot(y - center[1]) - radius).max(0.0)
                }
                Obstacle::Box { low, high } => {
                    let dx = (low[0] - x).max(x - high[0]).max(0.0);
                    dx.hypot((low[1] - y).max(y - high[1]).max(0.0))
                }
            }
        });
        let tried = tried.fold(f64::INFINITY, f64::min);
        let found = obstacle.distance(a, b);
        assert!(
            found <= tried + 1e-12 && found > tried - 3e-3,
            "{found} {tried}"
        );
    }
}

fn two_bones() -> World<2> {
    World {
        arm: Arm {
            lengths: [1.0, 0.8],
            radius: 0.06,
            limits: [[-PI, PI], [-2.7, 2.7]],
        },
        obstacles: vec![
            Obstacle::Circle {
                center: [1.1, 0.95],
                radius: 0.25,
            },
            Obstacle::Box {
                low: [0.7, -0.7],
                high: [1.6, -0.5],
            },
            Obstacle::Circle {
                center: [-0.9, 0.7],
                radius: 0.2,
            },
        ],
        rule: Rule::Free,
    }
}

/// Walks over the path in tiny steps and looks at each pose.
fn check<const N: usize>(world: &World<N>, path: &[[f64; N]], tolerance: f64) {
    for i in 0..=5000 {
        let pose = world.along(path, f64::from(i) / 5000.0);
        assert!(world.clearance(&pose).0 > 0.0);
        assert!(world.error(&pose).0.abs() < tolerance);
    }
}

#[test]
fn an_arm_finds_its_way_and_shortcuts_make_it_shorter() {
    let world = two_bones();
    let (start, goal) = ([1.5, 0.3], [-0.1, 0.2]);
    assert!(world.clearance(&start).0 > 0.0 && world.clearance(&goal).0 > 0.0);
    assert!(!world.way_is_free(&start, &goal));
    for seed in 0..20 {
        let mut planner = Planner::new(start, goal, 0.15, seed);
        let mut path = (0..5000)
            .find_map(|_| planner.grow(&world))
            .expect("there is a way");
        assert_eq!((path[0], *path.last().unwrap()), (start, goal));
        check(&world, &path, 1e-9);
        let before = length(&path);
        let mut random = Pcg32::new(seed);
        for _ in 0..200 {
            world.shorten(&mut path, 0.15, &mut random);
        }
        assert_eq!((path[0], *path.last().unwrap()), (start, goal));
        check(&world, &path, 1e-9);
        assert!(length(&path) <= before);
        // Each pose in the trees grew from one that was there before.
        for tree in &planner.trees {
            assert!(
                tree.parents
                    .iter()
                    .enumerate()
                    .skip(1)
                    .all(|(i, &parent)| parent < i)
            );
        }
    }
}

#[test]
fn a_free_way_has_no_pose_that_touches() {
    let world = two_bones();
    let mut random = Pcg32::new(4);
    let mut pose = || {
        [
            PI * (2.0 * random.unit() - 1.0),
            2.7 * (2.0 * random.unit() - 1.0),
        ]
    };
    let (mut free, mut blocked) = (0, 0);
    for _ in 0..3000 {
        let (a, b) = (pose(), pose());
        let closest = (0..=400)
            .map(|i| f64::from(i) / 400.0)
            .map(|t| {
                world
                    .clearance(&[a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])])
                    .0
            })
            .fold(f64::INFINITY, f64::min);
        if world.way_is_free(&a, &b) {
            assert!(closest > 0.0);
            free += 1;
        } else {
            // It may be a little too careful, but not more than a few millimeters.
            assert!(closest < 0.01, "{closest}");
            blocked += 1;
        }
    }
    assert!(free > 300 && blocked > 300, "{free} {blocked}");
}

#[test]
fn both_ways_to_reach_a_point() {
    let arm = two_bones().arm;
    let mut random = Pcg32::new(5);
    for _ in 0..200 {
        let point = [
            1.2 * (2.0 * random.unit() - 1.0),
            1.2 * (2.0 * random.unit() - 1.0),
        ];
        let far = point[0].hypot(point[1]);
        for angles in arm.reach(point) {
            let [x, y] = arm.hand(&angles);
            if far > 0.2 {
                assert!((x - point[0]).hypot(y - point[1]) < 1e-9);
            }
            assert!(angles[0].abs() <= PI);
        }
    }
    // Too far away: a straight arm in the right direction.
    assert!(
        arm.reach([0.0, 5.0])
            .iter()
            .all(|[a, b]| (a - FRAC_PI_2).abs() < 1e-9 && b.abs() < 1e-9)
    );
}

fn three_bones(rule: Rule) -> World<3> {
    World {
        arm: Arm {
            lengths: [1.0, 0.8, 0.3],
            radius: 0.05,
            limits: [[-PI, PI], [-2.7, 2.7], [-2.7, 2.7]],
        },
        obstacles: vec![Obstacle::Circle {
            center: [1.3, 0.6],
            radius: 0.2,
        }],
        rule,
    }
}

#[test]
fn the_slope_of_the_rule_is_right() {
    let mut random = Pcg32::new(6);
    for rule in [
        Rule::Direction(0.4),
        Rule::Line {
            normal: [0.6, 0.8],
            offset: 0.3,
        },
    ] {
        let world = three_bones(rule);
        for _ in 0..50 {
            let pose = [0; 3].map(|_| 4.0 * random.unit() - 2.0);
            let (_, slope) = world.error(&pose);
            for i in 0..3 {
                let shifted = |by: f64| {
                    let mut other = pose;
                    other[i] += by;
                    world.error(&other).0
                };
                let expected = (shifted(1e-5) - shifted(-1e-5)) / 2e-5;
                assert!((slope[i] - expected).abs() < 1e-8);
            }
        }
    }
}

#[test]
fn the_rule_holds_all_the_way() {
    let line = Rule::Line {
        normal: [0.0, 1.0],
        offset: 0.25,
    };
    for (rule, start, goal) in [
        (Rule::Direction(0.0), [1.6, -0.9], [-0.7, 1.2]),
        (line, [1.9, -2.2], [-0.4, 0.8]),
    ] {
        let world = three_bones(rule);
        let [start, goal] = [start, goal].map(|[a, b]| world.project([a, b, -a - b]).unwrap());
        assert!(world.clearance(&start).0 > 0.0 && world.clearance(&goal).0 > 0.0);
        for seed in 0..10 {
            let mut planner = Planner::new(start, goal, 0.15, seed);
            let mut path = (0..20_000)
                .find_map(|_| planner.grow(&world))
                .expect("a way");
            let mut random = Pcg32::new(seed);
            for _ in 0..100 {
                world.shorten(&mut path, 0.15, &mut random);
            }
            assert!(path.iter().all(|pose| world.error(pose).0.abs() < 1e-6));
            check(&world, &path, 1e-6);
        }
    }
}

#[test]
fn without_a_way_the_search_goes_on_and_finds_none() {
    let mut world = two_bones();
    // Four walls around the hand.
    let wall = |low, high| Obstacle::Box { low, high };
    world.obstacles = vec![wall([1.2, 0.2], [2.0, 0.3]), wall([1.2, -0.3], [2.0, -0.2])];
    // The angle of the first joint can only change by a little, because the hand is between them.
    world.arm.limits = [[-1.0, 1.0], [-0.1, 0.1]];
    let mut planner = Planner::new([0.0, 0.0], [0.9, 0.0], 0.1, 1);
    assert!((0..2000).all(|_| planner.grow(&world).is_none()));
}

#[test]
fn the_worst_error_is_on_the_way_and_not_at_its_ends() {
    let arm = Arm {
        lengths: [1.0; 2],
        radius: 0.05,
        limits: [[-PI, PI]; 2],
    };
    // The hand should have the height 1 all the time.
    let rule = Rule::Line {
        normal: [0.0, 1.0],
        offset: 1.0,
    };
    let world = World {
        arm,
        obstacles: Vec::new(),
        rule,
    };
    let ends = [[0.0, FRAC_PI_2], [FRAC_PI_2, -FRAC_PI_2]];
    assert!(ends.iter().all(|pose| world.error(pose).0.abs() < 1e-12));
    // `along` pulls each pose back onto the rule.
    assert!(world.worst_error(&ends, 100) < 1e-6);
}
