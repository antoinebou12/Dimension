//! What the page about topology shows must be true: the shapes have the holes that the page names,
//! and a mug can become a ring without tearing.

use geometry::topology::Topology;
use geometry::wasm::WasmTriMesh;
use learn::topology::{
    RubberBand, SurfaceTrees, bent, missing_angles, mug_to_ring, topology_shape,
};
use std::f64::consts::TAU;

fn of(mesh: &WasmTriMesh) -> Topology {
    Topology::of(mesh.mesh()).unwrap()
}

/// Names with the numbers of holes and borders, and whether there are two sides.
const SHAPES: [(&str, usize, usize, bool); 8] = [
    ("ball", 0, 0, true),
    ("cube", 0, 0, true),
    ("ring", 1, 0, true),
    ("mug", 1, 0, true),
    ("two", 2, 0, true),
    ("three", 3, 0, true),
    ("band", 0, 2, true),
    ("mobius", 1, 1, false),
];

#[test]
fn every_shape_keeps_its_holes_at_every_detail() {
    for (name, holes, borders, two_sided) in SHAPES {
        let mut before = 0;
        for detail in 0..5 {
            let mesh = topology_shape(name, detail).unwrap();
            let found = of(&mesh);
            assert_eq!(found.parts, 1, "{name} {detail}");
            assert_eq!(found.genus(), holes, "{name} {detail}");
            assert_eq!(found.borders, borders, "{name} {detail}");
            assert_eq!(found.two_sided, two_sided, "{name} {detail}");
            assert!(found.faces > before, "{name} {detail}: {}", found.faces);
            before = found.faces;
            // A click on a corner finds the same corner in the trees.
            let count = mesh.mesh().positions.len();
            assert!(name == "cube" || count == found.vertices, "{name} {detail}");
            // The outside is outside.
            assert!(borders > 0 || mesh.volume() > 0.0, "{name} {detail}");
        }
    }
}

#[test]
fn a_mug_becomes_a_ring_without_tearing() {
    for step in 0..=100 {
        let found = of(&mug_to_ring(step as f32 / 100.0));
        assert_eq!(
            (found.genus(), found.parts, found.borders),
            (1, 1, 0),
            "step {step}"
        );
    }
}

#[test]
fn the_missing_angles_always_add_up() {
    for (name, ..) in SHAPES {
        let mesh = topology_shape(name, 2).unwrap();
        let expected = TAU * of(&mesh).euler_characteristic() as f64;
        for amount in [0.0, 0.5, 1.0] {
            let found = missing_angles(&bent(&mesh, amount)).unwrap();
            assert!((found[0] - expected).abs() < 1e-3, "{name}: {}", found[0]);
            assert!((found[0] - found[1] - found[2]).abs() < 1e-9);
        }
    }
    let cube = missing_angles(&topology_shape("cube", 1).unwrap()).unwrap();
    let corners = cube[3..].iter().filter(|m| **m > 1.0);
    assert!(corners.clone().all(|m| (m - TAU / 4.0).abs() < 1e-6));
    assert_eq!(corners.count(), 24, "three sides meet at each of 8 corners");
}

#[test]
fn there_are_two_loops_for_each_hole() {
    for (name, holes, ..) in &SHAPES[..6] {
        let mesh = topology_shape(name, 1).unwrap();
        let trees = SurfaceTrees::new(&mesh, 0).unwrap();
        assert_eq!(trees.loops(), 2 * holes, "{name}");
        assert_eq!(trees.left().len(), 6 * trees.loops(), "{name}");
        let found = of(&mesh);
        assert_eq!(trees.tree().len(), 6 * (found.vertices - 1), "{name}");
        assert_eq!(trees.cotree().len(), 9 * (found.faces - 1), "{name}");
        for i in 0..trees.loops() {
            assert!(trees.loop_points(i).len() >= 9, "{name}");
        }
    }
}

#[test]
fn bands_shrink_until_a_hole_stops_them() {
    let run = |shape, around, through| {
        let mut band = RubberBand::new(shape, around, through).unwrap();
        for _ in 0..8 {
            band.tighten(2000);
        }
        band.length()
    };
    assert!(run("ball", 0, 1) < 0.01);
    assert!(run("ring", 0, 0) < 0.01);
    assert!((run("ring", 1, 0) - TAU * 0.36).abs() < 0.02);
    assert!((run("ring", 0, 1) - TAU * 0.54).abs() < 0.02);
    // Around both: longer than each alone, and shorter than both together.
    let both = run("ring", 1, 1);
    assert!(both > TAU * 0.55 && both < TAU * 0.9, "{both}");
}

#[test]
fn a_held_point_stays() {
    let mut band = RubberBand::new("ring", 1, 0).unwrap();
    band.hold(5, &[0.0, 0.0, 1.26]).unwrap();
    band.tighten(500);
    let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let point = band.points()[15..18].to_vec();
    assert!(near(point[0], 0.0) && near(point[1], 0.0) && near(point[2], 1.26));
    let held = band.length();
    band.release();
    band.tighten(2000);
    assert!(band.length() < held);
}
