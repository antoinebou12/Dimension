//! Geometry demo scene: primitives and mesh-derived shapes.

use geometry::TetMesh;
use render::cull::primitive_aabb;
use render::demo::SHAPE_COLORS;
use render::scene::{Primitive, Primitive3D, Transform, World};
use render::{Engine, Ground};

/// Puts the shapes on a stone floor and shows all of them, from the front and a bit above.
pub fn set_stage(engine: &mut Engine) {
    engine.ground = Some(Ground::new(0.0, 1.4, "Cobblestones"));
    let camera = engine.camera_mut();
    camera.set_orbit(0.5, 0.4, 2.4, [0.0, 0.1, -0.2]);
}

/// Builds the geometry demo scene: cube, tetrahedron, sphere.
pub fn build_geometry_scene(world: &mut World) {
    let (_, _tet_mesh) = TetMesh::tetrahedralize_grid(1, 1, 1, 0.5, false);
    let shapes = [
        (Primitive3D::Cube, [-0.5, 0.0], 0.4),
        (Primitive3D::Tetrahedron, [0.5, 0.0], 0.5),
        (Primitive3D::Sphere, [0.0, -0.7], 0.45),
    ];
    for ((shape, [x, z], size), color) in shapes.into_iter().zip(SHAPE_COLORS) {
        let shape = Primitive::ThreeD(shape);
        let entity = world.spawn(world.root_entity());
        let mut transform = Transform::with_position(x, -size * primitive_aabb(&shape).min[1], z);
        transform.scale = [size; 3];
        world.set_primitive(entity, shape);
        world.set_transform(entity, transform);
        world.set_color(entity, color);
    }
}
