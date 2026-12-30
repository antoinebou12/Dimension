//! Fluids alone, with rigid bodies and with soft bodies.

use physics::PhysicsWorld;

const DT: f32 = 1.0 / 60.0;
const WATER: f32 = 1000.0;

fn run(world: &mut PhysicsWorld, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        world.step(DT);
    }
}

/// A tank with a square floor of 0.8 m, filled about 0.4 m high.
fn tank() -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.add_container([0.0, 1.0, 0.0], [0.4, 1.0, 0.4]);
    w.add_fluid_box([0.0, 0.26, 0.0], [10, 6, 10], 0.08, WATER);
    w
}

/// Height below which 95 % of the fluid lies.
fn level(w: &PhysicsWorld) -> f32 {
    let mut heights: Vec<f32> = w.state.particles[w.state.fluids[0].range()]
        .iter()
        .map(|p| p.x[1])
        .collect();
    heights.sort_by(f32::total_cmp);
    heights[heights.len() * 95 / 100]
}

#[test]
fn water_keeps_its_volume_and_calms_down() {
    let mut w = tank();
    run(&mut w, 5.0);
    let water = &w.state.particles[w.state.fluids[0].range()];
    for p in water {
        assert!(
            p.x[0].abs() < 0.41 && p.x[2].abs() < 0.41 && p.x[1] > -0.01,
            "leaked to {:?}",
            p.x
        );
    }
    let densities = w.state.fluids[0].densities(&w.state.particles);
    let densest = densities.iter().fold(0.0_f32, |m, d| m.max(*d));
    assert!(densest < 1.15, "compressed to {densest}");
    // 600 particles of (8 cm)³ on 0.64 m² stand 0.48 m high.
    assert!((level(&w) - 0.45).abs() < 0.08, "level {}", level(&w));
    let speed = (2.0 * w.state.kinetic_energy() / (600.0 * WATER * 0.08_f32.powi(3))).sqrt();
    assert!(speed < 0.1, "mean speed {speed}");
}

#[test]
fn a_falling_drop_of_water_keeps_its_momentum() {
    let mut w = PhysicsWorld::new();
    w.add_fluid_box([0.0; 3], [6, 6, 6], 0.1, WATER);
    run(&mut w, 1.0);
    let mass = 216.0;
    let [x, y, z] = w.state.linear_momentum().map(|p| p / mass);
    assert!(
        (y + 9.81).abs() < 0.02 && x.abs() < 0.01 && z.abs() < 0.01,
        "{:?}",
        [x, y, z]
    );
}

#[test]
fn light_bodies_float_and_heavy_ones_sink() {
    let float = |density: f32| {
        let mut w = tank();
        let side = 0.24_f32;
        let body = w.add_box([0.0, 0.7, 0.0], [0.5 * side; 3], density * side.powi(3));
        run(&mut w, 6.0);
        let below = w.state.rigid_bodies[body].x[1] - 0.5 * side;
        // Share of the body under the water level, from its lower side.
        ((level(&w) - below) / side, below)
    };
    let (light, _) = float(250.0);
    let (half, _) = float(500.0);
    let (_, bottom) = float(3000.0);
    assert!(
        light > 0.0 && light < 0.6,
        "light body is {light} under water"
    );
    assert!(
        half > light && half < 1.0,
        "half as heavy as water: {half} under water"
    );
    // One layer of particles (8 cm) may stay trapped below it.
    assert!(
        bottom < 0.085,
        "heavy body stopped {bottom} m above the floor"
    );
}

#[test]
fn a_soft_body_floats_too() {
    let mut w = tank();
    let jelly = w.add_soft_box([0.0, 0.8, 0.0], [2, 2, 2], 0.12, 300.0, 3e4, 0.3);
    run(&mut w, 5.0);
    let body = &w.state.soft_bodies[jelly];
    let vertices = &w.state.particles[body.particle_offset..][..body.num_vertices];
    let center = vertices.iter().map(|p| p.x[1]).sum::<f32>() / vertices.len() as f32;
    assert!(center > 0.35, "jelly sank to {center}");
}

#[test]
fn honey_flows_slower_than_water() {
    let spread = |viscosity: f32| {
        let mut w = PhysicsWorld::new();
        w.add_ground(0.0);
        w.add_fluid_box([0.0, 0.4, 0.0], [6, 8, 6], 0.1, WATER);
        w.state.fluids[0].viscosity = viscosity;
        run(&mut w, 1.0);
        let n = w.state.particles.len() as f32;
        w.state
            .particles
            .iter()
            .map(|p| p.x[0].hypot(p.x[2]))
            .sum::<f32>()
            / n
    };
    let (water, honey) = (spread(0.01), spread(0.6));
    assert!(honey < 0.8 * water, "honey {honey} m, water {water} m");
}

#[test]
fn the_neighbors_of_a_particle_add_up_to_its_density() {
    let mut w = PhysicsWorld::new();
    w.add_soft_box([5.0, 0.0, 0.0], [1, 1, 1], 0.1, WATER, 1e4, 0.3);
    w.add_fluid_box([0.0; 3], [6, 6, 6], 0.1, WATER);
    w.step(1.0 / 60.0);
    let fluid = &w.state.fluids[0];
    let densities = fluid.densities(&w.state.particles);
    for (index, density) in fluid.range().zip(densities) {
        let near = fluid.neighbors(&w.state.particles, index);
        assert!(near.contains(&(index, 0.0, fluid.kernel(0.0).0)));
        let sum: f32 = near.iter().map(|(_, _, weight)| weight).sum();
        assert!((sum - density).abs() < 1e-4, "{sum} {density}");
        assert!(
            near.iter()
                .all(|(i, r, _)| fluid.range().contains(i) && *r < fluid.kernel_radius())
        );
    }
}
