use algorithms::simulation::mpm::{Material, Mpm, Particle};
use algorithms::simulation::mpm3::{Particle3, deform3, stress3};
use algorithms::simulation::mud::{GRAVITY, Mud};

fn soil(friction: f64, cohesion: f64, viscosity: f64, index: f64) -> Mud {
    Mud {
        density: 1700.0,
        friction: friction.to_radians(),
        cohesion,
        viscosity,
        index,
    }
}

#[test]
fn a_layer_moves_as_the_stress_at_each_height_says() {
    for mud in [
        soil(0.0, 200.0, 20.0, 1.0),
        soil(12.0, 150.0, 30.0, 0.5),
        soil(20.0, 0.0, 10.0, 0.8),
    ] {
        let (thickness, angle) = (0.15, 0.45_f64);
        let layer = mud.layer(thickness, angle);
        assert!(layer.speed > 0.0 && layer.plug < thickness);
        // Add up the shear rate from the ground to the surface.
        let steps = 20_000;
        let step = thickness / f64::from(steps);
        let (mut speed, mut flux) = (0.0, 0.0);
        for i in 0..steps {
            let height = (f64::from(i) + 0.5) * step;
            let above = mud.density * GRAVITY * (thickness - height);
            let rate = mud.shear_rate(above * angle.cos(), above * angle.sin());
            speed += rate * step;
            flux += speed * step;
            if i % 997 == 0 {
                let found = layer.speed_at(height);
                assert!((found - speed).abs() < 2e-3 * layer.speed);
            }
        }
        assert!((speed / layer.speed - 1.0).abs() < 1e-3);
        assert!((flux / layer.flux() - 1.0).abs() < 1e-3);
        // At the steepest angle it just stays.
        let edge = mud.steepest(thickness);
        assert!(mud.layer(thickness, edge - 1e-6).speed == 0.0);
        assert!(mud.layer(thickness, edge + 1e-3).speed > 0.0);
    }
}

#[test]
fn more_water_makes_it_weaker_after_the_gaps_are_full() {
    let dry = Mud::with_water(0.0);
    let damp = Mud::with_water(0.15);
    assert_eq!(dry.cohesion, 0.0);
    assert!(damp.cohesion > 1000.0, "a castle stands");
    let wet: Vec<_> = (5..=8)
        .map(|w| Mud::with_water(f64::from(w) / 10.0))
        .collect();
    for pair in wet.windows(2) {
        assert!(pair[0].cohesion > 3.0 * pair[1].cohesion);
        assert!(pair[0].density > pair[1].density && pair[1].friction == 0.0);
    }
    // Without strength, only the weight of the mud that is pushed aside carries.
    let soup = soil(0.0, 0.0, 1.0, 1.0);
    assert!((soup.bears(0.1) - 1700.0 * GRAVITY * 0.1).abs() < 1e-9);
}

/// Particles of mud that get sheared push back with the stress of the formula, in 2D and in 3D.
#[test]
fn particles_of_mud_follow_the_same_law() {
    for mud in [
        soil(0.0, 300.0, 20.0, 1.0),
        soil(0.0, 200.0, 60.0, 0.4),
        soil(25.0, 100.0, 15.0, 0.7),
    ] {
        let material = Material::mud(&mud);
        let (rate, pressed) = (4.0_f32, 0.01_f32);
        let mut flat = Particle::new([0.0; 2], [0.0; 2], 0, material.law);
        let side = (1.0 - pressed).powi(2);
        flat.shape = [side, 0.0, side];
        flat.change = [0.0, rate, 0.0, 0.0];
        let mut solid = Particle3::new([0.0; 3], [0.0; 3], 0, material.law);
        solid.shape = [side, side, side, 0.0, 0.0, 0.0];
        solid.change[1] = rate;
        for _ in 0..4000 {
            material.deform(&mut flat, 0.25e-3);
            deform3(&material, &mut solid, 0.25e-3);
        }
        let rate = f64::from(rate);
        let [xx, xy, yy] = material.stress(&flat).map(f64::from);
        let (sine, cosine) = mud.friction.sin_cos();
        let pressure = -0.5 * (xx + yy);
        let expected =
            mud.cohesion * cosine + pressure * sine + mud.viscosity * rate.powf(mud.index);
        assert!((xy / expected - 1.0).abs() < 0.03, "{xy} for {expected}");

        let [xx, yy, zz, xy, ..] = stress3(&material, &solid).map(f64::from);
        let pressure = -(xx + yy + zz) / 3.0;
        let slope = 2.0 * 3_f64.sqrt() * sine / (3.0 - sine);
        let expected =
            mud.cohesion * cosine + pressure * slope + mud.viscosity * rate.powf(mud.index);
        assert!((xy / expected - 1.0).abs() < 0.03, "{xy} for {expected}");
    }
}

/// A slab on a slope: the material points find the speed of the formula, and stop where it says.
#[test]
fn a_slab_creeps_or_stops() {
    let speed = |mud: &Mud, angle: f32| {
        let mut world = Mpm::new(160, 14, 0.02);
        let number = world.add_material(Material::mud(mud));
        world.sticky = true;
        world.add_block(number, [0.0, 0.0], [3.2, 0.16]);
        let g = GRAVITY as f32;
        world.gravity = [g * angle.sin(), -g * angle.cos()];
        for _ in 0..30 {
            world.advance(1.0 / 60.0);
        }
        let near = |p: &&Particle| (p.place[0] - 1.6).abs() < 0.15 && p.place[1] > 0.12;
        let top: Vec<_> = world.particles.iter().filter(near).collect();
        top.iter().map(|p| p.speed[0]).sum::<f32>() / top.len() as f32
    };
    let mud = soil(0.0, 250.0, 120.0, 1.0);
    let edge = mud.steepest(0.16) as f32;
    let still = speed(&mud, 0.75 * edge);
    let angle = 5.0 * edge;
    let expected = mud.layer(0.16, f64::from(angle)).speed as f32;
    let flowing = speed(&mud, angle);
    assert!(
        still.abs() < 0.03 * expected,
        "{still} below the limit, {expected} above"
    );
    assert!(
        // The walls at both ends hold the solid part on top a little.
        (flowing / expected - 1.0).abs() < 0.12,
        "{flowing}, not {expected}"
    );
}
