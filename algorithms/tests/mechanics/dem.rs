use algorithms::mechanics::dem::*;
use algorithms::more_statistic::Pcg32;

const R: f64 = 0.01;

fn rubber(bounce: f64, friction: f64) -> Material {
    Material {
        bounce,
        friction,
        ..Hopper::RUBBER
    }
}

/// Two balls that fly towards each other, without gravity.
fn hit(material: Material, speed: f64, aside: f64, spin: f64) -> Grains {
    let mut left = Grain::new([-1.2 * R, 0.0], R);
    let mut right = Grain::new([1.2 * R, aside], 1.3 * R);
    left.speed[0] = 0.5 * speed;
    right.speed[0] = -0.5 * speed;
    right.spin = spin;
    let mut grains = Grains::new(material, vec![left, right], vec![]).unwrap();
    grains.gravity = [0.0; 2];
    grains
}

/// Energy of the grains that move, without height and turning.
fn motion(sim: &Grains) -> f64 {
    let one = |(g, m): (&Grain, &f64)| 0.5 * m * (g.speed[0].powi(2) + g.speed[1].powi(2));
    sim.grains.iter().zip(sim.masses()).map(one).sum()
}

#[test]
fn a_bounce_keeps_the_same_part_of_any_speed() {
    for bounce in [0.2, 0.5, 0.9, 1.0] {
        for speed in [0.05, 0.5, 2.0] {
            let mut sim = hit(rubber(bounce, 0.5), speed, 0.0, 0.0);
            sim.advance(0.1 * R / speed + 0.02);
            let left = (sim.grains[1].speed[0] - sim.grains[0].speed[0]) / speed;
            assert!(
                (left - bounce).abs() < 0.02,
                "{left} at {speed} m/s, not {bounce}"
            );
        }
    }
}

#[test]
fn an_elastic_hit_is_as_deep_as_hertz_says() {
    for speed in [0.1_f64, 1.0] {
        let mut sim = hit(rubber(1.0, 0.0), speed, 0.0, 0.0);
        let [m, n] = [sim.masses()[0], sim.masses()[1]];
        let (mass, radius) = (m * n / (m + n), R * 1.3 / 2.3);
        // All energy goes into the spring: ½ m v² = 2/5 · 4/3 E* √R* · depth^2.5.
        let stiff: f64 = 2e6 / (2.0 * (1.0 - 0.09));
        let depth = (15.0 * mass * speed.powi(2) / (16.0 * stiff * radius.sqrt())).powf(0.4);
        sim.advance(0.1 * R / speed + 0.02);
        assert!((sim.deepest() * R / depth - 1.0).abs() < 0.01);
    }
}

#[test]
fn an_oblique_hit_keeps_momentum_and_spin() {
    let mut sim = hit(rubber(0.5, 0.4), 0.8, 0.9 * R, 60.0);
    let sums = |sim: &Grains| {
        let mut sum = [0.0; 3];
        for (g, m) in sim.grains.iter().zip(sim.masses()) {
            sum[0] += m * g.speed[0];
            sum[1] += m * g.speed[1];
            sum[2] += m * (g.place[0] * g.speed[1] - g.place[1] * g.speed[0]);
            sum[2] += 0.4 * m * g.radius * g.radius * g.spin;
        }
        sum
    };
    let (before, energy, spin) = (sums(&sim), sim.energy(), sim.grains[0].spin);
    sim.advance(0.05);
    let after = sums(&sim);
    assert!(
        (0..3).all(|k| (before[k] - after[k]).abs() < 1e-12),
        "{before:?} {after:?}"
    );
    assert!(sim.energy() < energy);
    assert!(
        (sim.grains[0].spin - spin).abs() > 5.0,
        "friction has to turn the first ball"
    );
}

#[test]
fn a_ball_rolls_down_a_flat_slope_and_slides_down_a_steep_one() {
    // A rolling ball has the acceleration 5/7·g·sin(a). Beyond tan(a) = 7/2·μ, friction cannot
    // turn it fast enough: it slides with g·(sin(a) − μ·cos(a)), and turns with 5/2·μ·g·cos(a) / r.
    let friction = 0.3;
    for angle in [0.35_f64, 1.0] {
        let (sin, cos) = angle.sin_cos();
        let weight = 1.0e-3 * 4.0 / 3.0 * std::f64::consts::PI * 9.81 * cos; // 1000 kg/m³ · (1 cm)³
        let normal = 4.0 / 3.0 * 2e6 / (2.0 * 0.91) * R.sqrt();
        let height = R - (weight / normal).powf(2.0 / 3.0); // where it rests on the wall
        let slope = [[cos, sin], [-10.0 * cos, -10.0 * sin]];
        let ball = Grain::new([-sin * height, cos * height], R);
        let mut sim = Grains::new(rubber(0.5, friction), vec![ball], vec![slope]).unwrap();
        sim.advance(0.5);
        let ball = sim.grains[0];
        let speed = ball.speed[0].hypot(ball.speed[1]);
        let steep = angle.tan() > 3.5 * friction;
        let (wanted, turning) = if steep {
            (
                9.81 * (sin - friction * cos),
                2.5 * friction * 9.81 * cos / R,
            )
        } else {
            (5.0 / 7.0 * 9.81 * sin, 5.0 / 7.0 * 9.81 * sin / R)
        };
        assert!(
            (speed / (0.5 * wanted) - 1.0).abs() < 0.02,
            "{speed} for {angle}"
        );
        assert!(
            (ball.spin / (0.5 * turning) - 1.0).abs() < 0.02,
            "{} for {angle}",
            ball.spin
        );
    }
}

#[test]
fn a_contact_sticks_then_slips_and_remembers() {
    let (friction, overlap) = (0.5, 1e-3);
    let mass = 4.2e-3;
    let law = ContactLaw::between(&rubber(0.5, friction), [R, mass], [R, mass]);
    let mut slide = 0.0;
    // So slow that the damping does nothing.
    let mut push = |way: f64| law.force(overlap, 0.0, &mut slide, way / 1e3, 1e3);
    let steps: Vec<Touch> = (0..200).map(|_| push(5e-6)).collect();
    let limit = friction * steps[0].normal;
    // It sticks up to a shift of μ·overlap·(2 − ν) / (3·(1 − ν)), and then the force stays.
    let first = steps.iter().position(|t| t.slips).unwrap() as f64 * 5e-6;
    assert!(
        (first - friction * overlap * 1.7 / 2.1).abs() < 1e-5,
        "slips after {first} m"
    );
    assert!((steps[40].sideways / steps[20].sideways - 41.0 / 21.0).abs() < 1e-5);
    assert!((steps[199].sideways + limit).abs() < 1e-9);
    // On the way back it sticks at once, and pushes the other way before it is back at the start.
    let back: Vec<Touch> = (0..170).map(|_| push(-5e-6)).collect();
    assert!(!back[0].slips && back[0].sideways < 0.0);
    assert!((back[169].sideways - limit).abs() < 1e-9);
}

#[test]
fn friction_alone_holds_a_grain_between_two_walls() {
    let half = 0.98 * R;
    let walls = vec![[[-half, -1.0], [-half, 1.0]], [[half, -1.0], [half, 1.0]]];
    let new = |friction| {
        let grain = Grain::new([0.0; 2], R);
        Grains::new(rubber(0.5, friction), vec![grain], walls.clone()).unwrap()
    };
    let mut sim = new(0.5);
    let weight = 9.81 * sim.masses()[0];
    let normal = 4.0 / 3.0 * 2e6 / (2.0 * 0.91) * R.sqrt() * (0.02 * R).powf(1.5);
    // It hangs in two sideways springs of 8·G*·√(r·overlap) each, and does not creep.
    let spring = 8.0 * 2e6 / (4.0 * 1.3 * 1.7) * (R * 0.02 * R).sqrt();
    let sag = -weight / (2.0 * spring);
    for _ in 0..3 {
        sim.advance(0.5);
        assert!(
            (sim.grains[0].place[1] / sag - 1.0).abs() < 1e-6,
            "{:?}",
            sim.grains[0]
        );
    }
    assert!(motion(&sim) < 1e-20);
    // Just too little friction, and it falls.
    let mut slippery = new(0.45 * weight / normal);
    slippery.advance(0.2);
    assert!(slippery.grains[0].place[1] < -1e-3);
}

#[test]
fn a_squeezed_box_calms_down() {
    // Far more overlap than the step is made for, and random speeds.
    for (bounce, friction) in [(0.9, 0.5), (0.5, 1.0), (0.2, 0.5)] {
        let mut random = Pcg32::new(5);
        let mut away = |size: f64| size * (2.0 * random.unit() - 1.0);
        let grains = (0..42).map(|k| {
            let place = [
                (k % 6) as f64 * 0.017 + 0.009,
                (k / 6) as f64 * 0.017 + 0.009,
            ];
            let mut grain = Grain::new(place, R * (1.0 + away(0.1)));
            grain.speed = [away(1.0), away(1.0)];
            grain
        });
        let corners = [[0.0, 0.0], [0.103, 0.0], [0.103, 0.12], [0.0, 0.12]];
        let walls = (0..4).map(|i| [corners[i], corners[(i + 1) % 4]]).collect();
        let mut sim = Grains::new(rubber(bounce, friction), grains.collect(), walls).unwrap();
        let start = motion(&sim);
        sim.advance(0.5);
        assert!(motion(&sim) < 1e-3 * start, "{bounce}: {} J", motion(&sim));
    }
}

#[test]
fn friction_builds_arches_that_hold() {
    let run = |width: f64, friction: f64, seed: u64| {
        let mut hopper = Hopper::new(90, width * 2.0 * R, friction, seed).unwrap();
        for _ in 0..180 {
            hopper.advance(1.0 / 60.0);
            if hopper.is_blocked() {
                break;
            }
        }
        hopper
    };
    for seed in 0..2 {
        assert!(
            !run(2.0, 0.0, seed).is_blocked(),
            "no arch without friction"
        );
        assert!(!run(5.0, 0.5, seed).is_blocked(), "the hole is too wide");
        let mut hopper = run(2.0, 0.5, seed);
        assert!(hopper.is_blocked());
        let passed = hopper.passed();
        for _ in 0..90 {
            hopper.advance(1.0 / 60.0);
        }
        // Nothing moves, and the walls carry all of the weight.
        assert_eq!(hopper.passed(), passed);
        let highest = motion(&hopper.inside);
        assert!(highest < 1e-9, "{highest} J");
    }
}

#[test]
fn no_setting_of_the_page_makes_the_hopper_explode() {
    let mut random = Pcg32::new(1);
    let mut hopper = Hopper::new(90, 6.0 * R, 0.5, 3).unwrap();
    for i in 0..240 {
        if i % 20 == 0 {
            let widths = [3.0 * R, 10.0 * R];
            hopper
                .set_opening(widths[random.below(2) as usize])
                .unwrap();
            hopper
                .inside
                .set_friction([0.0, 1.0][random.below(2) as usize]);
            hopper.shake();
        }
        hopper.advance(1.0 / 60.0);
        assert!(hopper.inside.deepest() < 0.3);
        assert!(hopper.inside.grains.iter().all(|g| {
            let [x, y] = g.place;
            x.abs() < HALF_WIDTH && y < TOP && (y > 0.0 || x.abs() < 0.2) && g.spin.is_finite()
        }));
    }
}

#[test]
fn impossible_grains_are_errors() {
    let new = |material, radius| Grains::new(material, vec![Grain::new([0.0; 2], radius)], vec![]);
    assert!(new(rubber(0.0, 0.5), R).is_err());
    assert!(new(rubber(0.5, -1.0), R).is_err());
    assert!(new(rubber(0.5, 0.5), 0.0).is_err());
    assert!(Hopper::new(5000, 0.06, 0.5, 1).is_err());
    assert!(Hopper::new(10, 0.001, 0.5, 1).is_err());
    let mut empty = Hopper::new(0, 0.06, 0.5, 1).unwrap();
    empty.advance(0.1);
    assert_eq!(empty.passed(), 0);
}
