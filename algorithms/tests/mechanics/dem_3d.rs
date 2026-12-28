use algorithms::mechanics::dem::{self, ContactLaw, Grain, Material};
use algorithms::mechanics::dem_3d::*;
use algorithms::more_statistic::Pcg32;

const R: f64 = 0.01;
const G: f64 = 9.81;
type Vector = [f64; 3];

const RUBBER: Material = Material {
    young: 1e6,
    poisson: 0.3,
    density: 1000.0,
    bounce: 0.6,
    friction: 0.5,
};

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: Vector, s: f64, b: Vector) -> Vector {
    [0, 1, 2].map(|k| a[k] + s * b[k])
}

fn unit(a: Vector) -> Vector {
    a.map(|x| x / dot(a, a).sqrt())
}

fn any(random: &mut Pcg32) -> Vector {
    [0; 3].map(|_| 2.0 * random.unit() - 1.0)
}

/// A ball on a slope that goes down towards +x. The picture is turned so that the slope is flat.
fn on_a_slope(angle: f64, friction: f64, rolling: f64) -> Grains {
    let floor = Shape::Flat {
        normal: [0.0, 1.0, 0.0],
        offset: 0.0,
    };
    let material = Material { friction, ..RUBBER };
    let ball = Ball::new([0.0, R, 0.0], R);
    let mut grains = Grains::new(material, vec![ball], vec![floor.into()]).unwrap();
    grains.gravity = [G * angle.sin(), -G * angle.cos(), 0.0];
    grains.set_rolling(rolling);
    grains
}

#[test]
fn a_hit_in_any_plane_is_the_same_as_in_two_dimensions() {
    let mut random = Pcg32::new(5);
    for _ in 0..20 {
        // Two directions that span a plane, and the axis that grains in it spin around.
        let x = unit(any(&mut random));
        let y = unit(cross(x, any(&mut random)));
        let axis = cross(x, y);
        let up = |[a, b]: [f64; 2]| add(x.map(|v| a * v), b, y);

        let mut flat = [
            Grain::new([-1.1 * R, 0.0], R),
            Grain::new([1.2 * R, 1.4 * R * (random.unit() - 0.5)], 1.2 * R),
        ];
        flat[0].speed = [0.4, 0.3 * random.unit()];
        flat[0].spin = 100.0 * (random.unit() - 0.5);
        flat[1].spin = 100.0 * (random.unit() - 0.5);
        let solid = flat.map(|g| Ball {
            speed: up(g.speed),
            spin: axis.map(|v| g.spin * v),
            ..Ball::new(up(g.place), g.radius)
        });
        // How much the speeds and spins differ, with steps of this length for 0.03 seconds.
        let differ = |time: f64| {
            let mut flat = dem::Grains::new(RUBBER, flat.to_vec(), vec![]).unwrap();
            let mut solid = Grains::new(RUBBER, solid.to_vec(), vec![]).unwrap();
            flat.gravity = [0.0; 2];
            solid.gravity = [0.0; 3];
            for _ in 0..(0.03 / time).round() as usize {
                assert_eq!((flat.advance(time), solid.advance(time)), (1, 1));
            }
            assert!(flat.grains[1].speed[0] > 0.01, "they never met");
            let pairs = flat.grains.iter().zip(&solid.balls);
            let one = |(g, b): (&Grain, &Ball)| {
                let speed = add(b.speed, -1.0, up(g.speed));
                let spin = add(b.spin, -g.spin, axis);
                (dot(speed, speed) + R * R * dot(spin, spin)).sqrt()
            };
            pairs.map(one).fold(0.0, f64::max)
        };
        // In space the spring along the contact is turned in every step, which costs it a tiny bit
        // of its length. This error gets smaller together with the step.
        let [rough, fine] = [3e-5, 3e-6].map(differ);
        assert!(rough < 1e-6, "{rough}");
        assert!(fine < 0.2 * rough + 1e-12, "{rough} and {fine}");
    }
}

#[test]
fn hits_keep_momentum_and_spin_and_never_add_energy() {
    let mut random = Pcg32::new(8);
    for rolling in [0.0, 0.4] {
        for _ in 0..20 {
            let mut balls = vec![
                Ball::new([-1.2 * R, 0.0, 0.0], R),
                Ball::new([1.5 * R, 0.3 * R, -0.5 * R], 1.4 * R),
            ];
            balls[0].speed = add([0.6, 0.0, 0.0], 0.2, any(&mut random));
            for ball in &mut balls {
                ball.spin = any(&mut random).map(|x| 80.0 * x);
            }
            let mut sim = Grains::new(RUBBER, balls, vec![]).unwrap();
            sim.gravity = [0.0; 3];
            sim.set_rolling(rolling);
            let sums = |sim: &Grains| {
                let mut push = [0.0; 3];
                let mut turn = [0.0; 3];
                for (b, m) in sim.balls.iter().zip(sim.masses()) {
                    push = add(push, *m, b.speed);
                    turn = add(turn, *m, cross(b.place, b.speed));
                    turn = add(turn, 0.4 * m * b.radius * b.radius, b.spin);
                }
                (push, turn)
            };
            let (before, energy) = (sums(&sim), sim.energy());
            sim.advance(0.04);
            let after = sums(&sim);
            for k in 0..3 {
                assert!((before.0[k] - after.0[k]).abs() < 1e-12);
                assert!((before.1[k] - after.1[k]).abs() < 1e-12);
            }
            assert!(sim.energy() < 0.99 * energy);
        }
    }
}

#[test]
fn a_ball_rolls_slides_or_stays_as_the_textbook_says() {
    let angle = 0.3_f64;
    let [down, press] = [G * angle.sin(), G * angle.cos()];
    for (friction, rolling, expected) in [
        (0.5, 0.0, 5.0 / 7.0 * down),
        (0.05, 0.0, down - 0.05 * press),
        // Rolling resistance slows it down, and holds it from tan(angle) = 0.31 on.
        (0.5, 0.1, 5.0 / 7.0 * (down - 0.1 * press)),
        (0.5, 0.35, 0.0),
    ] {
        let mut sim = on_a_slope(angle, friction, rolling);
        sim.advance(0.1); // the spring under it finds its place
        let before = sim.balls[0].speed[0];
        sim.advance(0.5);
        let found = (sim.balls[0].speed[0] - before) / 0.5;
        assert!(
            (found - expected).abs() < 0.01 * down,
            "{found} instead of {expected}"
        );
    }
}

#[test]
fn a_ball_that_is_held_does_not_creep() {
    let mut sim = on_a_slope(0.3, 0.5, 0.35);
    sim.advance(0.5);
    let before = sim.balls[0].place;
    sim.advance(10.0);
    let way = add(sim.balls[0].place, -1.0, before);
    assert!(dot(way, way).sqrt() < 1e-7 * R, "{way:?}");
}

#[test]
fn a_spinning_top_on_the_floor_goes_on() {
    // A contact in a point cannot stop a spin around the normal.
    let mut sim = on_a_slope(0.0, 0.5, 0.3);
    sim.balls[0].spin = [0.0, 20.0, 0.0];
    sim.advance(1.0);
    assert!((sim.balls[0].spin[1] - 20.0).abs() < 1e-9);
    // The quaternion has turned by the same angle.
    let [w, x, y, z] = sim.balls[0].turn;
    assert!(x.abs() < 1e-9 && z.abs() < 1e-9);
    assert!((w * 10.0_f64.cos() + y * 10.0_f64.sin()).abs() > 0.9999);
}

#[test]
fn friction_points_against_the_shift_in_every_direction() {
    let law = ContactLaw::with_wall(&RUBBER, [R, 0.004]);
    let mut random = Pcg32::new(2);
    for _ in 0..100 {
        let normal = unit(any(&mut random));
        let way = unit(cross(normal, any(&mut random)));
        let mut memory = Memory::default();
        let motion = Motion {
            slip: way,
            ..Motion::default()
        };
        // First it holds with a spring, and then it slides at the limit.
        let first = touch(&law, 1e-3, normal, motion, 0.0, &mut memory, 1e-7);
        let mut last = first;
        for _ in 0..2000 {
            last = touch(&law, 1e-3, normal, motion, 0.0, &mut memory, 1e-5);
        }
        assert!(!first.slips && last.slips);
        assert!((dot(last.sideways, way) + 0.5 * last.normal).abs() < 1e-9);
        assert!(dot(last.sideways, normal).abs() < 1e-12);
    }
}

#[test]
fn every_overlapping_pair_is_found() {
    let mut random = Pcg32::new(11);
    // A cloud around the origin with one ball that is much larger than the others.
    let mut balls: Vec<Ball> = (0..400)
        .map(|_| {
            let place = any(&mut random).map(|x| 9.0 * R * x);
            Ball::new(place, R * (0.9 + 0.2 * random.unit()))
        })
        .collect();
    balls[200].radius = 5.0 * R;
    let mut pairs = Vec::new();
    for (i, a) in balls.iter().enumerate() {
        for (j, b) in balls.iter().enumerate().skip(i + 1) {
            let way = add(a.place, -1.0, b.place);
            if dot(way, way).sqrt() < a.radius + b.radius {
                pairs.push((i, j));
            }
        }
    }
    let mut sim = Grains::new(RUBBER, balls, vec![]).unwrap();
    sim.advance(1e-9);
    let found: Vec<_> = sim.contacts().map(|c| (c.a, c.b)).collect();
    assert!(pairs.len() > 300, "{}", pairs.len());
    assert_eq!(found, pairs);
}

#[test]
fn the_floor_of_a_smooth_box_carries_all_the_weight() {
    let flat = |normal, offset| Wall::from(Shape::Flat { normal, offset });
    let walls = vec![
        flat([0.0, 1.0, 0.0], 0.0),
        flat([1.0, 0.0, 0.0], -0.03),
        flat([-1.0, 0.0, 0.0], -0.03),
        flat([0.0, 0.0, 1.0], -0.03),
        flat([0.0, 0.0, -1.0], -0.03),
    ];
    let mut random = Pcg32::new(4);
    let balls = (0..60).map(|i| {
        let [x, z] = [0; 2].map(|_| 0.036 * (random.unit() - 0.5));
        Ball::new([x, 0.012 + 0.024 * f64::from(i), z], R)
    });
    let material = Material {
        friction: 0.0,
        ..RUBBER
    };
    let balls: Vec<Ball> = balls.collect();
    let count = balls.len();
    let mut sim = Grains::new(material, balls, walls).unwrap();
    for _ in 0..90 {
        sim.advance(1.0 / 60.0);
    }
    sim.advance(1.0);
    let floor: f64 = sim
        .contacts()
        .filter(|c| c.b == count)
        .map(|c| c.force)
        .sum();
    let weight = G * sim.masses().iter().sum::<f64>();
    assert!((floor / weight - 1.0).abs() < 0.01, "{}", floor / weight);
    // Every ball is still inside.
    assert!(sim.balls.iter().all(|b| b.place[1] > 0.0));
    assert!(sim.balls.iter().all(|b| b.place[0].abs() < 0.03));
}

#[test]
fn a_heap_gets_steeper_with_friction_and_with_corners() {
    let slope = |friction, rolling| {
        let mut pile = Pile::new(700, friction, rolling, 1).unwrap();
        (0..45).for_each(|_| pile.advance(1.0 / 60.0));
        pile.lift();
        (0..150).for_each(|_| pile.advance(1.0 / 60.0));
        assert!(pile.height() > 0.3);
        pile.slope()[0].to_degrees()
    };
    let [smooth, round, corners] =
        [(0.05, 0.0), (0.5, 0.0), (0.5, 0.2)].map(|(friction, rolling)| slope(friction, rolling));
    println!("{smooth:.1} {round:.1} {corners:.1}");
    assert!(smooth < 17.0, "{smooth}");
    // Glass beads have about 22 to 26 degrees, and sand has 30 to 35.
    assert!((20.0..28.0).contains(&round), "{round}");
    assert!((28.0..40.0).contains(&corners), "{corners}");
}

#[test]
fn an_hourglass_runs_evenly_or_jams() {
    let mut glass = Hourglass::new(600, 0.08, 0.5, 1).unwrap();
    // The time for each 100 grains, after the first ones have started.
    let mut marks = Vec::new();
    while marks.len() < 6 && glass.clock() < 6.0 {
        glass.advance(1.0 / 60.0);
        if glass.passed() >= 100 * marks.len() {
            marks.push(glass.clock());
        }
    }
    assert_eq!(marks.len(), 6, "{} passed", glass.passed());
    let early = 200.0 / (marks[3] - marks[1]);
    let late = 200.0 / (marks[5] - marks[3]);
    println!("{early:.0} {late:.0} {:.0}", glass.beverloo());
    // Water would get much slower when half of it is gone.
    assert!((early / late - 1.0).abs() < 0.25, "{early} and {late}");
    let ratio = early / glass.beverloo();
    assert!((0.6..1.6).contains(&ratio), "{ratio}");

    // Turned over, they are at the top again.
    let below = glass.passed();
    glass.turn_over();
    assert!(glass.passed() <= 600 - below);

    // Grains get stuck in a neck that is about two of them wide.
    let mut narrow = Hourglass::new(300, 0.04, 0.5, 1).unwrap();
    (0..90).for_each(|_| narrow.advance(1.0 / 60.0));
    assert!(narrow.passed() < 60, "{}", narrow.passed());
}

#[test]
fn the_largest_ball_in_a_shaken_box_comes_up() {
    let mut shaker = Shaker::new(400, 3.0, 0.5, 1).unwrap();
    (0..45).for_each(|_| shaker.advance(1.0 / 60.0));
    assert!(shaker.risen() < 0.35, "{}", shaker.risen());
    shaker.shake(3.0, 8.0);
    let mut seconds = 0;
    while shaker.risen() < 0.8 {
        (0..60).for_each(|_| shaker.advance(1.0 / 60.0));
        seconds += 1;
        assert!(seconds < 12, "{}", shaker.risen());
    }
    // The box in the picture moves with the same acceleration that the grains feel in it.
    let time = 1e-3;
    let mut shifts = Vec::new();
    for _ in 0..3 {
        shaker.advance(time);
        shifts.push((shaker.shift(), shaker.inside.gravity[1]));
    }
    let bend = (shifts[0].0 - 2.0 * shifts[1].0 + shifts[2].0) / (time * time);
    let felt = -(shifts[2].1 + G);
    assert!((bend - felt).abs() < 0.02 * G, "{bend} and {felt}");
}

#[test]
fn impossible_scenes_are_refused() {
    let one = || vec![Ball::new([0.0; 3], R)];
    for material in [
        Material {
            young: 0.0,
            ..RUBBER
        },
        Material {
            bounce: 0.0,
            ..RUBBER
        },
        Material {
            friction: -0.1,
            ..RUBBER
        },
        Material {
            density: f64::NAN,
            ..RUBBER
        },
    ] {
        assert!(Grains::new(material, one(), vec![]).is_err());
    }
    let mut flat = one();
    flat[0].radius = 0.0;
    assert!(Grains::new(RUBBER, flat, vec![]).is_err());
    assert!(Pile::new(0, 0.5, 0.0, 1).is_err());
    assert!(Hourglass::new(600, 0.001, 0.5, 1).is_err());
    assert!(Hourglass::new(6000, 0.08, 0.5, 1).is_err());
    assert!(Shaker::new(300, 9.0, 0.5, 1).is_err());
}
