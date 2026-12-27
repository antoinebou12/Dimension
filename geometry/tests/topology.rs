//! Topology must not change with the mesh or with bending, and loops must really go around holes.

use collision::Aabb;
use geometry::topology::{angle_defects, tighten, Topology, TreeCotree};
use geometry::{csg_difference, isosurface, split_by_plane, GeometryError, TriMesh};
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

fn of(mesh: &TriMesh) -> Topology {
    Topology::of(mesh).unwrap()
}

/// A band around the origin with some half turns in it.
fn strip(along: u32, half_turns: u32) -> TriMesh {
    let across = 4;
    let place = |i: u32, j: u32| {
        let t = std::f32::consts::TAU * i as f32 / along as f32;
        let s = 0.3 * (2.0 * j as f32 / across as f32 - 1.0);
        let (sin, cos) = (0.5 * half_turns as f32 * t).sin_cos();
        let far = 1.0 + s * cos;
        [far * t.cos(), s * sin, far * t.sin()]
    };
    let at = |i: u32, j: u32| {
        // After a full round, an odd number of half turns has swapped both borders.
        let (i, j) = match i == along {
            true if half_turns % 2 == 1 => (0, across - j),
            true => (0, j),
            false => (i, j),
        };
        i * (across + 1) + j
    };
    let mut mesh = TriMesh::new();
    for i in 0..along {
        mesh.positions.extend((0..=across).map(|j| place(i, j)));
        for j in 0..across {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            mesh.indices.extend([[a, b, c], [a, c, d]]);
        }
    }
    mesh
}

/// A flat plate with round holes, as the surface of a solid.
fn plate(holes: usize) -> TriMesh {
    let bounds = Aabb::new([-0.6, -0.7, -0.35], [holes as f32 + 0.6, 0.7, 0.35]);
    isosurface(&bounds, [12 * (holes + 1), 14, 9], |p| {
        let center = p[0].round().clamp(0.0, holes.max(1) as f32 - 1.0);
        let along = p[0].clamp(0.0, holes.max(1) as f32 - 1.0);
        let outside = (p[0] - along).hypot(p[1]) - 0.5;
        let hole = match holes {
            0 => f32::MIN,
            _ => 0.25 - (p[0] - center).hypot(p[1]),
        };
        outside.max(p[2].abs() - 0.2).max(hole)
    })
}

#[test]
fn the_characteristic_does_not_depend_on_the_mesh() {
    for n in 0..4 {
        let ball = of(&TriMesh::icosphere(1.0, n));
        assert_eq!((ball.euler_characteristic(), ball.genus()), (2, 0));
    }
    let cube = of(&TriMesh::cuboid([1.0; 3]));
    assert_eq!((cube.vertices, cube.edges, cube.faces), (8, 18, 12));
    for (around, tube) in [(3, 3), (9, 4), (50, 20)] {
        let ring = of(&TriMesh::torus(1.0, 0.4, around, tube));
        assert_eq!((ring.euler_characteristic(), ring.genus()), (0, 1));
    }
}

#[test]
fn it_counts_holes_borders_and_sides() {
    for holes in 0..5 {
        let found = of(&plate(holes));
        assert_eq!(found.genus(), holes);
        assert_eq!((found.parts, found.borders), (1, 0));
        assert!(found.two_sided);
    }
    let band = of(&strip(20, 0));
    assert_eq!((band.borders, band.two_sided, band.genus()), (2, true, 0));
    let mobius = of(&strip(20, 1));
    assert_eq!(
        (mobius.borders, mobius.two_sided, mobius.genus()),
        (1, false, 1)
    );
    let full_turn = of(&strip(20, 2));
    assert_eq!((full_turn.borders, full_turn.two_sided), (2, true));
}

#[test]
fn neighbors_may_be_turned_differently() {
    let mut ball = TriMesh::icosphere(1.0, 1);
    for t in ball.indices.iter_mut().step_by(3) {
        t.swap(1, 2);
    }
    let found = of(&ball);
    assert!(found.two_sided);
    assert_eq!((found.genus(), found.borders), (0, 0));
}

#[test]
fn parts_that_touch_in_a_point_stay_apart() {
    let mut two = TriMesh::cuboid([0.5; 3]);
    let other = two.map_positions(|p| p.map(|c| c + 1.0));
    let first = two.positions.len() as u32;
    two.positions.extend(other.positions);
    two.indices
        .extend(other.indices.iter().map(|t| t.map(|v| v + first)));
    assert_eq!(two.welded().positions.len(), 15);
    let found = of(&two);
    assert_eq!((found.parts, found.vertices), (2, 16));
    assert_eq!((found.genus(), found.borders), (0, 0));
}

#[test]
fn bad_meshes_are_errors() {
    let empty = Topology::of(&TriMesh::new());
    assert!(matches!(empty, Err(GeometryError::EmptyInput)));
    let mut fin = TriMesh::cuboid([1.0; 3]);
    let [a, b, _] = fin.indices[0];
    fin.positions.push([3.0; 3]);
    fin.indices.push([a, b, fin.positions.len() as u32 - 1]);
    let fin = Topology::of(&fin);
    assert!(matches!(fin, Err(GeometryError::NonManifold(_))));
    let ball = TriMesh::icosphere(1.0, 1);
    assert!(TreeCotree::new(&ball, 100_000).is_err());
}

#[test]
fn one_cut_through_a_ring_leaves_a_ball() {
    let ring = TriMesh::torus(1.0, 0.3, 40, 16);
    let saw = TriMesh::cuboid([0.05, 0.6, 0.6]);
    let saw = saw.map_positions(|p| [p[0] + 0.01, p[1], p[2] + 1.0]);
    let cut = of(&csg_difference(&ring, &saw).unwrap());
    assert_eq!((cut.parts, cut.genus(), cut.borders), (1, 0, 0));
    let [half, _] = split_by_plane(&ring, [1.0, 0.0, 0.0], 0.01).unwrap();
    assert_eq!((of(&half).parts, of(&half).genus()), (1, 0));
}

/// The surface without the triangles along a loop would still be connected if the loop goes around
/// a hole. Cutting along a loop that can shrink always cuts something off.
fn holds_together_without(mesh: &TriMesh, line: &[u32]) -> bool {
    let mesh = mesh.welded();
    let next = line.iter().cycle().skip(1);
    let cut: HashSet<[u32; 2]> = line
        .iter()
        .zip(next)
        .map(|(a, b)| [*a.min(b), *a.max(b)])
        .collect();
    let sides = |t: [u32; 3]| {
        let ends = [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]];
        ends.map(|[a, b]| [a.min(b), a.max(b)])
    };
    let mut beside: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    for (f, t) in mesh.indices.iter().enumerate() {
        for side in sides(*t).into_iter().filter(|side| !cut.contains(side)) {
            beside.entry(side).or_default().push(f);
        }
    }
    let mut reached = vec![false; mesh.indices.len()];
    let mut queue = vec![0];
    reached[0] = true;
    while let Some(f) = queue.pop() {
        for g in sides(mesh.indices[f])
            .iter()
            .filter_map(|side| beside.get(side))
            .flatten()
        {
            if !std::mem::replace(&mut reached[*g], true) {
                queue.push(*g);
            }
        }
    }
    reached.iter().all(|r| *r)
}

#[test]
fn every_hole_has_two_loops_that_cannot_shrink() {
    for holes in 0..4 {
        let mesh = plate(holes);
        let found = TreeCotree::new(&mesh, 0).unwrap();
        assert_eq!(found.loops.len(), 2 * holes);
        let welded = mesh.welded();
        assert_eq!(found.tree.len(), welded.positions.len() - 1);
        assert_eq!(found.cotree.len(), welded.indices.len() - 1);
        let all = found.tree.len() + found.cotree.len() + found.left.len();
        assert_eq!(all, of(&mesh).edges, "each edge has one role");
        for line in &found.loops {
            let once: HashSet<_> = line.iter().collect();
            assert_eq!(once.len(), line.len(), "a loop does not cross itself");
            assert!(holds_together_without(&mesh, line));
        }
    }
}

#[test]
fn loops_on_a_ring_are_as_short_as_possible() {
    let ring = TriMesh::torus(1.0, 0.3, 60, 24);
    let vertices = ring.welded().positions;
    // A vertex on the inside, where both ways around are the shortest.
    let far = |p: &[f32; 3]| p[0].hypot(p[2]);
    let start = (0..vertices.len())
        .min_by(|a, b| far(&vertices[*a]).total_cmp(&far(&vertices[*b])))
        .unwrap();
    let found = TreeCotree::new(&ring, start).unwrap();
    let best = TAU * 0.3 + TAU * 0.7;
    assert!((found.length(&ring) / best - 1.0).abs() < 0.01);
}

#[test]
fn borders_have_loops_too() {
    let loops = |mesh: &TriMesh| TreeCotree::new(mesh, 0).unwrap().loops.len();
    assert_eq!(loops(&strip(20, 0)), 1);
    assert_eq!(loops(&strip(20, 1)), 1);
}

#[test]
fn bending_moves_the_angles_but_not_their_sum() {
    let ring = TriMesh::torus(1.0, 0.4, 40, 20);
    let bent = ring.map_positions(|[x, y, z]| {
        [
            x + 0.3 * (3.0 * y).sin(),
            y * (1.0 + 0.5 * x),
            z + 0.2 * (2.0 * x).cos(),
        ]
    });
    let meshes = [
        TriMesh::icosphere(1.0, 3),
        TriMesh::cuboid([1.0, 2.0, 0.5]),
        ring,
        bent,
        plate(3),
        strip(30, 0),
        strip(30, 1),
    ];
    for mesh in meshes {
        let sum: f64 = angle_defects(&mesh).unwrap().iter().sum();
        let expected = TAU * of(&mesh).euler_characteristic() as f64;
        assert!((sum - expected).abs() < 1e-3, "{sum} is not {expected}");
    }
}

fn ring_field([x, y, z]: [f64; 3]) -> f64 {
    (x.hypot(z) - 1.0).hypot(y) - 0.4
}

/// A band that goes around the tube and around the hole some number of times. It does not start in
/// balance on the outer rim, or it would never slip off.
fn band(tube: f64, hole: f64) -> Vec<[f64; 3]> {
    (0..90)
        .map(|i| {
            let t = TAU * f64::from(i) / 90.0;
            let (a, b) = (
                0.4 + tube * t + 0.5 * (3.0 * t).sin(),
                hole * t + 0.3 * (2.0 * t).cos(),
            );
            let far = 1.0 + 0.4 * a.cos();
            [far * b.cos(), 0.4 * a.sin(), far * b.sin()]
        })
        .collect()
}

fn length(band: &[[f64; 3]]) -> f64 {
    let next = band.iter().cycle().skip(1);
    band.iter()
        .zip(next)
        .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt())
        .sum()
}

#[test]
fn a_band_only_shrinks_if_no_hole_is_in_the_way() {
    // Neither around the tube nor around the hole: nothing holds it.
    let mut free = band(0.0, 0.0);
    tighten(&mut free, ring_field, 6000);
    assert!(length(&free) < 1e-3, "{}", length(&free));
    // Around the tube, and around the inside of the hole.
    let mut tube = band(1.0, 0.0);
    tighten(&mut tube, ring_field, 6000);
    assert!((length(&tube) - TAU * 0.4).abs() < 0.01);
    let mut hole = band(0.0, 1.0);
    tighten(&mut hole, ring_field, 6000);
    assert!((length(&hole) - TAU * 0.6).abs() < 0.01);
    for p in tube.iter().chain(&hole) {
        assert!(ring_field(*p).abs() < 1e-6, "the band stays on the ring");
    }
}
