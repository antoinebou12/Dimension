use algorithms::simulation::mpm::{Law, Material};
use algorithms::simulation::mpm3::{Mpm3, Particle3, compose_sym3, deform3, eig_sym3, stress3};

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
fn mpm3_conserves_mass_and_momentum_without_gravity() {
    let mut world = Mpm3::new(14, 14, 14, 0.06);
    world.gravity = [0.0; 3];
    let jelly = world.add_material(Material::jelly());
    world.add_ball(jelly, [0.3, 0.42, 0.42], 0.12, [1.5, 0.0, 0.0]);
    world.add_ball(jelly, [0.56, 0.44, 0.42], 0.12, [-1.0, 0.2, 0.0]);

    let vol = world.volume();
    let total_momentum = |w: &Mpm3| {
        let mut p_sum = [0.0_f64; 3];
        for p in &w.particles {
            let m = f64::from(w.materials()[p.material].density * vol);
            for k in 0..3 {
                p_sum[k] += m * f64::from(p.speed[k]);
            }
        }
        p_sum
    };

    let before = total_momentum(&world);
    for _ in 0..10 {
        world.advance(1.0 / 60.0);
    }
    let after = total_momentum(&world);
    for k in 0..3 {
        assert!(
            (before[k] - after[k]).abs() < 5e-3 * before[0].abs().max(1.0),
            "axis {k}: {before:?} vs {after:?}"
        );
    }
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
