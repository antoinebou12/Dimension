use algorithms::simulation::impact::{
    Ball, Block, Finger, Phase, RADIUS, Range, Target, WALL, arch, can, slice,
};
use algorithms::simulation::shell::{Material, Shell};

fn ball(speed: f64) -> Ball {
    Ball {
        position: [0.0, 0.06, 0.06],
        velocity: [0.0, 0.0, -speed],
        radius: 0.015,
        mass: 0.03,
    }
}

/// Shoots at a can that stands on the ground, and waits until the hit is over.
fn shoot(material: Material, speed: f64) -> Range {
    let mut range = Range::new(vec![Target::new(can(24, material))]);
    range.shoot(ball(speed));
    while range.first_hit().is_none() || range.is_hit() {
        range.advance(1.0, 500);
    }
    range
}

/// Momentum of the ball and the can together.
fn sum(range: &Range) -> [f64; 3] {
    let ball = range.ball.unwrap();
    let can = range.targets[0].shell.momentum();
    [0, 1, 2].map(|k| can[k] + ball.mass * ball.velocity[k])
}

#[test]
fn a_slow_ball_leaves_no_dent_and_a_faster_one_a_deeper_dent() {
    let slow = shoot(Material::can(WALL), 0.7);
    let mass: f64 = slow.targets[0].shell.masses().iter().sum();
    assert!((0.009..0.014).contains(&mass), "real cans weigh 10 to 14 g");
    assert_eq!(slow.energies().plastic, 0.0);
    assert!(slow.targets[0].dent() < 0.001);
    let mut before = 0.002;
    for speed in [8.0, 14.0, 24.0] {
        let range = shoot(Material::can(WALL), speed);
        let end = range.energies();
        assert!(end.plastic > 0.0 && (0.0..0.3 * end.before).contains(&end.lost()));
        let dent = range.targets[0].dent();
        assert!(dent > before + 0.002, "{dent} m at {speed} m/s");
        before = dent;
    }
}

#[test]
fn hard_rubber_springs_back() {
    let material = Material::hard_rubber(5.0 * WALL);
    let mut range = Range::new(vec![Target::new(can(36, material))]);
    range.shoot(ball(14.0));
    let mut deepest = 0.0f64;
    while range.first_hit().is_none() || range.is_hit() {
        range.advance(1.0, 50);
        deepest = deepest.max(range.targets[0].dent());
    }
    assert_eq!(range.energies().plastic, 0.0);
    assert!(deepest > 0.015, "{deepest}");
    assert!(range.targets[0].dent() < 0.1 * deepest);
}

#[test]
fn energy_only_changes_its_form() {
    // A slice without a floor, so that nothing can take energy away before the ball leaves.
    let mut range = Range::new(vec![Target::new(slice(48, Material::can(0.001)))]);
    range.flat = true;
    range.gravity = 0.0;
    range.shoot(Ball {
        position: [0.004, 0.003, 0.06],
        velocity: [0.0, 0.0, -30.0],
        radius: 0.01,
        mass: 0.004,
    });
    let before = sum(&range);
    let (mut work, mut touched) = (0.0, false);
    while range.first_hit().is_none() || range.is_hit() {
        range.advance(1.0, 20);
        let now = range.energies();
        assert!(now.plastic >= work, "work of the metal never comes back");
        work = now.plastic;
        assert!(now.lost() > -0.03 * now.before, "{now:?}");
        let pushes = range.force != [0.0; 3];
        if pushes && !touched {
            touched = true;
            assert!(now.lost() < 0.03 * now.before, "{now:?}");
        }
    }
    assert!(touched && work > 0.05 * range.energies().before);
    let after = sum(&range);
    for k in 0..3 {
        assert!((before[k] - after[k]).abs() < 1e-9 * 0.12);
    }
}

#[test]
fn a_thin_wall_can_bend_more_than_a_thick_one_before_it_yields() {
    // The moment D / R is larger than σ t² / 4 below the radius E t / (3 σ (1 − ν²)).
    for thickness in [0.0001, 0.0005] {
        let material = Material::can(thickness);
        let share = 3.0 * (1.0 - material.poisson * material.poisson);
        let limit = material.young * thickness / (share * material.yield_stress);
        assert!((material.tightest_bend() / limit - 1.0).abs() < 1e-12);
        for (radius, yields) in [(1.2 * limit, false), (0.8 * limit, true)] {
            let mut strip = Shell::strip([0.8 * radius, 0.1 * radius], [8, 1], material);
            for p in &mut strip.points {
                let angle = p[0] / radius;
                *p = [radius * angle.sin(), radius * (1.0 - angle.cos()), p[2]];
            }
            strip.small_step(1e-12, |_, _| {});
            assert_eq!(strip.plastic_work() > 0.0, yields, "{thickness} {radius}");
        }
    }
}

#[test]
fn a_can_flies_off_the_shelf_and_comes_to_rest_with_its_dent() {
    let cans = [-0.05, 0.05].map(|x| {
        let mut target = Target::new(can(24, Material::can(WALL)));
        target.shift([x, 0.2, 0.0]);
        target
    });
    let mut range = Range::new(cans.into());
    range.shelf = Some(Block {
        low: [-0.2, 0.18, -0.05],
        high: [0.2, 0.2, 0.05],
    });
    range.room = Some(Block {
        low: [-0.4, 0.0, -0.3],
        high: [0.4, 1.0, 0.6],
    });
    let (number, place) = range.aim([0.05, 0.26, 0.5], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(number, 1);
    assert!((place[2] - 0.033).abs() < 1e-3);
    range.shoot(Ball::thrown([0.1, 0.4, 0.3], place, 12.0, range.gravity));
    while range.time < 5.0 {
        range.advance(1.0, 500);
        let heights = range.targets[1].shell.points.iter().map(|p| p[1]);
        assert!(heights.fold(f64::INFINITY, f64::min) > -0.004);
    }
    let [other, hit] = &range.targets[..] else {
        panic!("two cans")
    };
    assert_eq!([other.phase, hit.phase], [Phase::Still; 2]);
    assert!(other.dent() < 1e-9);
    assert!(hit.dent() > 0.004 && hit.middle()[1] < 0.07);
}

#[test]
fn a_finger_only_leaves_a_dent_if_it_presses_far_enough() {
    let mut left = Vec::new();
    for depth in [0.002, 0.012, 0.02] {
        let mut wall = arch(32, Material::can(0.0003));
        wall.drag = 1000.0;
        let middle = wall.points.len() / 2 - 1;
        let start = wall.points[middle];
        let mut finger = Finger::new(wall, [0.0, 0.0, RADIUS + 0.0065], 0.006);
        for to in [RADIUS + 0.006 - depth, RADIUS + 0.03] {
            while (finger.place[2] - to).abs() > 1e-9 {
                finger.follow([0.0, 0.0, to], 3.0, 100);
            }
        }
        let dent = start[2] - finger.shell.points[middle][2];
        left.push((dent, finger.shell.plastic_work()));
        // What stays bent is bent less than the limit allows for a piece that is held in this shape.
        let sharpest = finger.bends().iter().fold(0.0f64, |a, b| a.max(b.abs()));
        assert!((sharpest > 1.0) == (depth > 0.01), "{sharpest} per meter");
    }
    assert!(left[0].0.abs() < 2e-4 && left[0].1 == 0.0, "{left:?}");
    assert!(
        left[1].0 > 0.001 && left[2].0 > left[1].0 + 0.002,
        "{left:?}"
    );
    assert!(left[2].1 > left[1].1);
}
