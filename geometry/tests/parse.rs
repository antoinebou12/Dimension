//! Models from files. The parse crate gives every triangle three corners of its own.

mod common;

use common::assert_near;
use geometry::{csg_difference, remesh_isotropic, smooth_implicit, TriMesh};
use parse::mesh::Mesh;

/// A box the way a file loader returns it.
fn loaded_box() -> TriMesh {
    let file = Mesh::try_from(TriMesh::cuboid([1.0; 3])).unwrap();
    assert_eq!(file.vertices.len(), 36);
    TriMesh::try_from(&file).unwrap()
}

#[test]
fn a_loaded_model_is_still_a_solid() {
    let mesh = loaded_box();
    assert_eq!((mesh.num_vertices(), mesh.num_triangles()), (36, 12));
    assert!(mesh.is_closed());
    assert_eq!(mesh.welded().num_vertices(), 8);
    assert_near("loaded box", mesh.volume(), 8.0, 1e-5);
}

#[test]
fn a_loaded_model_works_with_the_algorithms() {
    let drill = TriMesh::cylinder(0.5, 3.0, 48);
    let drilled = csg_difference(&loaded_box(), &drill).unwrap();
    assert!(drilled.is_closed());

    let mut even = remesh_isotropic(&loaded_box(), 0.25, 5).unwrap();
    assert!(even.is_closed());
    assert_near("remeshed box", even.volume(), 8.0, 1e-3);

    smooth_implicit(&mut even, 1.0, 1).unwrap();
    assert!(even.is_closed());
    assert!(even.volume() < 8.0);
}

#[test]
fn a_model_with_a_part_of_a_triangle_is_refused() {
    let mut file = Mesh::try_from(TriMesh::cuboid([1.0; 3])).unwrap();
    file.vertices.pop();
    assert!(TriMesh::try_from(&file).is_err());
}
