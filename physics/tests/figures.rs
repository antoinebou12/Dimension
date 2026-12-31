//! Water, characters and ragdolls with known answers.

use physics::{
    BodyCharacter, Character, CollisionShape, PhysicsConfig, PhysicsWorld, Pose, Ragdoll,
    RigidBody, Skeleton, SkeletonMap, SolverKind, Spring, Water,
};
use std::f32::consts::PI;

const DT: f32 = 1.0 / 60.0;

fn world(kind: SolverKind) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.state.config = PhysicsConfig::default().with_solver(kind);
    w
}

fn run(world: &mut PhysicsWorld, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        world.step(DT);
    }
}

#[track_caller]
fn near(got: f32, want: f32, tolerance: f32) {
    assert!((got - want).abs() <= tolerance, "got {got}, want {want}");
}

#[test]
fn bodies_float_as_archimedes_said() {
    for kind in SolverKind::ALL {
        let mut w = world(kind);
        w.water = Some(Water::new(0.0));
        let ball = w.add_sphere([0.0, 0.3, 0.0], 0.5, 0.5 * 1000.0 * 4.0 / 3.0 * PI * 0.125);
        // Twice as wide as high, so it floats flat.
        let raft = w.add_box([3.0, 0.2, 0.0], [1.0, 0.25, 1.0], 0.3 * 1000.0 * 2.0);
        let stone = w.add_box([6.0, 0.0, 0.0], [0.2; 3], 0.064 * 2500.0);
        run(&mut w, 20.0);
        let b = &w.state.rigid_bodies;
        // Half as heavy as water: the middle is at the surface. It falls asleep while it still bobs
        // by a few millimeters.
        near(b[ball].x[1], 0.0, 0.012);
        near(b[raft].x[1], 0.25 - 0.3 * 0.5, 0.012);
        assert!(b[ball].sleeping && b[raft].sleeping, "{kind:?}");
        // The stone sinks at the speed where drag and weight are equal: front and back resist.
        let weight = 0.064 * 1500.0 * 9.81;
        let v = -b[stone].v[1];
        let drag = 0.5 * 1000.0 * 0.16 * (1.5 + 4.0 * 0.02) * v * v;
        near(drag / weight, 1.0, 0.03);
    }
}

#[test]
fn a_tall_box_tips_over_and_waves_carry_a_boat() {
    let mut w = world(SolverKind::SoftStep);
    w.water = Some(Water::new(0.0));
    let tall = w.add_box([0.0, 0.0, 0.0], [0.15, 0.6, 0.15], 0.5 * 1000.0 * 0.108);
    w.state.rigid_bodies[tall].omega = [0.0, 0.0, 0.05];
    run(&mut w, 15.0);
    let up =
        w.state.rigid_bodies[tall].to_world([0.0, 1.0, 0.0])[1] - w.state.rigid_bodies[tall].x[1];
    assert!(up.abs() < 0.1, "a tall box cannot stand in water: {up}");

    let mut w = world(SolverKind::SoftStep);
    w.water = Some(Water::new(0.0).with_wave(0.3, 12.0, 0.0));
    let boat = w.add_box([0.0, 0.0, 0.0], [0.5, 0.2, 0.5], 0.4 * 1000.0 * 0.4);
    let mut heights = [f32::MAX, f32::MIN];
    for i in 0..1200 {
        w.step(DT);
        let y = w.state.rigid_bodies[boat].x[1];
        if i > 300 {
            heights = [heights[0].min(y), heights[1].max(y)];
        }
    }
    near(heights[1] - heights[0], 0.6, 0.12);
}

fn stairs(w: &mut PhysicsWorld, count: usize) {
    w.add_ground(0.0);
    for i in 0..count {
        let top = 0.2 * (i + 1) as f32;
        w.add_box(
            [2.0 + 0.3 * i as f32 + 2.0, 0.5 * top, 0.0],
            [2.0, 0.5 * top, 1.0],
            0.0,
        );
    }
}

#[test]
fn a_character_climbs_stairs_and_comes_down_again() {
    let mut w = PhysicsWorld::new();
    stairs(&mut w, 6);
    let mut hero = Character::new([0.0, 0.9, 0.0], 0.3, 0.6);
    let feet = |h: &Character| h.position[1] - 0.9;
    let mut highest = 0.0_f32;
    for _ in 0..150 {
        hero.walk(&mut w, [2.0, 0.0, 0.0], None, DT);
        w.step(DT);
        assert!(hero.ground.is_some(), "it flies at {:?}", hero.position);
        highest = highest.max(feet(&hero));
    }
    near(feet(&hero), 1.2, 0.02);
    near(highest, 1.2, 0.02);
    assert!(hero.position[0] > 4.0, "{:?}", hero.position);
    for _ in 0..150 {
        hero.walk(&mut w, [-2.0, 0.0, 0.0], None, DT);
        w.step(DT);
        assert!(hero.ground.is_some(), "it fell at {:?}", hero.position);
    }
    near(feet(&hero), 0.0, 0.02);
}

#[test]
fn a_character_stops_at_walls_and_steep_slopes_and_climbs_flat_ones() {
    for (angle, climbs) in [(0.6_f32, true), (1.1, false)] {
        let mut w = PhysicsWorld::new();
        w.add_ground(0.0);
        let mut ramp = RigidBody::kinematic(
            [3.0, 0.0, 0.0],
            CollisionShape::Box {
                half_extents: [3.0, 0.2, 2.0],
            },
        );
        ramp = ramp.with_orientation([(0.5 * angle).cos(), 0.0, 0.0, (0.5 * angle).sin()]);
        w.add_body(ramp);
        let mut hero = Character::new([-1.0, 0.9, 0.0], 0.3, 0.6);
        for _ in 0..150 {
            hero.walk(&mut w, [2.0, 0.0, 0.0], None, DT);
            w.step(DT);
        }
        assert_eq!(
            hero.position[1] > 1.4,
            climbs,
            "{angle}: {:?}",
            hero.position
        );
    }
    // A corner of two walls holds it, and it does not tremble there.
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    w.add_box([2.0, 1.0, 0.0], [0.5, 1.0, 5.0], 0.0);
    w.add_box([0.0, 1.0, 2.0], [5.0, 1.0, 0.5], 0.0);
    let mut hero = Character::new([0.0, 0.9, 0.0], 0.3, 0.6);
    for _ in 0..180 {
        hero.walk(&mut w, [2.0, 0.0, 1.5], None, DT);
        w.step(DT);
    }
    near(hero.position[0], 1.5 - 0.31, 0.01);
    near(hero.position[2], 1.5 - 0.31, 0.01);
    assert!(hero.velocity.iter().all(|c| c.abs() < 1e-3), "{hero:?}");
}

#[test]
fn a_character_jumps_rides_and_pushes() {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    let mut hero = Character::new([0.0, 0.9, 0.0], 0.3, 0.6);
    for _ in 0..10 {
        hero.walk(&mut w, [0.0; 3], None, DT);
    }
    hero.walk(&mut w, [0.0; 3], Some(4.0), DT);
    let mut top = 0.0_f32;
    for _ in 0..90 {
        hero.walk(&mut w, [0.0; 3], None, DT);
        top = top.max(hero.position[1] - 0.91);
    }
    near(top, 16.0 / (2.0 * 9.81), 0.05);
    assert!(hero.ground.is_some());

    // A platform carries it.
    let lift = w.add_box([5.0, 0.1, 0.0], [1.0, 0.1, 1.0], 0.0);
    w.state.rigid_bodies[lift].v = [1.0, 0.5, 0.0];
    hero.position = [5.0, 1.12, 0.0];
    hero.velocity = [0.0; 3];
    for _ in 0..120 {
        hero.walk(&mut w, [0.0; 3], None, DT);
        w.step(DT);
    }
    near(hero.position[0], 7.0, 0.1);
    near(hero.position[1], 1.11 + 1.0, 0.03);

    // It pushes a box ahead, but not a heavy one.
    let mut far = [0.0; 2];
    for (k, mass) in [20.0, 5000.0].into_iter().enumerate() {
        let mut w = PhysicsWorld::new();
        w.add_ground(0.0);
        let load = w.add_box([1.0, 0.4, 0.0], [0.4; 3], mass);
        let mut hero = Character::new([0.0, 0.9, 0.0], 0.3, 0.6);
        for _ in 0..120 {
            hero.walk(&mut w, [2.0, 0.0, 0.0], None, DT);
            w.step(DT);
        }
        far[k] = w.state.rigid_bodies[load].x[0] - 1.0;
    }
    assert!(far[0] > 1.5 && far[1] < 0.02, "{far:?}");
}

#[test]
fn a_body_character_walks_stands_on_slopes_and_jumps() {
    for kind in SolverKind::ALL {
        let mut w = world(kind);
        w.add_ground(0.0);
        let mut hero = BodyCharacter::new(&mut w, [0.0, 0.9, 0.0], 0.3, 0.6, 75.0);
        for _ in 0..120 {
            hero.walk(&mut w, [2.0, 0.0, 0.0], None, DT);
            w.step(DT);
        }
        near(w.state.rigid_bodies[hero.body].x[0], 3.95, 0.12);
        hero.walk(&mut w, [0.0; 3], Some(4.0), DT);
        let mut top = 0.0_f32;
        for _ in 0..90 {
            w.step(DT);
            hero.walk(&mut w, [0.0; 3], None, DT);
            top = top.max(w.state.rigid_bodies[hero.body].x[1] - 0.9);
        }
        near(top, 16.0 / (2.0 * 9.81), 0.08);
        // Turned gravity is a slope of 20°. It stands still there.
        w.state.config.gravity = [9.81 * 0.35_f32.sin(), -9.81 * 0.35_f32.cos(), 0.0];
        let start = w.state.rigid_bodies[hero.body].x[0];
        for _ in 0..120 {
            hero.walk(&mut w, [0.0; 3], None, DT);
            w.step(DT);
        }
        near(w.state.rigid_bodies[hero.body].x[0], start, 0.03);
    }
}

fn distance(a: &Pose, b: &Pose) -> f32 {
    let gap = |i: usize| {
        let (p, q) = (a[i].0, b[i].0);
        (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt()
    };
    (0..a.len()).map(gap).fold(0.0, f32::max)
}

#[test]
fn a_ragdoll_falls_limp_and_stays_in_one_piece() {
    for kind in SolverKind::ALL {
        let mut w = world(kind);
        w.add_ground(0.0);
        let figure = Ragdoll::human(&mut w, [0.0, 1.0, 0.0], 1.8);
        w.state.rigid_bodies[figure.bodies[1]].v = [1.0, 0.0, 2.0];
        let mut worst = 0.0_f32;
        for _ in 0..480 {
            w.step(DT);
            for &j in figure.joints.iter().flatten() {
                let p = w.joints()[j].position(&w.state.rigid_bodies);
                worst = worst.max(p[0].abs().max(p[1].abs()).max(p[2].abs()));
            }
        }
        assert!(worst < 0.04, "{kind:?}: joints open by {worst}");
        for (x, _) in figure.pose(&w) {
            assert!((0.0..0.5).contains(&x[1]), "{kind:?}: {x:?}");
        }
        assert!(w.fastest() < 0.3, "{kind:?}: still {} m/s", w.fastest());
    }
}

#[test]
fn a_ragdoll_follows_a_pose_in_three_ways() {
    let mut w = PhysicsWorld::new();
    w.state.config.gravity = [0.0; 3];
    let figure = Ragdoll::human(&mut w, [0.0, 1.0, 0.0], 1.8);
    let start = figure.pose(&w);
    // Let it hang in the air in some other pose, which its joints allow.
    w.state.config.gravity = [2.0, -3.0, 4.0];
    let chest = figure.bodies[1];
    let held = w.state.rigid_bodies[chest].inv_mass;
    w.state.rigid_bodies[chest].inv_mass = 0.0;
    run(&mut w, 1.0);
    let bent = figure.pose(&w);
    w.state.rigid_bodies[chest].inv_mass = held;
    assert!(distance(&start, &bent) > 0.1);

    w.state.config.gravity = [0.0, -9.81, 0.0];
    figure.key(&mut w, &start, DT);
    w.step(DT);
    assert!(distance(&figure.pose(&w), &start) < 1e-3);

    for _ in 0..30 {
        figure.chase(&mut w, &bent, 0.5, DT);
        w.step(DT);
    }
    assert!(distance(&figure.pose(&w), &bent) < 0.02);

    // Motors only know angles, so compare without gravity and relative to the hips.
    w.state.config.gravity = [0.0; 3];
    for b in &mut w.state.rigid_bodies {
        (b.v, b.omega) = ([0.0; 3], [0.0; 3]);
    }
    let spring = Spring::Tuned {
        hertz: 4.0,
        ratio: 1.0,
    };
    figure.drive(&mut w, &start, spring, 500.0);
    run(&mut w, 4.0);
    for &j in figure.joints.iter().flatten() {
        let p = w.joints()[j].position(&w.state.rigid_bodies);
        assert!(p[3..].iter().all(|a| a.abs() < 0.03), "{p:?}");
    }
}

#[test]
fn a_drawn_spine_shares_the_bend_of_the_simulated_one() {
    let up = |y: f32| ([0.0, y, 0.0], [1.0, 0.0, 0.0, 0.0]);
    let chain = |places: Vec<([f32; 3], [f32; 4])>| Skeleton {
        parents: (0..places.len()).map(|i| i.checked_sub(1)).collect(),
        rest: places,
    };
    let fine = chain((0..5).map(|i| up(0.1 * i as f32)).collect());
    let map = SkeletonMap::new(
        fine.clone(),
        chain(vec![up(0.0), up(0.4)]),
        vec![(0, 0), (4, 1)],
    );
    assert!(
        distance(
            &map.to_fine(&vec![up(0.0), up(0.4)], &fine.rest),
            &fine.rest
        ) < 1e-6
    );

    // The chest leans forward by 80 degrees, about a joint halfway up.
    let angle = 80.0_f32.to_radians();
    let turned = [(0.5 * angle).cos(), (0.5 * angle).sin(), 0.0, 0.0];
    let chest = ([0.0, 0.2 + 0.2 * angle.cos(), 0.2 * angle.sin()], turned);
    let pose = map.to_fine(&vec![up(0.0), chest], &fine.rest);
    assert!(distance(&pose[4..].to_vec(), &vec![chest]) < 1e-6);
    let lean = |q: [f32; 4]| 2.0 * q[1].atan2(q[0]);
    for (k, pair) in pose.windows(2).enumerate() {
        let [(a, p), (b, q)] = [pair[0], pair[1]];
        let bend = (lean(q) - lean(p)).to_degrees();
        assert!((0.0..40.0).contains(&bend), "joint {k} bends by {bend}");
        // Only the stretch opens a gap: a kink is shorter than the bow of the row.
        let l = lean(p);
        let tip = [a[0], a[1] + 0.1 * l.cos(), a[2] + 0.1 * l.sin()];
        let gap = (0..3).map(|i| (tip[i] - b[i]).powi(2)).sum::<f32>().sqrt();
        assert!(gap < 0.02, "joint {k} opens by {gap}");
    }
}
