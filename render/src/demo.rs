//! Scenes and keys that the desktop, SDL3 and web versions of the demo share.

use crate::backend::Projection;
use crate::engine::Engine;
use crate::gizmo::GizmoMode;
use crate::platform::RunDemo;
use crate::scene::{CurvePoint, EntityId, Primitive, Primitive2D, Primitive3D, Transform};
use crate::view_mode::ViewMode;
use std::fmt::Write;

/// Colors of the shapes in the demo scenes, in order: blue, orange, green, red, violet and yellow.
///
/// They are linear, as the shader expects: a value `c` shows up on the screen as `c^(1/2.2)`, so
/// these are #408cff, #ff8c33, #33bf8c, #f26680, #a680f2 and #f2cc4d. The demo page has the same.
pub const SHAPE_COLORS: [[f32; 4]; 6] = [
    [0.048, 0.267, 1.0, 1.0],
    [1.0, 0.267, 0.029, 1.0],
    [0.029, 0.530, 0.267, 1.0],
    [0.891, 0.133, 0.220, 1.0],
    [0.389, 0.220, 0.891, 1.0],
    [0.891, 0.612, 0.072, 1.0],
];
/// Light gray, for curves next to solid shapes.
const CURVE_COLOR: [f32; 4] = [0.7, 0.75, 0.8, 1.0];

/// Entity IDs for the Aabb2d demo (two circles + four AABBs, each AABB = 4 line segments).
/// Used by the platform to update the scene each frame.
#[derive(Clone, Debug)]
pub struct Aabb2dIds {
    /// Moving circle (Lissajous).
    pub ball1: EntityId,
    /// Fixed circle at origin.
    pub ball2: EntityId,
    /// AABB of ball1 (4 edges).
    pub aabb1: [EntityId; 4],
    /// AABB of ball2 (4 edges).
    pub aabb2: [EntityId; 4],
    /// Union of both AABBs (4 edges).
    pub bounding: [EntityId; 4],
    /// Expanded AABB of ball2 (4 edges).
    pub loose: [EntityId; 4],
}

/// Placeholder line segment for AABB edge (updated each frame).
/// Unit line along x. The demo moves, turns and stretches it, so all box edges share one mesh.
fn aabb2d_segment_placeholder() -> Primitive {
    Primitive::ThreeD(Primitive3D::LineSegment {
        start: CurvePoint([0.0, 0.0, 0.0]),
        end: CurvePoint([1.0, 0.0, 0.0]),
    })
}

/// Build the demo scene for the given preset. Used by native, SDL3, and WASM platforms.
/// Returns [`Some(Aabb2dIds)`] when `demo` is [`RunDemo::Aabb2d`] for per-frame updates; otherwise `None`.
#[must_use]
pub fn build_demo_scene(engine: &mut Engine, demo: RunDemo) -> Option<Aabb2dIds> {
    let root = engine.world().root_entity();
    let (yaw, pitch, distance, target) = match demo {
        RunDemo::Default => (0.45, 0.35, 5.2, [0.0, -0.1, 0.0]),
        RunDemo::Curves => (0.0, 0.0, 3.4, [0.5, 1.05, 0.0]),
        RunDemo::AllShapes => (0.35, 0.3, 7.6, [0.25, -0.1, 0.0]),
        RunDemo::Aabb2d => (0.0, 0.0, 8.0, [0.0; 3]),
    };
    // Entities of the previous scene may have had the same ids.
    engine.set_selected_entity(None);
    let camera = engine.camera_mut();
    camera.projection = Projection::Perspective {
        fov_y_rad: std::f32::consts::FRAC_PI_4,
    };
    camera.set_orbit(yaw, pitch, distance, target);
    match demo {
        RunDemo::Default => {
            let a = engine.world_mut().spawn(root);
            engine
                .world_mut()
                .set_primitive(a, Primitive::ThreeD(Primitive3D::Cube));
            engine
                .world_mut()
                .set_transform(a, Transform::with_position(0.0, 0.0, 0.0));
            let b = engine.world_mut().spawn(root);
            engine
                .world_mut()
                .set_primitive(b, Primitive::ThreeD(Primitive3D::Tetrahedron));
            engine
                .world_mut()
                .set_transform(b, Transform::with_position(1.5, -0.3, 0.0));
            let c = engine.world_mut().spawn(root);
            engine
                .world_mut()
                .set_primitive(c, Primitive::ThreeD(Primitive3D::Cylinder));
            engine
                .world_mut()
                .set_transform(c, Transform::with_position(-1.5, -0.3, 0.0));
            for (entity, color) in [a, b, c].into_iter().zip(SHAPE_COLORS) {
                engine.world_mut().set_color(entity, color);
            }
            return None;
        }
        RunDemo::Curves => {
            const LINE_Y: f32 = 0.0;
            const BEZIER_Y: f32 = 0.6;
            const HERMITE_Y: f32 = 1.2;
            const BSPLINE_Y: f32 = 1.8;
            let line_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                line_ent,
                Primitive::ThreeD(Primitive3D::LineSegment {
                    start: CurvePoint([0.0, LINE_Y, 0.0]),
                    end: CurvePoint([1.0, LINE_Y, 0.0]),
                }),
            );
            let bez_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                bez_ent,
                Primitive::ThreeD(Primitive3D::Bezier {
                    control_points: [
                        CurvePoint([0.0, BEZIER_Y, 0.0]),
                        CurvePoint([0.33, 0.5 + BEZIER_Y, 0.0]),
                        CurvePoint([0.66, 0.5 + BEZIER_Y, 0.0]),
                        CurvePoint([1.0, BEZIER_Y, 0.0]),
                    ],
                }),
            );
            let herm_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                herm_ent,
                Primitive::ThreeD(Primitive3D::Hermite {
                    p0: CurvePoint([0.0, HERMITE_Y, 0.0]),
                    p1: CurvePoint([1.0, HERMITE_Y, 0.0]),
                    m0: CurvePoint([0.0, 1.0, 0.0]),
                    m1: CurvePoint([0.0, -1.0, 0.0]),
                }),
            );
            let bspline_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                bspline_ent,
                Primitive::ThreeD(Primitive3D::BSpline {
                    control_points: [
                        CurvePoint([-0.8, BSPLINE_Y - 0.4, 0.0]),
                        CurvePoint([0.0, BSPLINE_Y + 0.5, 0.0]),
                        CurvePoint([1.0, BSPLINE_Y - 0.5, 0.0]),
                        CurvePoint([1.8, BSPLINE_Y + 0.4, 0.0]),
                    ],
                }),
            );
            for (entity, color) in [line_ent, bez_ent, herm_ent, bspline_ent]
                .into_iter()
                .zip(SHAPE_COLORS)
            {
                engine.world_mut().set_color(entity, color);
            }
            return None;
        }
        RunDemo::AllShapes => {
            let xs = [-2.5_f32, -1.4, -0.3, 0.8, 1.9, 3.0];
            let solids = [
                Primitive::ThreeD(Primitive3D::Cube),
                Primitive::ThreeD(Primitive3D::Tetrahedron),
                Primitive::ThreeD(Primitive3D::Cylinder),
                Primitive::ThreeD(Primitive3D::Sphere),
                Primitive::ThreeD(Primitive3D::Cone),
                Primitive::ThreeD(Primitive3D::Capsule),
            ];
            for (i, &prim) in solids.iter().enumerate() {
                let e = engine.world_mut().spawn(root);
                engine.world_mut().set_primitive(e, prim);
                engine
                    .world_mut()
                    .set_transform(e, Transform::with_position(xs[i], 0.4, 0.0));
                engine.world_mut().set_color(e, SHAPE_COLORS[i]);
            }
            let cy = -1.0;
            let cx = [-1.2, -0.4, 0.4, 1.2];
            let line_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                line_ent,
                Primitive::ThreeD(Primitive3D::LineSegment {
                    start: CurvePoint([0.0, 0.0, 0.0]),
                    end: CurvePoint([0.5, 0.0, 0.0]),
                }),
            );
            engine
                .world_mut()
                .set_transform(line_ent, Transform::with_position(cx[0], cy, 0.0));
            let bez_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                bez_ent,
                Primitive::ThreeD(Primitive3D::Bezier {
                    control_points: [
                        CurvePoint([0.0, 0.0, 0.0]),
                        CurvePoint([0.15, 0.25, 0.0]),
                        CurvePoint([0.35, 0.25, 0.0]),
                        CurvePoint([0.5, 0.0, 0.0]),
                    ],
                }),
            );
            engine
                .world_mut()
                .set_transform(bez_ent, Transform::with_position(cx[1], cy, 0.0));
            let herm_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                herm_ent,
                Primitive::ThreeD(Primitive3D::Hermite {
                    p0: CurvePoint([0.0, 0.0, 0.0]),
                    p1: CurvePoint([0.5, 0.0, 0.0]),
                    m0: CurvePoint([0.0, 0.3, 0.0]),
                    m1: CurvePoint([0.0, -0.3, 0.0]),
                }),
            );
            engine
                .world_mut()
                .set_transform(herm_ent, Transform::with_position(cx[2], cy, 0.0));
            let bspline_ent = engine.world_mut().spawn(root);
            engine.world_mut().set_primitive(
                bspline_ent,
                Primitive::ThreeD(Primitive3D::BSpline {
                    control_points: [
                        CurvePoint([-0.4, -0.2, 0.0]),
                        CurvePoint([0.0, 0.25, 0.0]),
                        CurvePoint([0.5, -0.25, 0.0]),
                        CurvePoint([0.9, 0.2, 0.0]),
                    ],
                }),
            );
            engine
                .world_mut()
                .set_transform(bspline_ent, Transform::with_position(cx[3], cy, 0.0));
            for entity in [line_ent, bez_ent, herm_ent, bspline_ent] {
                engine.world_mut().set_color(entity, CURVE_COLOR);
            }
            return None;
        }
        RunDemo::Aabb2d => {
            let ball1 = engine.world_mut().spawn(root);
            engine
                .world_mut()
                .set_primitive(ball1, Primitive::TwoD(Primitive2D::Circle));
            engine
                .world_mut()
                .set_transform(ball1, Transform::with_position(0.0, 0.0, 0.0));
            {
                let t = engine.world_mut().get_mut(ball1).unwrap();
                t.transform.scale = [0.5, 0.5, 1.0];
            }

            let ball2 = engine.world_mut().spawn(root);
            engine
                .world_mut()
                .set_primitive(ball2, Primitive::TwoD(Primitive2D::Circle));
            engine
                .world_mut()
                .set_transform(ball2, Transform::with_position(0.0, 0.0, 0.0));
            {
                let t = engine.world_mut().get_mut(ball2).unwrap();
                t.transform.scale = [1.0, 1.0, 1.0];
            }

            let mut aabb1 = [root; 4];
            let mut aabb2 = [root; 4];
            let mut bounding = [root; 4];
            let mut loose = [root; 4];

            for id in &mut aabb1 {
                *id = engine.world_mut().spawn(root);
                engine
                    .world_mut()
                    .set_primitive(*id, aabb2d_segment_placeholder());
                engine
                    .world_mut()
                    .set_transform(*id, Transform::with_position(0.0, 0.0, 0.0));
            }
            for id in &mut aabb2 {
                *id = engine.world_mut().spawn(root);
                engine
                    .world_mut()
                    .set_primitive(*id, aabb2d_segment_placeholder());
                engine
                    .world_mut()
                    .set_transform(*id, Transform::with_position(0.0, 0.0, 0.0));
            }
            for id in &mut bounding {
                *id = engine.world_mut().spawn(root);
                engine
                    .world_mut()
                    .set_primitive(*id, aabb2d_segment_placeholder());
                engine
                    .world_mut()
                    .set_transform(*id, Transform::with_position(0.0, 0.0, 0.0));
            }
            for id in &mut loose {
                *id = engine.world_mut().spawn(root);
                engine
                    .world_mut()
                    .set_primitive(*id, aabb2d_segment_placeholder());
                engine
                    .world_mut()
                    .set_transform(*id, Transform::with_position(0.0, 0.0, 0.0));
            }

            return Some(Aabb2dIds {
                ball1,
                ball2,
                aabb1,
                aabb2,
                bounding,
                loose,
            });
        }
    }
}

/// Parse a primitive name (e.g. "cube", "sphere") to a default [`Primitive`].
/// Used by WASM JS API for `set_entity_primitive` and `add_entity`.
#[must_use]
pub fn parse_primitive_name(name: &str) -> Option<Primitive> {
    let s = name.trim().to_lowercase();
    let name = s.as_str();
    Some(match name {
        "cube" => Primitive::ThreeD(Primitive3D::Cube),
        "tetrahedron" => Primitive::ThreeD(Primitive3D::Tetrahedron),
        "cylinder" => Primitive::ThreeD(Primitive3D::Cylinder),
        "sphere" => Primitive::ThreeD(Primitive3D::Sphere),
        "cone" => Primitive::ThreeD(Primitive3D::Cone),
        "capsule" => Primitive::ThreeD(Primitive3D::Capsule),
        "line" | "linesegment" => Primitive::ThreeD(Primitive3D::LineSegment {
            start: CurvePoint([0.0, 0.0, 0.0]),
            end: CurvePoint([1.0, 0.0, 0.0]),
        }),
        "bezier" => Primitive::ThreeD(Primitive3D::Bezier {
            control_points: [
                CurvePoint([0.0, 0.0, 0.0]),
                CurvePoint([0.33, 0.5, 0.0]),
                CurvePoint([0.66, 0.5, 0.0]),
                CurvePoint([1.0, 0.0, 0.0]),
            ],
        }),
        "hermite" => Primitive::ThreeD(Primitive3D::Hermite {
            p0: CurvePoint([0.0, 0.0, 0.0]),
            p1: CurvePoint([1.0, 0.0, 0.0]),
            m0: CurvePoint([0.0, 1.0, 0.0]),
            m1: CurvePoint([0.0, -1.0, 0.0]),
        }),
        "bspline" | "b-spline" => Primitive::ThreeD(Primitive3D::BSpline {
            control_points: [
                CurvePoint([0.0, 0.0, 0.0]),
                CurvePoint([0.33, 0.0, 0.0]),
                CurvePoint([0.66, 0.0, 0.0]),
                CurvePoint([1.0, 0.0, 0.0]),
            ],
        }),
        "quad" => Primitive::ThreeD(Primitive3D::Quad),
        "triangle" => Primitive::ThreeD(Primitive3D::Triangle),
        _ => return None,
    })
}

/// The first place without a neighbor, on rings around the middle that start in front.
fn free_place(taken: &[[f32; 3]]) -> [f32; 3] {
    const GAP: f32 = 1.3;
    let far = |place: &[f32; 3]| {
        let distance = |p: &[f32; 3]| {
            (p[0] - place[0])
                .hypot(p[1] - place[1])
                .hypot(p[2] - place[2])
        };
        taken.iter().all(|p| distance(p) > 0.95 * GAP)
    };
    (0..)
        .flat_map(|ring: u16| {
            let count = (6 * ring).max(1);
            (0..count).map(move |i| {
                let angle = std::f32::consts::TAU * f32::from(i) / f32::from(count);
                let radius = GAP * f32::from(ring);
                [radius * angle.sin(), 0.0, radius * angle.cos()]
            })
        })
        .find(far)
        .unwrap_or_default()
}

/// Adds a shape with a name that [`parse_primitive_name`] knows at a free place, and selects it.
pub fn add_shape(engine: &mut Engine, name: &str) {
    let world = engine.world();
    let places = world
        .entities_dfs()
        .into_iter()
        .filter_map(|id| world.get(id));
    let taken: Vec<_> = places
        .filter(|node| node.primitive.is_some())
        .map(|node| node.transform.position)
        .collect();
    let root = engine.world().root_entity();
    let entity = engine.world_mut().spawn(root);
    if let Some(shape) = parse_primitive_name(name) {
        engine.world_mut().set_primitive(entity, shape);
    }
    if let Some(node) = engine.world_mut().get_mut(entity) {
        node.transform.position = free_place(&taken);
    }
    engine.set_selected_entity(Some(entity));
}

/// What [`press_key`] understands.
pub const KEYS: &str = "1 cube, 2 ball, 3 cylinder, 4 cone, 5 capsule, 6 tetrahedron, 7 line, \
8 Bézier curve, 9 Hermite curve, X remove, G move, R turn, S resize, M material, V view, H reset view";

/// Carries out a key of the desktop demos, see [`KEYS`].
pub fn press_key(engine: &mut Engine, key: &str) {
    const SHAPES: [&str; 9] = [
        "cube",
        "sphere",
        "cylinder",
        "cone",
        "capsule",
        "tetrahedron",
        "line",
        "bezier",
        "hermite",
    ];
    match (key, engine.selected_entity()) {
        ("g", _) => engine.set_gizmo_mode(GizmoMode::Translate),
        ("r", _) => engine.set_gizmo_mode(GizmoMode::Rotate),
        ("s", _) => engine.set_gizmo_mode(GizmoMode::Scale),
        ("h", _) => engine.reset_camera(),
        ("v", _) => engine.set_view_mode(match engine.view_mode() {
            ViewMode::Solid => ViewMode::Wireframe,
            ViewMode::Wireframe => ViewMode::VertexPoints,
            ViewMode::VertexPoints => ViewMode::Normals,
            _ => ViewMode::Solid,
        }),
        ("x", Some(entity)) => {
            engine.world_mut().despawn(entity);
            engine.set_selected_entity(None);
        }
        ("m", Some(entity)) => {
            let now = engine.world().get(entity).and_then(|n| n.material.clone());
            let mut names: Vec<String> = engine.materials.keys().cloned().collect();
            names.sort();
            let next = now.map_or(Some(0), |now| {
                Some(names.iter().position(|n| *n == now)? + 1)
            });
            let material = next.and_then(|i| names.get(i).cloned());
            engine.world_mut().set_material(entity, material);
        }
        _ => {
            let index = key.parse::<usize>().ok().and_then(|i| i.checked_sub(1));
            if let Some(name) = index.and_then(|i| SHAPES.get(i)) {
                add_shape(engine, name);
            }
        }
    }
}

/// Short display name for a primitive.
fn primitive_label(prim: &Primitive) -> &'static str {
    match prim {
        Primitive::TwoD(Primitive2D::Quad) => "Quad",
        Primitive::TwoD(Primitive2D::Triangle) => "Triangle",
        Primitive::TwoD(Primitive2D::Square) => "Square",
        Primitive::TwoD(Primitive2D::Circle) => "Circle",
        Primitive::TwoD(Primitive2D::Ellipse) => "Ellipse",
        Primitive::ThreeD(Primitive3D::Quad) => "Quad 3D",
        Primitive::ThreeD(Primitive3D::Triangle) => "Triangle 3D",
        Primitive::ThreeD(Primitive3D::Cube) => "Cube",
        Primitive::ThreeD(Primitive3D::Tetrahedron) => "Tetrahedron",
        Primitive::ThreeD(Primitive3D::Cylinder) => "Cylinder",
        Primitive::ThreeD(Primitive3D::Sphere) => "Sphere",
        Primitive::ThreeD(Primitive3D::Cone) => "Cone",
        Primitive::ThreeD(Primitive3D::Capsule) => "Capsule",
        Primitive::ThreeD(Primitive3D::LineSegment { .. }) => "Line",
        Primitive::ThreeD(Primitive3D::Bezier { .. }) => "Bezier",
        Primitive::ThreeD(Primitive3D::Hermite { .. }) => "Hermite",
        Primitive::ThreeD(Primitive3D::BSpline { .. }) => "BSpline",
    }
}

/// Format the current world's entity tree as a multi-line string (DFS, indent by depth).
/// Each line: indent + "entity_id: PrimitiveName [material]". Used by the web page.
#[must_use]
pub fn format_primitive_tree(engine: &Engine) -> String {
    let world = engine.world();
    let root = world.root_entity();
    let mut out = String::new();
    fn visit(
        world: &crate::scene::World,
        id: crate::scene::EntityId,
        depth: usize,
        out: &mut String,
    ) {
        let node = match world.get(id) {
            Some(n) if n.active => n,
            _ => return, // Skip despawned or non-existent nodes
        };
        let indent = "  ".repeat(depth);
        let prim_str = node
            .primitive
            .as_ref()
            .map(primitive_label)
            .unwrap_or("Entity")
            .to_string();
        let mat_str = node
            .material
            .as_deref()
            .map(|s| format!(" [{s}]"))
            .unwrap_or_default();
        let _ = writeln!(out, "{indent}{}: {prim_str}{mat_str}", id.0);
        for &child in &world.children(id) {
            visit(world, child, depth + 1, out);
        }
    }
    visit(world, root, 0, &mut out);
    out
}

/// Auto-select the first entity with a primitive if none is selected.
pub fn auto_select_first_entity(engine: &mut Engine) {
    if engine.selected_entity().is_some() {
        return;
    }
    let first = engine
        .world()
        .entities_dfs()
        .into_iter()
        .find(|id| engine.world().get(*id).and_then(|n| n.primitive).is_some());
    if let Some(id) = first {
        engine.set_selected_entity(Some(id));
    }
}

#[cfg(test)]
mod tests {
    use super::free_place;

    #[test]
    fn new_shapes_do_not_hide_in_each_other() {
        let mut taken = vec![];
        for _ in 0..30 {
            taken.push(free_place(&taken));
        }
        assert_eq!(taken[0], [0.0; 3]);
        for (i, a) in taken.iter().enumerate() {
            for b in &taken[..i] {
                assert!((a[0] - b[0]).hypot(a[2] - b[2]) > 1.2, "{a:?} {b:?}");
            }
        }
        let widest = taken
            .iter()
            .fold(0.0_f32, |far, p| far.max(p[0].hypot(p[2])));
        assert!(widest < 4.0, "30 shapes fit into three rings, not {widest}");
    }
}
