use algorithms::simulation::mpm::{Law, Material};
use algorithms::simulation::mpm3::{
    Mpm3, Particle3, Sphere, compose_sym3, deform3, eig_sym3, stress3,
};

#[test]
fn eig_sym3_round_trips_sheared_spd_matrices() {
    let cases = [
        [2.0, 1.5, 1.2, 0.3, -0.2, 0.4],
        [4.0, 2.0, 3.0, -0.9, 0.5, -0.6],
        [1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
    ];
    for sym in cases {
        let (vals, vecs) = eig_sym3(sym);
        let rebuilt = compose_sym3(vals, vecs);
        for (a, b) in sym.iter().zip(rebuilt) {
            assert!((a - b).abs() < 1e-5, "{sym:?} vs {rebuilt:?}");
        }
        // Columns must be orthonormal.
        for c0 in 0..3 {
            for c1 in 0..3 {
                let dot: f32 = (0..3).map(|r| vecs[r][c0] * vecs[r][c1]).sum();
                let want = if c0 == c1 { 1.0 } else { 0.0 };
                assert!((dot - want).abs() < 1e-5, "ortho failed: {dot}");
            }
        }
    }
}

#[test]
fn a_hard_ball_and_the_material_trade_momentum_and_lose_none() {
    let mut world = Mpm3::new(14, 14, 14, 0.06);
    world.gravity = [0.0; 3];
    let jelly = world.add_material(Material::jelly());
    world.add_ball(jelly, [0.3, 0.42, 0.42], 0.12, [1.5, 0.0, 0.0]);
    world.spheres.push(Sphere {
        center: [0.56, 0.44, 0.42],
        radius: 0.1,
        speed: [-1.0, 0.2, 0.0],
        mass: 6.0,
    });
    let (count, before) = (world.particles.len(), world.momentum());
    for _ in 0..12 {
        world.advance(1.0 / 60.0);
    }
    let after = world.momentum();
    for k in 0..3 {
        assert!((before[k] - after[k]).abs() < 0.01, "{before:?} {after:?}");
    }
    // They have met, and the mass on the grid is the one of all particles.
    assert!(world.spheres[0].speed[0] > -0.5);
    let grid: f64 = world.nodes.iter().map(|n| f64::from(n[3])).sum();
    let mass = f64::from(1000.0 * world.volume()) * count as f64;
    assert!((grid / mass - 1.0).abs() < 1e-4);
}

#[test]
fn poured_sand_keeps_its_volume_and_forms_a_heap_as_steep_as_its_friction() {
    let heap = |friction: f32| {
        let mut world = Mpm3::new(20, 12, 20, 0.05);
        world.friction = 0.9;
        let sand = world.add_material(Material {
            law: Law::Sand {
                friction: friction.to_radians(),
            },
            ..Material::sand()
        });
        let surface = |world: &Mpm3, from: f32| {
            let far = |p: &&Particle3| (p.place[0] - 0.5).hypot(p.place[2] - 0.5) - from;
            let ring = world.particles.iter().filter(|p| far(p).abs() < 0.02);
            ring.fold(0.0_f32, |high, p| high.max(p.place[1]))
        };
        for _ in 0..40 {
            let top = surface(&world, 0.0).max(surface(&world, 0.03));
            world.add_ball(sand, [0.5, top + 0.07, 0.5], 0.055, [0.0; 3]);
            for _ in 0..6 {
                world.advance(1.0 / 60.0);
            }
        }
        for _ in 0..40 {
            world.advance(1.0 / 60.0);
        }
        let rings = (0..50).map(|k| 0.01 * (k as f32 + 0.5));
        let below: f32 = rings
            .map(|r| std::f32::consts::TAU * r * 0.01 * surface(&world, r))
            .sum();
        // The slope of the line that fits the side of the heap best.
        let side = [0.04, 0.08, 0.12, 0.16, 0.2].map(|r| (r - 0.12, surface(&world, r)));
        let slope = side.iter().map(|(r, y)| r * y).sum::<f32>()
            / side.iter().map(|(r, _)| r * r).sum::<f32>();
        let rest = world.particles.len() as f32 * world.volume();
        ((-slope).atan().to_degrees(), below / rest)
    };
    let (flat, full) = heap(20.0);
    let (steep, high) = heap(35.0);
    assert!((13.0..22.0).contains(&flat), "{flat}");
    assert!((26.0..37.0).contains(&steep), "{steep}");
    assert!((0.85..1.25).contains(&full) && (0.85..1.25).contains(&high));
}

#[test]
fn a_light_ball_floats_as_deep_as_archimedes_says_and_a_heavy_one_sinks() {
    let radius = 0.12_f32;
    let ball = 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
    let rest = |density: f32| {
        let mut world = Mpm3::new(12, 12, 12, 0.06);
        let water = world.add_material(Material::water());
        world.add_block(water, [0.0; 3], [0.72, 0.3, 0.72]);
        world.spheres.push(Sphere {
            center: [0.36, 0.45, 0.36],
            radius,
            speed: [0.0; 3],
            mass: density * ball,
        });
        for _ in 0..150 {
            world.advance(1.0 / 60.0);
        }
        world.spheres[0].center[1]
    };
    // Half as heavy as water: half of it is below the surface, which rises a bit.
    let level = 0.3 + 0.5 * ball / (0.72 * 0.72);
    let middle = rest(500.0);
    assert!((middle - level).abs() < 0.035, "{middle} and {level}");
    assert!(rest(3000.0) < radius + 0.02);
}

#[test]
fn mpm3_materials_behave_distinctly_in_3d() {
    let run_drop = |mat: Material| {
        let mut w = Mpm3::new(14, 12, 14, 0.05);
        let id = w.add_material(mat);
        w.add_block(id, [0.22, 0.05, 0.22], [0.48, 0.35, 0.48]);
        for _ in 0..55 {
            w.advance(1.0 / 60.0);
        }
        let max_y = w
            .particles
            .iter()
            .fold(0.0_f32, |acc, p| acc.max(p.place[1]));
        let finite = w
            .particles
            .iter()
            .all(|p| p.place.iter().all(|x| x.is_finite()));
        assert!(finite);
        max_y
    };

    let jelly_y = run_drop(Material::jelly());
    let sand_y = run_drop(Material::sand());
    let paste_y = run_drop(Material {
        law: Law::Paste {
            yield_stress: 1200.0,
            viscosity: 30.0,
        },
        ..Material::paste()
    });
    let water_y = run_drop(Material::water());

    assert!(jelly_y > sand_y, "jelly={jelly_y} sand={sand_y}");
    assert!(paste_y > water_y, "paste={paste_y} water={water_y}");
}

#[test]
fn mpm3_snow_hardens_under_compression_and_softens_under_tension() {
    let snow = Material::snow();
    let squeeze = |rate: f32| {
        let mut p = Particle3::new([0.0; 3], [0.0; 3], 0, snow.law);
        p.change = [rate, 0.0, 0.0, 0.0, rate, 0.0, 0.0, 0.0, rate];
        for _ in 0..80 {
            deform3(&snow, &mut p, 0.001);
        }
        p
    };
    let pressed = squeeze(-1.0);
    let pulled = squeeze(1.0);
    assert!(pressed.memory < 0.92 && pulled.memory > 1.08);
    assert!(stress3(&snow, &pressed)[0].abs() > 3.0 * stress3(&snow, &pulled)[0].abs());
}
