//! A scene that has a bit of everything: a floor, a box that falls and turns, a ball that vanishes,
//! a cloth that bends, a child, lights, a camera and a sky.
#![allow(dead_code)]

use exchange::stage::*;

pub const STEPS: usize = 121;
pub const RATE: f32 = 60.0;

pub fn cube(half: f32) -> Mesh {
    let mut mesh = Mesh {
        name: "Cube".into(),
        ..Mesh::default()
    };
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            let start = mesh.positions.len() as u32;
            for [u, v] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
                let mut p = [0.0; 3];
                p[axis] = side * half;
                p[(axis + 1) % 3] = u * side * half;
                p[(axis + 2) % 3] = v * half;
                let mut n = [0.0; 3];
                n[axis] = side;
                mesh.positions.push(p);
                mesh.normals.push(n);
                mesh.uvs.push([(u + 1.0) / 2.0, (1.0 - v) / 2.0]);
            }
            mesh.triangles.push([start, start + 1, start + 2]);
            mesh.triangles.push([start, start + 2, start + 3]);
        }
    }
    mesh
}

fn cloth(count: u32) -> Mesh {
    let mut mesh = Mesh {
        name: "Cloth".into(),
        ..Mesh::default()
    };
    for j in 0..=count {
        for i in 0..=count {
            let [u, v] = [i, j].map(|x| x as f32 / count as f32);
            mesh.positions.push([u - 0.5, 0.0, v - 0.5]);
            mesh.normals.push([0.0, 1.0, 0.0]);
            mesh.uvs.push([u, v]);
        }
    }
    let row = count + 1;
    for j in 0..count {
        for i in 0..count {
            let a = j * row + i;
            mesh.triangles.push([a, a + row, a + 1]);
            mesh.triangles.push([a + 1, a + row, a + row + 1]);
        }
    }
    mesh
}

fn picture(name: &str, color: impl Fn(u32, u32) -> [u8; 4]) -> Texture {
    let (width, height) = (32, 16);
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Texture {
        name: name.into(),
        width,
        height,
        rgba: pixels.flat_map(|(x, y)| color(x, y)).collect(),
    }
}

/// Height of the falling box.
pub fn fall(time: f32) -> f32 {
    25.0 - 0.5 * 9.81 * time * time
}

fn body(shape: Shape, dynamic: bool) -> Option<Body> {
    Some(Body {
        shape,
        dynamic,
        mass: if dynamic { 2.0 } else { 0.0 },
        friction: 0.5,
        restitution: 0.25,
        velocity: [0.0; 3],
    })
}

fn nodes() -> Vec<Node> {
    let node = |name: &str, translation| Node {
        name: name.into(),
        translation,
        ..Node::default()
    };
    vec![
        Node {
            scale: [10.0, 0.1, 10.0],
            mesh: Some(0),
            body: body(Shape::Plane, false),
            ..node("Floor, large", [0.0, -0.05, 0.0])
        },
        Node {
            mesh: Some(0),
            material: Some(0),
            body: body(Shape::Box { half: [0.5; 3] }, true),
            tags: vec!["crate".into(), "heavy \"one\"".into()],
            ..node("Box 1", [0.0, 25.0, 0.0])
        },
        Node {
            parent: Some(1),
            scale: [-0.2, 0.2, 0.4],
            mesh: Some(0),
            material: Some(1),
            ..node("Box 1", [0.0, 0.7, 0.0])
        },
        Node {
            mesh: Some(0),
            material: Some(1),
            body: body(Shape::Sphere { radius: 0.5 }, true),
            ..node("2 Bälle", [3.0, 0.5, 0.0])
        },
        Node {
            mesh: Some(1),
            material: Some(0),
            body: body(Shape::Soft, true),
            ..node("Cloth", [-2.0, 2.0, 0.0])
        },
        Node {
            light: Some(0),
            rotation: [-0.6, 0.0, 0.0, 0.8],
            ..node("Sun", [0.0, 10.0, 0.0])
        },
        Node {
            light: Some(1),
            rotation: [-0.707, 0.0, 0.0, 0.707],
            ..node("Lamp", [0.0, 6.0, 2.0])
        },
    ]
}

fn clip(cloth: &Mesh) -> Clip {
    let since = |k: usize| k as f32 / RATE;
    let wave = |k: usize| {
        let bend = |&[x, _, z]: &[f32; 3]| [x, 0.2 * (3.0 * x + 4.0 * since(k)).sin(), z];
        cloth.positions.iter().map(bend).collect()
    };
    // More than a whole turn, with a sign that jumps.
    let turn = |k: usize| {
        let (sin, cos) = (2.0 * since(k)).sin_cos();
        let sign = if k % 7 == 3 { -1.0 } else { 1.0 };
        [0.0, sign * sin, 0.0, sign * cos]
    };
    Clip {
        name: "Recording".into(),
        times: (0..STEPS).map(|k| 1.0 + since(k)).collect(),
        tracks: vec![
            Track {
                node: 1,
                translations: (0..STEPS).map(|k| [0.0, fall(since(k)), 0.0]).collect(),
                rotations: (0..STEPS).map(turn).collect(),
                ..Track::default()
            },
            Track {
                node: 3,
                translations: (0..STEPS).map(|k| [3.0 + since(k), 0.5, 0.0]).collect(),
                visible: (0..STEPS).map(|k| k < 90).collect(),
                ..Track::default()
            },
            Track {
                node: 4,
                positions: (0..STEPS).map(wave).collect(),
                ..Track::default()
            },
        ],
    }
}

pub fn stage() -> Stage {
    let cloth = cloth(8);
    let sky = (0..64 * 32).flat_map(|i| {
        let bright = if i == 5 * 64 + 50 { 5000.0 } else { 0.4 };
        [bright, bright, 1.1 * bright]
    });
    let checker = |x: u32, y: u32| match (x / 4 + y / 4) % 2 {
        0 => [230, 90, 40, 255],
        _ => [30, 60, 200, 255],
    };
    Stage {
        name: "Test scene".into(),
        nodes: nodes(),
        clip: Some(clip(&cloth)),
        meshes: vec![cube(0.5), cloth],
        materials: vec![
            Material {
                name: "Checker".into(),
                clearcoat: 0.5,
                uv_scale: [2.0, 3.0],
                base_map: Some(0),
                normal_map: Some(1),
                orm_map: Some(2),
                ..Material::default()
            },
            Material {
                name: "Glow".into(),
                base_color: [1.0, 0.5, 0.1, 0.5],
                emissive: [4.0, 2.0, 0.0],
                ..Material::default()
            },
        ],
        textures: vec![
            picture("Checker base", checker),
            picture("Checker normal", |_, _| [128, 128, 255, 255]),
            picture("Checker orm", |x, _| [255, 8 * x as u8, 0, 255]),
        ],
        lights: vec![
            Light {
                kind: LightKind::Sun,
                color: [1.0, 0.95, 0.9],
                intensity: 3.0,
                range: 0.0,
            },
            Light {
                kind: LightKind::Spot {
                    inner: 0.3,
                    outer: 0.5,
                },
                color: [1.0, 0.2, 0.2],
                intensity: 40.0,
                range: 20.0,
            },
        ],
        camera: Some(Camera {
            position: [6.0, 4.0, 8.0],
            target: [0.0, 1.0, 0.0],
            fov: 0.8,
        }),
        environment: Some(Environment {
            name: "Noon".into(),
            width: 64,
            height: 32,
            rgb: sky.collect(),
            intensity: 1.0,
            turn: 0.5,
        }),
        gravity: [0.0, -9.81, 0.0],
    }
}
