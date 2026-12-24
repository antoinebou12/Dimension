//! The JavaScript classes, called from Rust.
#![allow(unused_must_use)]

use geometry::wasm::{Tetrahedra, WasmRemesher, WasmTriMesh};

fn near(a: f32, b: f32, tolerance: f32) {
    assert!((a - b).abs() < tolerance, "{a} is not {b}");
}

#[test]
fn arrays_go_in_and_out() {
    let positions = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let indices = [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
    let mesh = WasmTriMesh::new(&positions, &indices).unwrap();
    assert_eq!(
        (mesh.positions(), mesh.indices()),
        (positions.to_vec(), indices.to_vec())
    );
    near(mesh.volume(), 1.0 / 6.0, 1e-6);
    assert_eq!(mesh.open_edges(), 0);
}

#[test]
fn one_cut_gives_all_results() {
    let cube = WasmTriMesh::cuboid(&[1.0; 3]).unwrap();
    // A quarter turn around Y and a move put the box over one half of the other.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let other = cube
        .turned(&[half, 0.0, half, 0.0])
        .unwrap()
        .moved(&[1.0, 0.0, 0.0])
        .unwrap();
    let cut = cube.cut(&other).unwrap();
    near(cut.union().volume(), 12.0, 1e-3);
    near(cut.intersection().volume(), 4.0, 1e-3);
    near(cut.difference().volume(), 4.0, 1e-3);
    let pieces = cut.sides().len();
    assert_eq!(cut.corners().len(), 3 * pieces);
    let last = *cut.corners().iter().chain(&cut.lines()).max().unwrap() as usize;
    assert!(last < cut.positions().len() / 3);
}

#[test]
fn a_flat_cut_gives_both_sides_and_their_parts() {
    // The plane goes through both sides of the ring, and leaves half of it on each side.
    let ring = WasmTriMesh::ring(1.0, 0.25, 32, 12);
    let [front, back] = &ring.split_by_plane(&[1.0, 0.0, 0.0], 0.0).unwrap()[..] else {
        panic!("there are two sides");
    };
    near(front.volume(), 0.5 * ring.volume(), 1e-3);
    near(back.volume(), 0.5 * ring.volume(), 1e-3);
    // A flat ring that stands on its edge, cut near the bottom, stands on two feet.
    let upright = ring.turned(&[0.5_f32.sqrt(), 0.5_f32.sqrt(), 0.0, 0.0]);
    let upright = upright.unwrap();
    let above = &upright.split_by_plane(&[0.0, 1.0, 0.0], 0.0).unwrap()[0];
    let top = &above.split_by_plane(&[0.0, 1.0, 0.0], 0.5).unwrap();
    assert_eq!(
        (top[0].loose_parts().len(), top[1].loose_parts().len()),
        (1, 2)
    );
}

#[test]
fn voxels_and_tetrahedra_fit_around_a_long_shape() {
    let bar = WasmTriMesh::cuboid(&[2.0, 0.5, 0.5]).unwrap();
    let voxels = bar.voxels(16).unwrap();
    assert_eq!(voxels.size(), [18, 6, 6]);
    let solid = voxels.filled();
    let count = |cells: Vec<u8>| cells.iter().map(|c| usize::from(*c)).sum::<usize>();
    assert!(count(solid.cells()) > count(voxels.cells()));
    assert_eq!(voxels.cells().len(), 18 * 6 * 6);
    assert_eq!(solid.surface().open_edges(), 0);

    let tetrahedra = bar.tetrahedra(16).unwrap();
    near(tetrahedra.volume(), 4.0, 1e-3);
    assert_eq!(tetrahedra.indices().len(), 4 * tetrahedra.quality().len());
    assert_eq!(Tetrahedra::block(1, 1, 1, 1.0).angles().len(), 6);
}

#[test]
fn passes_of_the_remesher_match_the_whole_run() {
    let ball = WasmTriMesh::ball(1.0, 2);
    let mut steps = WasmRemesher::new(&ball, 0.2).unwrap();
    for _ in 0..3 {
        steps.split();
        steps.collapse();
        steps.flip();
        steps.relax();
    }
    let whole = ball.remesh(0.2, 3).unwrap();
    assert_eq!(steps.mesh().positions(), whole.positions());
    for method in ["uniform", "cotangent", "implicit"] {
        assert!(
            whole.smooth(method, 0.5, 3).unwrap().volume() < whole.volume(),
            "{method}"
        );
    }
}
