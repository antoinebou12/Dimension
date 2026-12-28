use algorithms::shapes::decimation::{DecimationShape, Quadric, build_shape, simplify_qem};

#[test]
fn plane_quadric_is_zero_on_plane_and_positive_off_plane() {
    let q = Quadric::from_plane(0.0, 0.0, 1.0, -2.0);
    assert!(q.eval([3.0, -4.0, 2.0]) < 1e-12);
    assert!((q.eval([0.0, 0.0, 5.0]) - 9.0).abs() < 1e-12);
}

#[test]
fn qem_simplifies_all_built_in_shapes_cleanly() {
    for shape in [
        DecimationShape::Icosphere,
        DecimationShape::Torus,
        DecimationShape::BumpySphere,
    ] {
        let mesh = build_shape(shape);
        let orig = mesh.triangles.len();
        let target = orig / 2;
        let res = simplify_qem(&mesh, target);
        assert!(
            res.collapses > 10,
            "{shape:?} barely collapsed: {}",
            res.collapses
        );
        assert!(
            res.mesh.triangles.len() <= orig - 20,
            "{shape:?} failed to shrink"
        );
        assert!(res.total_error.is_finite() && res.total_error >= 0.0);
        for &[a, b, c] in &res.mesh.triangles {
            assert!(a < res.mesh.vertices.len());
            assert!(b < res.mesh.vertices.len());
            assert!(c < res.mesh.vertices.len());
            assert!(a != b && b != c && c != a);
        }
    }
}
