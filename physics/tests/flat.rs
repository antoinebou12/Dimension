//! The 2D world against laws of physics.

use physics::flat::*;

const STEP: f32 = 1.0 / 60.0;

fn world() -> World {
    World::default()
}

fn fixed(shape: Shape, position: Vec2, angle: f32) -> BodyDef {
    BodyDef {
        kind: Kind::Static,
        position,
        angle,
        shapes: vec![shape],
        ..BodyDef::default()
    }
}

fn free(shape: Shape, position: Vec2) -> BodyDef {
    BodyDef {
        position,
        shapes: vec![shape],
        ..BodyDef::default()
    }
}

fn square(half: f32) -> Shape {
    Shape::rectangle(vec2(half, half))
}

fn floor(world: &mut World) {
    world
        .add(fixed(
            Shape::rectangle(vec2(50.0, 0.5)),
            vec2(0.0, -0.5),
            0.0,
        ))
        .unwrap();
}

fn run(world: &mut World, seconds: f32) {
    for _ in 0..(seconds / STEP).round() as usize {
        world.step(STEP);
    }
}

#[test]
fn a_stack_of_ten_boxes_stands_still_and_sleeps() {
    let mut world = world();
    floor(&mut world);
    for i in 0..10 {
        let at = vec2(0.0, 0.5 + 1.001 * i as f32);
        world.add(free(square(0.5), at)).unwrap();
    }
    run(&mut world, 4.0);
    for (i, body) in world.bodies[1..].iter().enumerate() {
        assert!(body.position.x.abs() < 0.01, "{i}: {:?}", body.position);
        assert!(
            (body.position.y - 0.5 - i as f32).abs() < 0.03,
            "{i}: {:?}",
            body.position
        );
        assert!(!body.awake, "{i}");
    }
    assert_eq!(world.island_count(), 1);

    // The same calls give the same bits.
    let mut twin = self::world();
    floor(&mut twin);
    for i in 0..10 {
        let at = vec2(0.0, 0.5 + 1.001 * i as f32);
        twin.add(free(square(0.5), at)).unwrap();
    }
    run(&mut twin, 4.0);
    assert_eq!(world, twin);
}

#[test]
fn a_disc_rolls_down_a_slope_with_two_thirds_of_a_slide() {
    let slope = 0.3_f32;
    let mut world = world();
    world
        .add(fixed(Shape::rectangle(vec2(40.0, 0.5)), Vec2::ZERO, -slope))
        .unwrap();
    let up = vec2(slope.sin(), slope.cos());
    let disc = Shape::Circle {
        center: Vec2::ZERO,
        radius: 0.4,
    };
    let ball = world.add(free(disc, up * 0.9)).unwrap();
    run(&mut world, 1.0);
    let before = world.bodies[ball].velocity.length();
    run(&mut world, 1.0);
    let gained = world.bodies[ball].velocity.length() - before;
    let wanted = 2.0 / 3.0 * 9.81 * slope.sin();
    assert!((gained / wanted - 1.0).abs() < 0.01, "{gained} {wanted}");
}

/// Area, momentum and angular momentum of all bodies.
fn totals(world: &World) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for b in &world.bodies {
        let p = b.velocity * b.mass();
        let turn = b.position.cross(p) + b.inertia() * b.spin;
        for (total, value) in sum.iter_mut().zip([b.geometry.area, p.x, p.y, turn]) {
            *total += value;
        }
    }
    sum
}

#[test]
fn a_cut_keeps_area_and_momentum() {
    // A comb with three teeth, so that one cut makes four pieces.
    let comb = [
        [0.0, 0.0],
        [5.0, 0.0],
        [5.0, 3.0],
        [4.0, 3.0],
        [4.0, 1.0],
        [3.0, 1.0],
        [3.0, 3.0],
        [2.0, 3.0],
        [2.0, 1.0],
        [1.0, 1.0],
        [1.0, 3.0],
        [0.0, 3.0],
    ];
    let points = comb.map(Vec2::from).to_vec();
    let disc = Shape::Circle {
        center: Vec2::ZERO,
        radius: 1.0,
    };
    for (shape, count) in [(Shape::Polygon { points }, 4), (disc, 2)] {
        let mut world = world();
        let body = world
            .add(BodyDef {
                position: vec2(2.0, -1.0),
                angle: 0.4,
                velocity: vec2(3.0, 1.0),
                spin: 2.0,
                ..free(shape, Vec2::ZERO)
            })
            .unwrap();
        let before = totals(&world);
        let frame = world.bodies[body].frame();
        let [from, to] = [[-2.0, 0.6], [7.0, 2.4]].map(|p| frame.apply(p.into()));
        let blade = if count == 2 {
            Blade::through(frame.apply(vec2(-2.0, 0.1)), frame.apply(vec2(2.0, 0.3)))
        } else {
            Blade::through(from, to)
        };
        let cut = world.cut(&blade, None).unwrap();
        assert_eq!(cut.bodies[0].pieces.len(), count);
        for (a, b) in totals(&world).into_iter().zip(before) {
            assert!((a / b - 1.0).abs() < 3e-3, "{a} {b}");
        }
    }
}

#[test]
fn a_body_with_holes_holds_what_is_inside_and_can_be_cut() {
    let ring = |x: f32, r: f32| -> Vec<Vec2> {
        let corner = |i: usize| {
            let (sin, cos) = sin_cos(i as f32 / 12.0 * std::f32::consts::TAU);
            vec2(x + r * cos, r * sin)
        };
        (0..12).map(corner).collect()
    };
    let disc = moments(&ring(0.0, 1.0)).area;
    let plate = Shape::rectangle(vec2(3.0, 1.5));
    let one = plate.without(&ring(-1.5, 1.0)).unwrap();
    let two = one[0].without(&ring(1.5, 1.0)).unwrap();
    let whole = 18.0 - 2.0 * disc;
    assert!((two[0].moments().area - whole).abs() < 1e-3);
    assert!(two[0].distance(vec2(1.5, 0.0)) > 0.9);
    assert!(two[0].distance(vec2(0.0, 0.0)) < -0.4);
    // A hole that reaches over the border leaves an open shape.
    let open = one[0].without(&ring(-1.5, 2.5)).unwrap();
    assert!(matches!(&open[..], [Shape::Polygon { .. }]), "{open:?}");
    assert!(plate.without(&ring(0.0, 9.0)).unwrap().is_empty());

    let mut world = world();
    floor(&mut world);
    let frame = world.add(free(two[0].clone(), vec2(0.0, 1.5))).unwrap();
    let parts = &world.bodies[frame].geometry.parts;
    let sum: f32 = parts.iter().map(|p| moments(&p.points).area).sum();
    assert!((sum - whole).abs() < 1e-3, "{sum}");
    assert!((world.bodies[frame].inertia() - 1000.0 * two[0].moments().second).abs() < 1.0);
    let ball = Shape::Circle {
        center: Vec2::ZERO,
        radius: 0.3,
    };
    let ball = world.add(free(ball, vec2(1.6, 1.6))).unwrap();
    run(&mut world, 3.0);
    let at = world.bodies[ball].position;
    assert!((at - vec2(1.5, 0.5 + 0.3)).length() < 0.06, "{at:?}");

    // A cut through the first hole leaves the second one as it is.
    let blade = Blade::through(vec2(-1.5, 4.0), vec2(-1.5, -1.0));
    let only = Targets {
        bodies: vec![frame],
        ..Targets::default()
    };
    let cut = world.cut(&blade, Some(&only)).unwrap();
    assert_eq!(cut.bodies[0].pieces.len(), 2);
    let holes = |i: &usize| match &world.bodies[*i].geometry.shapes[..] {
        [Shape::Region { holes, .. }] => holes.len(),
        _ => 0,
    };
    assert_eq!(cut.bodies[0].pieces.iter().map(holes).sum::<usize>(), 1);
    let areas = cut.bodies[0].pieces.iter();
    let sum: f32 = areas.map(|&i| world.bodies[i].geometry.area).sum();
    assert!((sum - whole).abs() < 0.01, "{sum} of {whole}");
    run(&mut world, 3.0);
    let at = world.bodies[ball].position;
    assert!((at.y - 0.8).abs() < 0.1, "{at:?}");
}

#[test]
fn two_partial_cuts_that_meet_separate_a_body() {
    let mut world = world();
    world.add(free(square(1.0), Vec2::ZERO)).unwrap();
    let mut slit = |from: Vec2, depth: f32| {
        let blade = Blade {
            depth,
            ..Blade::through(from, -from)
        };
        world.cut(&blade, None).unwrap().bodies[0].pieces.len()
    };
    assert_eq!(slit(vec2(-2.0, 0.0), 0.5), 1);
    assert_eq!(slit(vec2(2.0, 0.0), 0.4), 1);
    assert_eq!(slit(vec2(2.0, 0.0), 0.6), 2);
    let area = world.bodies[0].geometry.area + world.bodies[1].geometry.area;
    assert!(area > 3.9 && area < 4.0, "{area}");
}

#[test]
fn a_light_box_floats_and_a_heavy_one_sinks() {
    let mut world = world();
    floor(&mut world);
    for x in [-2.5, 2.5] {
        world
            .add(fixed(Shape::rectangle(vec2(0.5, 3.0)), vec2(x, 3.0), 0.0))
            .unwrap();
    }
    let sea = Bounds {
        min: vec2(-2.0, 0.0),
        max: vec2(2.0, 1.5),
    };
    let count = world.pour(sea, Vec2::ZERO);
    let mut drop = |x: f32, density: f32| {
        let def = BodyDef {
            density,
            ..free(square(0.3), vec2(x, 2.0))
        };
        world.add(def).unwrap()
    };
    let (light, heavy) = (drop(-0.8, 400.0), drop(0.8, 2500.0));
    run(&mut world, 6.0);
    let height = |body: usize| world.bodies[body].position.y;
    assert!(height(heavy) < 0.4, "{}", height(heavy));
    // At rest, 40 % of the light one is under water. The other one lifts the level a bit.
    let level = 1.5 + 0.4 * 0.36 / 4.0 + 0.36 / 4.0;
    let under = (level - (height(light) - 0.3)) / 0.6;
    assert!((under - 0.4).abs() < 0.2, "{under} {}", height(light));
    let inside = |p: &&Vec2| p.x.abs() < 2.0 && p.y > 0.0;
    assert_eq!(world.grains.position.iter().filter(inside).count(), count);
}

#[test]
fn a_jelly_falls_apart_after_a_cut() {
    let mut world = world();
    floor(&mut world);
    let def = SoftDef {
        mass: 300.0,
        ..SoftDef::block(vec2(0.0, 1.0), vec2(1.0, 0.5), 0.0, 0.2)
    };
    let soft = world.add_soft(&def, Vec2::ZERO).unwrap();
    run(&mut world, 1.0);
    let through = |depth: f32| Blade {
        depth,
        ..Blade::through(vec2(0.03, 3.0), vec2(0.07, -0.5))
    };
    let slit = world.cut(&through(0.5), None).unwrap();
    assert_eq!(slit.softs[0].pieces, [soft]);
    let cut = world.cut(&through(1.0), None).unwrap();
    assert_eq!(cut.softs[0].pieces.len(), 2);
    let mass: f32 = (0..world.grains.len())
        .filter_map(|i| world.grains.mass(i))
        .sum();
    assert!((mass - 300.0).abs() < 0.1, "{mass}");
    run(&mut world, 1.0);
    let lowest = world
        .grains
        .position
        .iter()
        .map(|p| p.y)
        .fold(9.0, f32::min);
    assert!(lowest > 0.05, "{lowest}");
}

/// `cargo test -p physics --release --test flat -- --ignored --nocapture`
#[test]
#[ignore = "measures time"]
fn time_of_a_pile_of_500_boxes() {
    let mut world = world();
    world.settings.sleep = false;
    floor(&mut world);
    for x in [-7.0, 7.0] {
        world
            .add(fixed(Shape::rectangle(vec2(0.5, 30.0)), vec2(x, 30.0), 0.0))
            .unwrap();
    }
    for i in 0..500 {
        let at = vec2((i % 20) as f32 * 0.6 - 5.8, 0.5 + (i / 20) as f32 * 0.6);
        world
            .add(BodyDef {
                angle: 0.1 * (i % 7) as f32,
                ..free(square(0.25), at)
            })
            .unwrap();
    }
    run(&mut world, 5.0);
    let start = std::time::Instant::now();
    run(&mut world, 2.0);
    let each = start.elapsed().as_secs_f32() / 120.0 * 1000.0;
    println!("{each:.2} ms per step, {} contacts", world.contacts().len());
    assert!(each < 8.0);
}

#[test]
fn a_wheel_rolls_from_flat_ground_onto_a_hill() {
    // The convex parts of this ground meet in line with its surface.
    let ground = [
        (-6.0, -1.0),
        (9.0, -1.0),
        (9.0, 0.0),
        (8.0, 0.0),
        (6.0, 1.0),
        (4.0, 0.6),
        (2.0, 0.0),
        (-6.0, 0.0),
    ];
    let points = ground.map(|(x, y)| vec2(x, y)).to_vec();
    let mut world = world();
    world
        .add(fixed(Shape::Polygon { points }, Vec2::ZERO, 0.0))
        .unwrap();
    let disc = Shape::Circle {
        center: Vec2::ZERO,
        radius: 0.3,
    };
    let wheel = world
        .add(BodyDef {
            velocity: vec2(4.0, 0.0),
            ..free(disc, vec2(-5.0, 0.3))
        })
        .unwrap();
    for _ in 0..240 {
        world.step(STEP);
        let at = world.bodies[wheel].position;
        let shape = Shape::Polygon {
            points: ground.map(|(x, y)| vec2(x, y)).to_vec(),
        };
        let gap = shape.distance(at) - 0.3;
        assert!(gap > -0.01, "{gap} at {at:?}");
    }
}

#[test]
fn a_tight_chain_gains_no_energy() {
    let mut world = world();
    let mut last = None;
    for i in 0..20 {
        let x = i as f32 * 0.4;
        let link = world
            .add(free(Shape::rectangle(vec2(0.2, 0.08)), vec2(x + 0.2, 0.0)))
            .unwrap();
        let hinge = Link::Hinge {
            at: vec2(x, 0.0),
            limits: None,
            motor: None,
            spring: None,
        };
        world.join(JointDef::new(last, link, hinge)).unwrap();
        last = Some(link);
    }
    let end = Link::Hinge {
        at: vec2(8.0, 0.0),
        limits: None,
        motor: None,
        spring: None,
    };
    world.join(JointDef::new(None, last.unwrap(), end)).unwrap();
    let start = world.energy();
    for _ in 0..600 {
        world.step(STEP);
        assert!(
            world.energy() < start + 1.0,
            "{} J from {start} J",
            world.energy()
        );
    }
}

#[test]
fn a_body_without_collision_keeps_its_weight_and_its_joint() {
    let mut world = world();
    floor(&mut world);
    let ghost = |x: f32, y: f32| BodyDef {
        collides: false,
        ..free(square(0.5), vec2(x, y))
    };
    let falls = world.add(ghost(0.0, 1.0)).unwrap();
    let rests = world.add(free(square(0.5), vec2(0.2, 1.5))).unwrap();
    let hangs = world.add(ghost(4.0, 0.0)).unwrap();
    let hinge = Link::Hinge {
        at: vec2(4.0, 2.0),
        limits: None,
        motor: None,
        spring: None,
    };
    world.join(JointDef::new(None, hangs, hinge)).unwrap();
    let pool = Bounds {
        min: vec2(9.0, 0.0),
        max: vec2(11.0, 0.5),
    };
    world.pour(pool, Vec2::ZERO);
    let dives = world.add(ghost(10.0, 1.0)).unwrap();
    run(&mut world, 1.0);
    let at = |body: usize| world.bodies[body].position;
    let fall = 0.5 * 9.81;
    for body in [falls, dives] {
        assert!((at(body).y - (1.0 - fall)).abs() < 0.1, "{:?}", at(body));
    }
    assert!((at(rests).y - 0.5).abs() < 0.02, "{:?}", at(rests));
    assert!((at(hangs) - vec2(4.0, 0.0)).length() < 0.02);
}
