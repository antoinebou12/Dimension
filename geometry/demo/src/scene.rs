//! Geometry demo scene: primitives and mesh-derived shapes.

use geometry::TetMesh;
use render::demo::SHAPE_COLORS;
use render::scene::{Primitive, Primitive3D, Transform, World};

/// Shows all shapes, from the front and a bit above.
pub fn look_at_scene(camera: &mut render::backend::Camera) {
    camera.set_orbit(0.5, 0.4, 2.4, [0.0, 0.0, -0.2]);
}

/// Builds the geometry demo scene: cube, tetrahedron, sphere.
pub fn build_geometry_scene(world: &mut World) {
    let (_, _tet_mesh) = TetMesh::tetrahedralize_grid(1, 1, 1, 0.5, false);
    let root = world.root_entity();

    let e1 = world.spawn(root);
    world.set_primitive(e1, Primitive::ThreeD(Primitive3D::Cube));
    world.set_transform(
        e1,
        Transform {
            position: [-0.6, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            rotation_quat: None,
            scale: [0.3, 0.3, 0.3],
        },
    );
    world.set_color(e1, SHAPE_COLORS[0]);

    let e2 = world.spawn(root);
    world.set_primitive(e2, Primitive::ThreeD(Primitive3D::Tetrahedron));
    world.set_transform(
        e2,
        Transform {
            position: [0.6, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            rotation_quat: None,
            scale: [0.4, 0.4, 0.4],
        },
    );
    world.set_color(e2, SHAPE_COLORS[1]);

    let e3 = world.spawn(root);
    world.set_primitive(e3, Primitive::ThreeD(Primitive3D::Sphere));
    world.set_transform(
        e3,
        Transform {
            position: [0.0, 0.0, -0.8],
            rotation: [0.0, 0.0, 0.0],
            rotation_quat: None,
            scale: [0.25, 0.25, 0.25],
        },
    );
    world.set_color(e3, SHAPE_COLORS[2]);
}
