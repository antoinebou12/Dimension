//! What is written can be read again.

mod common;

use common::stage as scene;
use exchange::stage::{Node, Shape, Stage};
use exchange::{read_glb, read_usda, write_glb, write_usda};

type Vec3 = [f32; 3];

fn turned([x, y, z, w]: [f32; 4], v: Vec3) -> Vec3 {
    let cross = |a: Vec3, b: Vec3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let t = cross([x, y, z], v).map(|c| 2.0 * c);
    let u = cross([x, y, z], t);
    [0, 1, 2].map(|k| v[k] + w * t[k] + u[k])
}

fn in_world(stage: &Stage, node: &Node, p: Vec3) -> Vec3 {
    let sized = [0, 1, 2].map(|k| p[k] * node.scale[k]);
    let q = turned(node.rotation, sized);
    let q = [0, 1, 2].map(|k| q[k] + node.translation[k]);
    node.parent
        .map_or(q, |parent| in_world(stage, &stage.nodes[parent], q))
}

/// Color, and all corners in the world, of each visible mesh.
type Body = (String, Option<[f32; 4]>, Vec<Vec3>);

fn bodies(stage: &Stage) -> Vec<Body> {
    let with_mesh = stage.nodes.iter().filter(|n| n.visible && n.mesh.is_some());
    with_mesh
        .map(|node| {
            let mesh = &stage.meshes[node.mesh.unwrap()];
            let corners = mesh.triangles.iter().flatten();
            let corners = corners.map(|i| in_world(stage, node, mesh.positions[*i as usize]));
            let color = node.material.map(|m| stage.materials[m].base_color);
            (node.name.clone(), color, corners.collect())
        })
        .collect()
}

fn assert_same(before: &Stage, after: &Stage, with_colors: bool) {
    let (before_all, mut after_all) = (bodies(before), bodies(after));
    assert!(before_all.len() > 3);
    for (name, color, corners) in &before_all {
        // Names can stand twice, but the order stays.
        let found = after_all.iter().position(|b| b.0 == *name);
        let found = found.unwrap_or_else(|| panic!("{name} is gone"));
        let (_, own_color, own) = after_all.remove(found);
        assert_eq!(corners.len(), own.len(), "{name}");
        for (a, b) in corners.iter().zip(&own) {
            assert!(
                a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3),
                "{name}: {a:?} {b:?}"
            );
        }
        if with_colors && color.is_some() {
            assert_eq!(*color, own_color, "{name}");
        }
    }
    let falling = |stage: &Stage| {
        let bodies = stage.nodes.iter().filter_map(|n| n.body);
        bodies
            .filter(|b| b.dynamic && b.shape != Shape::Soft)
            .map(|b| b.mass)
            .sum::<f32>()
    };
    assert!((falling(before) - falling(after)).abs() < 1e-3);
    assert_eq!(before.lights.len(), after.lights.len());
}

#[test]
fn gltf_comes_back() {
    let stage = scene();
    let again = read_glb(&write_glb(&stage).unwrap()).unwrap();
    assert_same(&stage, &again, true);
    let pictures = |s: &Stage| s.textures.iter().map(|t| t.rgba.len()).sum::<usize>();
    assert_eq!(pictures(&stage), pictures(&again));
}

#[test]
fn usd_comes_back() {
    let stage = scene();
    let again = read_usda(&write_usda(&stage).unwrap()).unwrap();
    assert_same(&stage, &again, false);
}

#[test]
fn foreign_usd_is_read_in_its_own_units() {
    let text = r#"#usda 1.0
        ( upAxis = "Z"; metersPerUnit = 0.01 )
        def Xform "World" {
            def Cube "Crate" ( prepend apiSchemas = ["PhysicsRigidBodyAPI"] ) {
                double size = 200
                float physics:mass = 12
                color3f[] primvars:displayColor = [(1, 0.5, 0)]
                float3 xformOp:rotateXYZ = (0, 0, 90)
                double3 xformOp:translate = (0, 0, 300)
                uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:rotateXYZ"]
            }
            def Mesh "Tile" {
                int[] faceVertexCounts = [4]
                int[] faceVertexIndices = [0, 1, 2, 3]
                point3f[] points = [(0, 0, 0), (100, 0, 0), (100, 100, 0), (0, 100, 0)]
                texCoord2f[] primvars:st = [(0, 0), (1, 0), (1, 1), (0, 1)] ( interpolation = "faceVarying" )
            }
        }"#;
    let stage = read_usda(text).unwrap();
    let all = bodies(&stage);
    let (_, color, crate_) = all.iter().find(|b| b.0 == "Crate").unwrap();
    assert_eq!(*color, Some([1.0, 0.5, 0.0, 1.0]));
    let heights: Vec<f32> = crate_.iter().map(|p| p[1]).collect();
    let low = heights.iter().copied().fold(f32::MAX, f32::min);
    let high = heights.iter().copied().fold(f32::MIN, f32::max);
    assert!(
        (low - 2.0).abs() < 1e-4 && (high - 4.0).abs() < 1e-4,
        "{low} {high}"
    );
    let body = stage
        .nodes
        .iter()
        .find(|n| n.name == "Crate")
        .unwrap()
        .body
        .unwrap();
    assert!(body.dynamic && body.mass == 12.0);
    assert_eq!(all.iter().find(|b| b.0 == "Tile").unwrap().2.len(), 6);
}

#[test]
fn broken_files_are_refused() {
    let whole = write_glb(&scene()).unwrap();
    for length in [0, 3, 12, 40, whole.len() / 2, whole.len() - 5] {
        assert!(read_glb(&whole[..length]).is_err(), "{length}");
    }
    for text in ["", "def", "def Mesh \"a\" {", "def \"a\" ( {", "x = ((((("] {
        assert!(read_usda(text).is_err(), "{text}");
    }
    let deep = format!("def \"a\" {{ int x = {}", "(".repeat(100_000));
    assert!(read_usda(&deep).is_err());
}
