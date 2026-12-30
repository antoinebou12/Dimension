use algorithms::rendering::mesh_tracing::*;
use algorithms::rendering::sky::Sky;
use algorithms::rendering::tone::ToneCurve;
use std::f32::consts::{PI, TAU};

/// Nearly no mirror, so that only the matte part of the color counts.
fn matte(color: f32) -> TraceMaterial {
    TraceMaterial {
        base_color: [color, color, color, 1.0],
        roughness: 1.0,
        ior: 1.01,
        ..Default::default()
    }
}

fn traced(scene: TraceScene, settings: TraceSettings, side: usize) -> Tracer {
    let camera = TraceCamera {
        position: [0.0, 0.0, 5.0],
        target: [0.0; 3],
        height: 1.9,
        orthographic: true,
        ..Default::default()
    };
    let mut tracer = Tracer::new(scene, camera, settings, side, side).unwrap();
    while tracer.tile() {}
    tracer
}

/// A square of 2 × 2 m that fills the picture.
fn add_square(scene: &mut TraceScene, material: TraceMaterial) {
    let material = scene.add_material(material).unwrap();
    let mesh = TraceMesh {
        positions: &[
            [-1.0, 1.0, 0.0],
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        uvs: &[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        triangles: &[[0, 1, 2], [0, 2, 3]],
        ..Default::default()
    };
    scene.add_mesh(&mesh, material).unwrap();
}

fn ball(material: TraceMaterial) -> TraceScene {
    let (rings, around) = (24_u32, 48_u32);
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for i in 0..=rings {
        for k in 0..=around {
            let down = i as f32 / rings as f32 * PI;
            let turn = k as f32 / around as f32 * TAU;
            points.push([down.sin() * turn.sin(), down.cos(), down.sin() * turn.cos()]);
            if i < rings && k < around {
                let (a, b) = (i * (around + 1) + k, (i + 1) * (around + 1) + k);
                triangles.extend([[a, b, a + 1], [a + 1, b, b + 1]]);
            }
        }
    }
    let mut scene = TraceScene::new();
    let material = scene.add_material(material).unwrap();
    let mesh = TraceMesh {
        positions: &points,
        normals: &points,
        triangles: &triangles,
        ..Default::default()
    };
    scene.add_mesh(&mesh, material).unwrap();
    scene
}

fn mean(film: &[f32]) -> f32 {
    film.iter().sum::<f32>() / film.len() as f32
}

/// The white furnace: a thing that loses no light cannot be seen in even light.
#[test]
fn white_things_disappear_in_the_white_sky() {
    // Metallic, roughness, coat, transmission.
    let things = [
        ("matte", [0.0, 1.0, 0.0, 0.0]),
        ("smooth", [0.0, 0.2, 0.0, 0.0]),
        ("metal", [1.0, 0.7, 0.0, 0.0]),
        ("mirror", [1.0, 0.0, 0.0, 0.0]),
        ("coat", [0.0, 0.6, 1.0, 0.0]),
        ("glass", [0.0, 0.0, 0.0, 1.0]),
        ("frosted glass", [0.0, 0.5, 0.0, 1.0]),
    ];
    let sky = Sky::preset("white", 64).unwrap();
    let light = sky.look([0.0, 1.0, 0.0])[1];
    let mut wrong = Vec::new();
    for (name, [metallic, roughness, clearcoat, transmission]) in things {
        let mut scene = ball(TraceMaterial {
            base_color: [1.0; 4],
            metallic,
            roughness,
            clearcoat,
            transmission,
            ..Default::default()
        });
        scene.set_sky(&sky, 1.0, 0.0).unwrap();
        let settings = TraceSettings {
            samples: 64,
            bounces: 32,
            clamp: 0.0,
            ..Default::default()
        };
        let seen = mean(&traced(scene, settings, 24).film()) / light;
        if (seen - 1.0).abs() > 0.02 {
            wrong.push((name, seen));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn lamps_give_the_exact_light() {
    let tilt = 0.6_f32;
    let ahead = [0.0, 0.0, -1.0];
    let spot = TraceLightKind::Spot {
        inner: 0.4,
        outer: 0.5,
    };
    let lamps = [
        // Irradiance times the cosine.
        (
            TraceLightKind::Sun,
            [tilt.sin(), 0.0, -tilt.cos()],
            3.0 * tilt.cos(),
        ),
        // Radiant intensity over the square of the distance.
        (TraceLightKind::Point, ahead, 3.0 / 100.0),
        (spot, ahead, 3.0 / 100.0),
    ];
    for (kind, direction, irradiance) in lamps {
        let mut scene = TraceScene::new();
        add_square(&mut scene, matte(0.5));
        let light = TraceLight {
            kind,
            position: [0.0, 0.0, 10.0],
            direction,
            intensity: 3.0,
            ..Default::default()
        };
        scene.add_light(light).unwrap();
        let settings = TraceSettings {
            samples: 4,
            ..Default::default()
        };
        let film = traced(scene, settings, 9).film();
        let (seen, exact) = (film[3 * 40], 0.5 / PI * irradiance);
        assert!(
            (seen / exact - 1.0).abs() < 0.01,
            "{kind:?}: {seen} instead of {exact}"
        );
    }
}

/// How rays look for the lights only changes the noise, not the light.
#[test]
fn all_ways_to_find_the_light_agree() {
    let sky = Sky::preset("workshop", 128).unwrap();
    let material = TraceMaterial {
        roughness: 0.4,
        clearcoat: 0.5,
        ..matte(0.7)
    };
    let light = |integrator, sampler, sky_by_brightness| {
        let mut scene = ball(material);
        scene.set_sky(&sky, 1.0, 0.7).unwrap();
        let settings = TraceSettings {
            samples: 256,
            clamp: 0.0,
            integrator,
            sampler,
            sky_by_brightness,
            ..Default::default()
        };
        mean(&traced(scene, settings, 24).film())
    };
    let best = light(Integrator::Path, Sampler::Sobol, true);
    for other in [
        light(Integrator::Path, Sampler::BlueNoise, true),
        light(Integrator::Path, Sampler::Random, false),
        light(Integrator::Naive, Sampler::Sobol, true),
    ] {
        assert!(
            (other / best - 1.0).abs() < 0.02,
            "{other} instead of {best}"
        );
    }
}

#[test]
fn a_picture_on_a_square_is_upright() {
    // Red and green above, blue and white below.
    let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255; 3]];
    let mut picture = Vec::new();
    for y in 0..16 {
        for x in 0..16 {
            picture.extend(colors[y / 8 * 2 + x / 8]);
            picture.push(255);
        }
    }
    let mut scene = TraceScene::new();
    let map = scene.add_texture(16, 16, &picture).unwrap();
    let material = TraceMaterial {
        base_map: Some(map),
        ..matte(1.0)
    };
    add_square(&mut scene, material);
    let sky = Sky::preset("white", 64).unwrap();
    scene.set_sky(&sky, 1.0, 0.0).unwrap();
    let settings = TraceSettings {
        samples: 8,
        ..Default::default()
    };
    let pixels = traced(scene, settings, 16).pixels(0.0, ToneCurve::Linear);
    for (i, color) in colors.iter().enumerate() {
        let (x, y) = (4 + 8 * (i % 2), 4 + 8 * (i / 2));
        let seen = &pixels[4 * (y * 16 + x)..][..3];
        for (seen, wanted) in seen.iter().zip(color) {
            assert_eq!(*seen > 128, *wanted > 128, "part {i}: {pixels:?}");
        }
    }
}

#[test]
fn wrong_input_is_an_error() {
    let mut scene = TraceScene::new();
    let wrong = TraceMaterial {
        base_map: Some(3),
        ..Default::default()
    };
    assert!(matches!(
        scene.add_material(wrong),
        Err(TraceError::NoTexture(3))
    ));
    assert!(matches!(
        scene.add_mesh(&TraceMesh::default(), 0),
        Err(TraceError::NoMaterial(0))
    ));
    assert!(matches!(
        scene.add_texture(2, 2, &[0; 3]),
        Err(TraceError::Texture)
    ));
    let camera = TraceCamera::default();
    let none = Tracer::new(scene, camera, TraceSettings::default(), 0, 4);
    assert!(matches!(none, Err(TraceError::Size)));
}
