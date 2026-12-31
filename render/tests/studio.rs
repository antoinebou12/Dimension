//! Pictures of the studio renderer, drawn without a window.

#![cfg(not(target_arch = "wasm32"))]

use render::studio::{
    shader_modules, Eye, Frame, Instance, Light, LightKind, Material, MeshData, MeshId, MeshVertex,
    OverlayVertex, Particle, Picture, Shading, StudioRenderer, ToneMap, ViewSettings, Volume,
    VolumeKind,
};
use std::f32::consts::{PI, TAU};

const SIZE: u32 = 200;

/// `None` on machines without a graphics card.
fn renderer() -> Option<StudioRenderer> {
    match render::block_on(StudioRenderer::headless(SIZE, SIZE)) {
        Ok(renderer) => Some(renderer),
        Err(error) => {
            eprintln!("skipped: {error}");
            None
        }
    }
}

fn ball() -> MeshData {
    let (columns, rows) = (64_u32, 32_u32);
    let mut mesh = MeshData::default();
    for y in 0..=rows {
        let (sine, cosine) = (PI * y as f32 / rows as f32).sin_cos();
        for x in 0..=columns {
            let (s, c) = (TAU * x as f32 / columns as f32).sin_cos();
            let normal = [sine * c, cosine, -sine * s];
            mesh.vertices.push(MeshVertex {
                position: normal,
                normal,
                tangent: [-s, 0.0, -c, 1.0],
                uv: [x as f32 / columns as f32, y as f32 / rows as f32],
                color: [1.0; 4],
            });
        }
    }
    for y in 0..rows {
        for x in 0..columns {
            let a = y * (columns + 1) + x;
            let b = a + columns + 1;
            mesh.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    mesh
}

fn floor() -> MeshData {
    let corner = |x: f32, z: f32| MeshVertex {
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [x, z],
        color: [1.0; 4],
    };
    MeshData {
        vertices: vec![
            corner(-8.0, 8.0),
            corner(8.0, 8.0),
            corner(8.0, -8.0),
            corner(-8.0, -8.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn at(mesh: MeshId, [x, y, z]: [f32; 3], material: Material) -> Instance {
    Instance {
        id: 1,
        mesh,
        transform: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [x, y, z, 1.0],
        ],
        material,
        tint: [0.2, 0.7, 0.4],
        casts_shadow: true,
        decal: false,
    }
}

const SUN: Light = Light {
    id: 9,
    kind: LightKind::Sun,
    position: [0.0; 3],
    direction: [0.0, -1.0, 0.0],
    color: [1.0; 3],
    intensity: 2.0,
    range: 0.0,
    casts_shadow: true,
};

const CLOUD: Volume = Volume {
    kind: VolumeKind::Cloud,
    center: [0.0, 1.0, -2.0],
    axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    half: [2.0, 1.0, 1.0],
    color: [1.0; 3],
    density: 4.0,
    scale: 1.0,
    cover: 0.8,
    softness: 0.4,
    forward: 0.5,
    drift: [0.0; 3],
    steps: 24,
};

fn from_front(orthographic: bool) -> Eye {
    Eye {
        position: [0.0, 0.0, 6.0],
        target: [0.0; 3],
        up: [0.0, 1.0, 0.0],
        height: if orthographic { 4.0 } else { 0.7 },
        orthographic,
        near: 0.1,
        far: 50.0,
    }
}

/// Only light and surfaces, without effects.
fn bare() -> ViewSettings {
    ViewSettings {
        tone_map: ToneMap::Linear,
        grid: false,
        occlusion: 0.0,
        bloom: 0.0,
        ..ViewSettings::default()
    }
}

fn empty(eye: Eye, settings: ViewSettings) -> Frame<'static> {
    Frame {
        eye,
        settings,
        instances: &[],
        lights: &[],
        particles: &[],
        volumes: &[],
        lines: &[],
        lines_on_top: &[],
        triangles_on_top: &[],
        selected: &[],
    }
}

fn picture(renderer: &mut StudioRenderer, frame: &Frame<'_>) -> Picture {
    renderer.draw(frame).expect("the picture is drawn");
    render::block_on(renderer.read_pixels().expect("there is a picture")).expect("it is read back")
}

/// Linear brightness of a pixel.
fn light(picture: &Picture, x: u32, y: u32) -> f32 {
    let start = ((y * picture.width + x) * 4) as usize;
    let green = f32::from(picture.rgba[start + 1]) / 255.0;
    ((green + 0.055) / 1.055).powf(2.4)
}

#[test]
fn shaders_are_valid() {
    for (name, source) in shader_modules() {
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32,
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
    }
}

/// A white body in a uniform white sky sends back all light, so it can not be told from the sky.
#[test]
fn white_bodies_vanish_in_a_white_sky() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_sky(64, 32, &vec![0.5; 64 * 32 * 3]);
    let ball = renderer.add_mesh(&ball());
    for metallic in [0.0, 1.0] {
        for roughness in [0.1, 0.5, 1.0] {
            let white = Material {
                base_color: [1.0; 4],
                metallic,
                roughness,
                ..Material::default()
            };
            let instances = [at(ball, [0.0; 3], white)];
            let frame = Frame {
                instances: &instances,
                ..empty(from_front(false), bare())
            };
            let picture = picture(&mut renderer, &frame);
            assert!((light(&picture, 3, 3) - 0.5).abs() < 0.01, "the sky");
            for x in [100, 130, 160] {
                let seen = light(&picture, x, 100) / 0.5;
                assert!(
                    (0.93..1.05).contains(&seen),
                    "metal {metallic}, roughness {roughness}, pixel {x}: {seen}"
                );
            }
        }
    }
}

#[test]
fn shadows_darken_the_floor() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ball = renderer.add_mesh(&ball());
    let floor = renderer.add_mesh(&floor());
    let gray = Material::default();
    let instances = [at(floor, [0.0; 3], gray), at(ball, [0.0, 3.0, 0.0], gray)];
    let spot = Light {
        kind: LightKind::Spot {
            inner: 0.5,
            outer: 0.6,
        },
        position: [0.0, 9.0, 0.0],
        intensity: 160.0,
        ..SUN
    };
    for lamp in [SUN, spot] {
        for orthographic in [false, true] {
            let lights = [lamp];
            let settings = ViewSettings {
                environment: 0.0,
                ..bare()
            };
            // Below the ball, to look at the floor from the side.
            let eye = Eye {
                position: [0.0, 1.5, 6.0],
                ..from_front(orthographic)
            };
            let frame = Frame {
                instances: &instances,
                lights: &lights,
                ..empty(eye, settings)
            };
            let dark = picture(&mut renderer, &frame);
            let frame = Frame {
                settings: ViewSettings {
                    shadows: false,
                    ..settings
                },
                ..frame
            };
            let bright = picture(&mut renderer, &frame);
            let (inside, outside) = ([100, 100], [185, 100]);
            let share = |[x, y]: [u32; 2]| light(&dark, x, y) / light(&bright, x, y);
            let name = format!("{:?}, orthographic {orthographic}", lamp.kind);
            assert!(light(&bright, 100, 100) > 0.05, "{name}: no light");
            assert!(share(inside) < 0.02, "{name}: {}", share(inside));
            assert!(share(outside) > 0.98, "{name}: {}", share(outside));
        }
    }
}

/// A lamp that is only part of the sky, like a softbox.
#[test]
fn a_lamp_in_the_sky_throws_a_shadow() {
    const WIDTH: usize = 128;
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut sky = vec![0.2; WIDTH * WIDTH / 2 * 3];
    sky[..WIDTH * 6 * 3].fill(40.0);
    renderer.set_sky(WIDTH as u32, WIDTH as u32 / 2, &sky);
    let ball = renderer.add_mesh(&ball());
    let floor = renderer.add_mesh(&floor());
    let gray = Material::default();
    let instances = [at(floor, [0.0; 3], gray), at(ball, [0.0, 3.0, 0.0], gray)];
    let eye = Eye {
        position: [0.0, 1.5, 6.0],
        ..from_front(false)
    };
    let pictures = [true, false].map(|shadows| {
        let settings = ViewSettings {
            environment: 0.05,
            shadows,
            ..bare()
        };
        let frame = Frame {
            instances: &instances,
            ..empty(eye, settings)
        };
        picture(&mut renderer, &frame)
    });
    let [dark, bright] = &pictures;
    let share = |x: u32| light(dark, x, 100) / light(bright, x, 100);
    assert!(light(bright, 100, 100) > 0.05, "no light");
    assert!(share(100) < 0.5, "below the ball: {}", share(100));
    assert!(share(185) > 0.97, "beside it: {}", share(185));
}

/// A ball of glass is a lens, so what glows behind it looks larger.
#[test]
fn glass_bends_what_is_behind_it() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ball = renderer.add_mesh(&ball());
    for samples in [1, 4] {
        let seen = [1.0, 1.5].map(|refraction| {
            let glass = Material {
                base_color: [1.0, 1.0, 1.0, 0.05],
                roughness: 0.05,
                refraction,
                ..Material::default()
            };
            let glowing = Material {
                emissive: [0.8; 3],
                ..Material::default()
            };
            let instances = [
                at(ball, [0.0, 0.0, -4.0], glowing),
                at(ball, [0.0; 3], glass),
            ];
            let settings = ViewSettings {
                environment: 0.0,
                samples,
                ..bare()
            };
            let frame = Frame {
                instances: &instances,
                ..empty(from_front(false), settings)
            };
            light(&picture(&mut renderer, &frame), 135, 100)
        });
        let [straight, bent] = seen;
        assert!(straight < 0.1, "{samples} samples, straight: {straight}");
        assert!(bent > 0.5, "{samples} samples, bent: {bent}");
    }
}

#[test]
fn an_object_can_have_its_own_shading() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ball = renderer.add_mesh(&ball());
    let own = Material {
        shading: Some(Shading::Normals),
        ..Material::default()
    };
    let instances = [
        at(ball, [-1.0, 0.0, 0.0], own),
        at(ball, [1.0, 0.0, 0.0], Material::default()),
    ];
    let mut draw = |shading| {
        let settings = ViewSettings { shading, ..bare() };
        let frame = Frame {
            instances: &instances,
            lights: &[SUN],
            ..empty(from_front(true), settings)
        };
        let calls = renderer.draw(&frame).unwrap().draw_calls;
        (picture(&mut renderer, &frame), calls)
    };
    let ((lit, calls), (clay, _)) = (draw(Shading::Pbr), draw(Shading::Clay));
    let (left, right) = ([50, 90], [150, 90]);
    let at = |picture: &Picture, [x, y]: [u32; 2]| light(picture, x, y);
    assert_eq!(at(&lit, left), at(&clay, left));
    assert_ne!(at(&lit, right), at(&clay, right));
    // Both objects share a draw call, in the picture as well as in the shadows.
    assert!(calls <= 5, "{calls} draw calls");
}

#[test]
fn shadows_follow_what_moves_and_stay_when_nothing_does() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ball = renderer.add_mesh(&ball());
    let floor = renderer.add_mesh(&floor());
    let settings = ViewSettings {
        environment: 0.0,
        ..bare()
    };
    let eye = Eye {
        position: [0.0, 1.5, 6.0],
        ..from_front(true)
    };
    let mut draw = |x: f32| {
        let gray = Material::default();
        let instances = [at(floor, [0.0; 3], gray), at(ball, [x, 3.0, 0.0], gray)];
        let frame = Frame {
            instances: &instances,
            lights: &[SUN],
            ..empty(eye, settings)
        };
        let report = renderer.draw(&frame).unwrap();
        let seen = picture(&mut renderer, &frame);
        ([25, 175].map(|x| light(&seen, x, 100)), report.triangles)
    };
    let ([left, right], _) = draw(-1.5);
    assert!(left < 0.02 && right > 0.05, "{left} {right}");
    let ([left, right], moved) = draw(1.5);
    assert!(right < 0.02 && left > 0.05, "{left} {right}");
    let (same, still) = draw(1.5);
    assert_eq!(same, [left, right]);
    assert!(
        still < moved,
        "the shadows are not drawn again: {still} of {moved}"
    );
}

/// Light that goes through water fades with the length of its way, which ends early at a body inside.
#[test]
fn deep_water_takes_light_away() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ball = renderer.add_mesh(&ball());
    let water = Material {
        base_color: [0.5, 0.5, 0.5, 0.0],
        roughness: 0.05,
        refraction: 1.33,
        clear: 1.0,
        ..Material::default()
    };
    let glowing = Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        emissive: [0.8; 3],
        ..Material::default()
    };
    let sized = |size: f32, z: f32| {
        let mut body = at(ball, [0.0, 0.0, z], glowing);
        (0..3).for_each(|k| body.transform[k][k] = size);
        body
    };
    // The ball is 2 m thick, and the light of a body in its middle comes 0.75 m far.
    for (behind, way) in [(sized(6.0, -9.0), 2.0), (sized(0.25, 0.0), 0.75)] {
        for samples in [1, 4] {
            let instances = [at(ball, [0.0; 3], water), behind];
            let settings = ViewSettings {
                environment: 0.0,
                samples,
                ..bare()
            };
            let frame = Frame {
                instances: &instances,
                ..empty(from_front(false), settings)
            };
            let seen = light(&picture(&mut renderer, &frame), 100, 100);
            let wanted = 0.8 * 0.5_f32.powf(way);
            assert!(
                (seen - wanted).abs() < 0.02,
                "{seen} after {way} m, not {wanted}"
            );
        }
    }
}

/// wgpu panics on a wrong use of the graphics card, so drawing is the test.
#[test]
fn all_settings_draw() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ball = renderer.add_mesh(&ball());
    let floor = renderer.add_mesh(&floor());
    let map = renderer.add_texture(2, 2, &[200; 16], true);
    let clear = Material {
        base_color: [0.5, 0.7, 0.9, 0.4],
        ..Material::default()
    };
    let mapped = Material {
        base_map: Some(map),
        normal_map: Some(map),
        orm_map: Some(map),
        clearcoat: 1.0,
        ..Material::default()
    };
    let mut decal = at(floor, [0.0, 0.0, 0.0], clear);
    decal.decal = true;
    let instances = [
        at(floor, [0.0; 3], Material::default()),
        at(ball, [-1.0, 1.0, 0.0], mapped),
        at(ball, [1.0, 1.0, 0.0], clear),
        decal,
    ];
    let particles = [1.0, 0.5].map(|alpha| Particle {
        center: [alpha, 0.5, 2.0],
        radius: 0.2,
        color: [0.2, 0.4, 0.9, alpha],
    });
    let ends = [[-1.0, 0.0, 0.0], [1.0, 2.0, 0.0], [1.0, 0.0, 1.0]].map(|position| OverlayVertex {
        position,
        color: [1.0, 0.5, 0.2, 1.0],
    });
    let lights = [
        SUN,
        Light {
            kind: LightKind::Point,
            position: [0.0, 3.0, 0.0],
            ..SUN
        },
    ];
    let shadings = [
        Shading::Pbr,
        Shading::Matte,
        Shading::Phong,
        Shading::Toon,
        Shading::Clay,
        Shading::Flat,
        Shading::Albedo,
        Shading::Normals,
        Shading::Depth,
        Shading::Roughness,
        Shading::Metallic,
        Shading::Uv,
        Shading::Id,
        Shading::Environment,
        Shading::Gooch,
        Shading::Hatching,
        Shading::Ink,
        Shading::Halftone,
        Shading::XRay,
        Shading::Blueprint,
    ];
    let tone_maps = [
        ToneMap::Linear,
        ToneMap::Reinhard,
        ToneMap::Aces,
        ToneMap::Agx,
        ToneMap::Neutral,
    ];
    let mut seen = Vec::new();
    for (i, shading) in shadings.into_iter().enumerate() {
        let settings = ViewSettings {
            shading,
            tone_map: tone_maps[i % tone_maps.len()],
            samples: if i % 2 == 0 { 4 } else { 1 },
            fxaa: i % 3 == 0,
            wireframe: i % 4 == 0,
            pixel_art: if i % 7 == 6 { 4.0 } else { 0.0 },
            ..ViewSettings::default()
        };
        let frame = Frame {
            instances: &instances,
            lights: &lights,
            particles: &particles,
            volumes: &[CLOUD],
            lines: &ends[..2],
            lines_on_top: &ends[..2],
            triangles_on_top: &ends,
            selected: &[1],
            ..empty(from_front(i % 5 == 0), settings)
        };
        seen.push(picture(&mut renderer, &frame).rgba);
    }
    for (i, a) in seen.iter().enumerate() {
        assert!(seen[..i].iter().all(|b| a != b), "{:?}", shadings[i]);
    }

    renderer.resize(0, 50);
    assert!(renderer
        .draw(&empty(from_front(false), bare()))
        .is_ok_and(|report| report.draw_calls == 0));
    renderer.resize(64, 48);
    let small = picture(&mut renderer, &empty(from_front(false), bare()));
    assert_eq!([small.width, small.height], [64, 48]);
}
