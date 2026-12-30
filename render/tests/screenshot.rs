//! Pictures of the engine, drawn without a window.

#![cfg(not(target_arch = "wasm32"))]

use algorithms::rendering::sky::Sky;
use render::places::{place, PLACES};
use render::{block_on, Engine, EntityId, Ground, Primitive, Primitive3D, ViewMode};

const SIZE: usize = 96;

/// `None` on machines without a graphics card.
fn engine() -> Option<Engine> {
    match block_on(Engine::headless(SIZE as u32, SIZE as u32)) {
        Ok(engine) => Some(engine),
        Err(error) => {
            eprintln!("skipped: {error}");
            None
        }
    }
}

fn add_ball(engine: &mut Engine, color: [f32; 4]) -> EntityId {
    let world = engine.world_mut();
    let ball = world.spawn(world.root_entity());
    world.set_primitive(ball, Primitive::ThreeD(Primitive3D::Sphere));
    world.set_color(ball, color);
    ball
}

/// Sum of the colors of all pixels in a square around the middle.
fn middle(engine: &mut Engine) -> [i64; 3] {
    engine.render_frame().unwrap();
    let mut pixels = Vec::new();
    engine.snap_rect(&mut pixels, SIZE / 2 - 4, SIZE / 2 - 4, 8, 8);
    assert_eq!(pixels.len(), 3 * 8 * 8);
    std::array::from_fn(|c| {
        pixels
            .iter()
            .skip(c)
            .step_by(3)
            .map(|v| i64::from(*v))
            .sum()
    })
}

#[test]
fn pictures_have_the_right_side_up() {
    let Some(mut engine) = engine() else {
        return;
    };
    let mut rgb = vec![0.02; 64 * 32 * 3];
    rgb[..64 * 16 * 3].fill(0.8);
    engine.set_sky(&Sky::new(64, 32, rgb).unwrap());
    engine.camera_mut().set_orbit(0.0, 0.0, 3.0, [0.0; 3]);
    engine.render_frame().unwrap();

    let picture = engine.snap_image().unwrap();
    let mut pixels = Vec::new();
    engine.snap(&mut pixels);
    assert_eq!(pixels.len(), 3 * SIZE * SIZE);
    let [first, last] = [picture.data[0], picture.data[4 * (SIZE * SIZE - 1)]];
    assert!(first > last + 100, "{first} above, {last} below");
    assert_eq!([pixels[0], pixels[3 * SIZE * (SIZE - 1)]], [last, first]);
}

#[test]
fn a_ball_shows_its_color_material_and_place() {
    let Some(mut engine) = engine() else {
        return;
    };
    let ball = add_ball(&mut engine, [0.1, 0.8, 0.1, 1.0]);
    let [red, green, blue] = middle(&mut engine);
    assert!(green > 2 * red && green > 2 * blue, "{red} {green} {blue}");

    // A mirror shows the place around it.
    engine.world_mut().set_color(ball, [1.0; 4]);
    engine.world_mut().get_mut(ball).unwrap().material = Some("Mirror".to_owned());
    let mut seen = Vec::new();
    for name in PLACES {
        engine.set_place(name).unwrap();
        seen.push(middle(&mut engine));
    }
    assert!(
        seen[0] != seen[1] && seen[1] != seen[2] && seen[2] != seen[0],
        "{seen:?}"
    );
    assert!(place("nowhere").is_err());
}

#[test]
fn every_view_and_material_draws() {
    let Some(mut engine) = engine() else {
        return;
    };
    let ball = add_ball(&mut engine, [0.9, 0.5, 0.2, 1.0]);
    engine.ground = Some(Ground::new(-0.5, 2.0, "Bricks"));
    let mut pictures = Vec::new();
    for view in [
        ViewMode::Wireframe,
        ViewMode::VertexPoints,
        ViewMode::Normals,
        ViewMode::ColorMap,
        ViewMode::Phong,
    ] {
        engine.set_view_mode(view);
        engine.render_frame().unwrap();
        pictures.push(engine.snap_image().unwrap().data);
    }
    engine.set_view_mode(ViewMode::Solid);
    for name in engine.materials.keys().cloned().collect::<Vec<_>>() {
        engine.world_mut().get_mut(ball).unwrap().material = Some(name);
        engine.render_frame().unwrap();
        pictures.push(engine.snap_image().unwrap().data);
    }
    let count = pictures.len();
    pictures.sort();
    pictures.dedup();
    assert_eq!(pictures.len(), count, "two of the pictures are the same");
}
