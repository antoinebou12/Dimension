//! The page relies on the layout and meaning of these traces.

use learn::broadphase::{ENTERED, LEAF, SKIPPED, trace_box_query, trace_ray_query};
use learn::field::Field;
use learn::fluid::{fluid_kernel, fluid_neighbors};
use learn::soft::SoftLab;
use learn::stats::{joint_error, overlap};
use learn::{Bvh, PhysicsWorld};

fn grid_of_boxes() -> Vec<f32> {
    (0..64)
        .flat_map(|i| {
            let (x, y) = ((i % 8) as f32 * 2.0, (i / 8) as f32 * 2.0);
            [x, y, 0.0, x + 1.0, y + 1.0, 1.0]
        })
        .collect()
}

#[test]
fn a_query_reaches_its_items_and_skips_most_of_the_tree() {
    let tree = Bvh::new(&grid_of_boxes(), "sah").unwrap();
    let trace = trace_box_query(&tree, &[0.2, 0.2, 0.2], &[2.8, 0.8, 0.8]).unwrap();
    let nodes = tree.tree().nodes();
    let mut found = Vec::new();
    for step in trace.as_chunks::<2>().0 {
        let node = nodes[step[0] as usize];
        assert!([SKIPPED, ENTERED, LEAF].contains(&step[1]));
        if step[1] == LEAF {
            let range = node.first as usize..(node.first + node.count) as usize;
            found.extend(tree.tree().items()[range].iter().map(|(id, _)| *id));
        }
    }
    for id in tree.query(&[0.2, 0.2, 0.2], &[2.8, 0.8, 0.8]).unwrap() {
        assert!(found.contains(&id), "item {id} was not reached");
    }
    assert!(
        trace.len() / 2 < nodes.len() / 2,
        "{} tests",
        trace.len() / 2
    );

    let miss = trace_ray_query(&tree, &[0.0, 0.0, 9.0], &[1.0, 0.0, 0.0]).unwrap();
    assert_eq!(miss, [0, SKIPPED], "a miss ends at the root");
}

#[test]
fn a_march_stops_on_the_surface() {
    for kind in ["union", "smooth", "difference", "rounded", "ring"] {
        let field = Field::new(kind, 0.5, 0.6, 0.2).unwrap();
        let march = field
            .march(&[-3.0, 0.05, 0.0], &[1.0, 0.0, 0.0], 200)
            .unwrap();
        assert_eq!(march.len() % 4, 0);
        assert!(march.last().unwrap().abs() < 2e-3, "{kind}: {march:?}");
        assert_eq!(field.slice(16, 8, 2.0).len(), 16 * 8);
    }
}

#[test]
fn a_finer_grid_is_closer_to_the_exact_field() {
    let exact = Field::new("smooth", 0.5, 0.6, 0.3).unwrap();
    let error = |resolution| {
        let grid = exact.grid(resolution).unwrap();
        let pairs = exact
            .slice(40, 40, 1.9)
            .into_iter()
            .zip(grid.slice(40, 40, 1.9));
        pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    };
    let (coarse, fine) = (error(9), error(65));
    assert!(fine < 0.03 && fine < 0.3 * coarse, "{coarse} {fine}");
}

#[test]
fn a_render_shows_the_shape_and_the_background() {
    let field = Field::new("ring", 0.0, 0.0, 0.0).unwrap();
    let image = field.render(60, 40, 0.4, -0.7);
    assert_eq!(image.len(), 2 * 60 * 40);
    let hits = image.as_chunks::<2>().0.iter().filter(|p| p[0] > 0).count();
    assert!((200..1800).contains(&hits), "{hits} pixels");
}

#[test]
fn neighbor_weights_add_up_to_the_density() {
    let mut world = PhysicsWorld::new();
    let fluid = world
        .add_fluid_box(&[0.0; 3], &[6, 6, 6], 0.1, 1000.0)
        .unwrap();
    let density = world.fluid_densities(fluid).unwrap();
    let near = fluid_neighbors(&world, fluid, 100).unwrap();
    let sum: f32 = near.as_chunks::<3>().0.iter().map(|n| n[2]).sum();
    assert!((sum - density[100]).abs() < 1e-3, "{sum} {}", density[100]);
    let kernel = fluid_kernel(&world, fluid, 11).unwrap();
    assert_eq!(kernel.len(), 33);
    assert!(kernel[31].abs() < 1e-6, "zero at the radius");
}

#[test]
fn soft_solvers_lower_the_residual_from_every_pose() {
    for pose in ["bend", "twist", "stretch", "squash", "noise"] {
        for (solver, limit) in [("vbd", 0.05), ("neural", 0.05)] {
            let mut lab = SoftLab::new(solver, 5e4, 1.0 / 60.0, pose).unwrap();
            let before = lab.residual();
            lab.iterate(25);
            let after = lab.residual();
            assert!(
                after < limit * before,
                "{solver} {pose}: {before} to {after}"
            );
            assert!(lab.positions().iter().all(|c| c.is_finite()));
        }
    }
}

#[test]
fn looking_into_the_network_does_not_change_the_result() {
    let run = |look: bool| {
        let mut lab = SoftLab::new("neural", 5e4, 1.0 / 60.0, "twist").unwrap();
        for _ in 0..5 {
            if look {
                let view = lab.neural();
                assert_eq!(view.mixed().len(), view.encoded().len());
                assert_eq!(view.inputs().len() / 9, view.direction().len() / 3);
                assert!(view.step_length().iter().all(|s| *s > 0.0));
            }
            lab.iterate(1);
        }
        lab.positions()
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn errors_are_measured_at_joints_and_contacts() {
    let mut world = PhysicsWorld::new();
    let a = world.add_box(&[0.0; 3], &[0.5; 3], 1.0).unwrap();
    let b = world.add_box(&[2.0, 0.0, 0.0], &[0.5; 3], 1.0).unwrap();
    world.add_ball_joint(a, b, &[1.0, 0.0, 0.0]).unwrap();
    assert!(joint_error(&world) < 1e-6);
    world.set_position(b, &[2.0, 0.3, 0.0]).unwrap();
    assert!((joint_error(&world) - 0.3).abs() < 1e-5);

    let mut world = PhysicsWorld::new();
    world.set_gravity(&[0.0; 3]).unwrap();
    for x in [0.0, 0.8] {
        world.add_box(&[x, 0.0, 0.0], &[0.5; 3], 1.0).unwrap();
    }
    world.step(1e-4).unwrap();
    assert!((overlap(&world) - 0.2).abs() < 5e-3, "{}", overlap(&world));
}

/// Middle of the free end of the beam, which has 7 × 3 × 3 vertices.
const TIP: usize = 34;

#[test]
fn a_beam_swings_with_every_solver_and_stays_whole() {
    for solver in ["vbd", "xpbd", "neural"] {
        let mut lab = SoftLab::new(solver, 2e5, 1.0 / 60.0, "bend").unwrap();
        let height = |lab: &SoftLab| lab.positions()[3 * TIP + 1];
        let (mut low, mut high) = (height(&lab), height(&lab));
        for frame in 0..180 {
            lab.advance(1, 2, 8);
            let y = height(&lab);
            assert!(
                y.is_finite() && y.abs() < 1.3,
                "{solver}, frame {frame}: {y}"
            );
            (low, high) = (low.min(y), high.max(y));
        }
        assert!(high - low > 0.2, "{solver} moved only {} m", high - low);
    }
}

#[test]
fn a_held_vertex_goes_to_its_target_and_is_free_again_afterwards() {
    for solver in ["vbd", "xpbd", "neural"] {
        let mut lab = SoftLab::new(solver, 2e5, 1.0 / 60.0, "bend").unwrap();
        let target = [0.5, 0.45, 0.1];
        lab.hold(TIP, &target).unwrap();
        lab.advance(40, 2, 8);
        let at = &lab.positions()[3 * TIP..3 * TIP + 3];
        for (a, t) in at.iter().zip(target) {
            assert!((a - t).abs() < 1e-3, "{solver}: {at:?}");
        }
        lab.release();
        lab.advance(30, 2, 8);
        let y = lab.positions()[3 * TIP + 1];
        assert!(y < 0.4, "{solver} stays at {y}");
        assert!(
            lab.positions()
                .iter()
                .all(|c| c.is_finite() && c.abs() < 3.0),
            "{solver}"
        );
    }
}
