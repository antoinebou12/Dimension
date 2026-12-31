//! Fluids alone, with rigid bodies and with soft bodies.

use physics::{Flow, Heat, PhysicsWorld};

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

/// Heap of a fluid after 2 s: how high it is, and how far it has spread.
fn heap(flow: Flow, heat: Option<Heat>) -> [f32; 2] {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    w.add_fluid_box([0.0, 0.41, 0.0], [6, 8, 6], 0.1, 1200.0);
    w.state.fluids[0].flow = Some(flow);
    w.state.fluids[0].heat = heat;
    w.state.fluids[0].grip = 1.0;
    run(&mut w, 2.0);
    let far = |p: &physics::Particle| p.x[0].hypot(p.x[2]);
    let mut spread: Vec<f32> = w.state.particles.iter().map(far).collect();
    spread.sort_by(f32::total_cmp);
    [level(&w), spread[spread.len() * 9 / 10]]
}

#[test]
fn a_paste_stands_where_a_liquid_of_the_same_thickness_flows_away() {
    let [low, wide] = heap(Flow::simple(100.0), None);
    let paste = Flow {
        yield_stress: 4000.0,
        thickness: 100.0,
        power: 1.0,
    };
    let [high, narrow] = heap(paste, None);
    assert!(high > 0.55 && high > 1.5 * low, "{high} m and {low} m high");
    assert!(narrow < 0.8 * wide, "{narrow} m and {wide} m wide");
}

#[test]
fn starch_carries_a_quick_foot_and_swallows_a_resting_one() {
    let sink = |speed: f32, seconds: f32| {
        let mut w = tank();
        w.state.fluids[0].flow = Some(Flow {
            yield_stress: 0.0,
            thickness: 60.0,
            power: 2.0,
        });
        run(&mut w, 2.0);
        let top = level(&w);
        let ball = w.add_sphere([0.0, top + 0.16, 0.0], 0.12, 25.0);
        w.state.rigid_bodies[ball].v[1] = -speed;
        run(&mut w, seconds);
        top - w.state.rigid_bodies[ball].x[1]
    };
    let quick = sink(4.0, 0.1);
    let slow = sink(0.0, 3.0);
    assert!(
        quick < 0.12,
        "sank {quick} m in 0.1 s, 0.4 m without resistance"
    );
    assert!(slow > quick + 0.08, "a resting ball only sank {slow} m");
}

#[test]
fn lava_stops_when_it_is_cold() {
    let lava = Flow {
        yield_stress: 100.0,
        thickness: 100.0,
        power: 1.0,
    };
    let heat = |cooling: f32| Heat {
        temperatures: Vec::new(),
        air: 20.0,
        cooling,
        conduction: 1e-3,
        reference: 1200.0,
        decade: 100.0,
    };
    let [_, hot] = heap(lava, Some(heat(0.0)));
    let [_, cold] = heap(lava, Some(heat(2.0)));
    assert!(cold < 0.85 * hot, "{cold} m and {hot} m wide");
}
