//! What the 3D space hands to the renderer: shadings, skies, liquids, clouds and decals.

use editor::solid::Solid;
use editor::space::{Drawing, Item, Space};
use parse::json::{Value, json};
use render::studio::{Shading, VolumeKind};

fn add(solid: &mut Solid, kind: &str, at: [f32; 3]) -> u32 {
    solid.add(kind, Some(at), None).unwrap()[0]
}

fn drawing(solid: &Solid) -> Drawing {
    let mut out = Drawing::default();
    solid.draw(&[], &mut out);
    out
}

fn items(drawing: &Drawing, id: u32) -> Vec<&Item> {
    drawing.items.iter().filter(|item| item.id == id).collect()
}

#[test]
fn an_object_can_have_a_shading_of_its_own() {
    let mut solid = Solid::new();
    let own = add(&mut solid, "box", [0.0; 3]);
    let other = add(&mut solid, "box", [2.0, 0.0, 0.0]);
    let decal = add(&mut solid, "decal", [0.0, 1.0, 0.0]);
    let shading = |solid: &Solid, id| items(&drawing(solid), id)[0].material.shading;
    let mut set = |id: Option<u32>, path: &str, value: Value| solid.set(id, path, &value);
    set(None, "render.shading", json!("toon")).unwrap();
    set(Some(own), "material.shading", json!("hatching")).unwrap();
    let wrong = set(Some(own), "material.shading", json!("glitter")).unwrap_err();
    assert!(wrong.contains("material.shading"), "{wrong}");
    assert_eq!(solid.view().shading, Shading::Toon);
    assert_eq!(shading(&solid, own), Some(Shading::Hatching));
    assert_eq!(shading(&solid, other), None);
    // A picture follows the object that it lies on.
    assert_eq!(shading(&solid, decal), Some(Shading::Hatching));
    // The same mesh is shared, so both boxes still fit into one draw call.
    let out = drawing(&solid);
    assert_eq!(items(&out, own)[0].key, items(&out, other)[0].key);
}

#[test]
fn a_sky_lights_the_scene_at_once_and_gets_sharp_later() {
    let mut solid = Solid::new();
    solid.set(None, "sky.preset", &json!("studio")).unwrap();
    let first = solid.sky();
    assert!(first.sharp.is_none() && first.width >= 128);
    while solid.sky().sharp.is_none() {
        solid.polish_sky(50.0);
    }
    let later = solid.sky();
    // The light stays, only the picture behind the scene is another one.
    assert_eq!(first.key, later.key);
    assert!(later.sharp.unwrap().width >= 4 * first.width);
    assert!(later.backdrop.unwrap().width as u32 >= 4 * first.width);

    // Hills are sharp from the start.
    solid.set(None, "sky.preset", &json!("night")).unwrap();
    assert!(solid.sky().backdrop.unwrap().ground.unwrap().hills > 0);
    let view = solid.view();
    assert!(view.stars > 0.0 && view.sky_disk.is_some());
}

#[test]
fn a_liquid_is_one_surface_or_balls() {
    let mut solid = Solid::new();
    let water = add(&mut solid, "water", [0.0; 3]);
    (0..5).for_each(|_| solid.step());
    let out = drawing(&solid);
    assert!(out.fluid.len() > 100 && out.particles.is_empty() && items(&out, water).is_empty());

    let mut still = Drawing::default();
    Space::draw_still(&solid, &mut still);
    let [mesh] = items(&still, water)[..] else {
        panic!("one mesh for the water");
    };
    assert!(still.fluid.is_empty() && mesh.mesh.indices.len() > 300);

    solid.set(None, "render.water", &json!("balls")).unwrap();
    let balls = drawing(&solid);
    assert_eq!(balls.particles.len(), out.fluid.len());
    assert!(balls.fluid.is_empty());
}

#[test]
fn clouds_drift_with_the_wind_and_have_no_body() {
    let mut solid = Solid::new();
    let bodies = solid.stats().bodies;
    let cloud = add(&mut solid, "cloud", [0.0; 3]);
    add(&mut solid, "fog", [0.0; 3]);
    solid
        .set(Some(cloud), "cloud.wind", &json!([2.0, 0.0, 0.0]))
        .unwrap();
    assert_eq!(solid.stats().bodies, bodies);
    let first = drawing(&solid).volumes;
    let kinds: Vec<_> = first.iter().map(|v| v.kind).collect();
    assert_eq!(kinds, [VolumeKind::Cloud, VolumeKind::Fog]);
    (0..60).for_each(|_| solid.step());
    let later = drawing(&solid).volumes;
    let moved = later[0].drift[0] - first[0].drift[0];
    assert!((moved.abs() - 2.0).abs() < 1e-3, "{moved} m in a second");
    assert_eq!(later[0].center, first[0].center);
}

#[test]
fn a_decal_reaches_over_neighbors_in_the_order_of_layers() {
    let mut solid = Solid::new();
    for x in [-0.5, 0.5] {
        add(&mut solid, "box", [x, 0.0, 0.0]);
    }
    let lower = add(&mut solid, "decal", [-0.02, 1.0, 0.0]);
    let upper = add(&mut solid, "decal", [-0.3, 1.0, 0.0]);
    assert_eq!(items(&drawing(&solid), lower).len(), 1);
    let mut set = |id, path: &str, value: Value| solid.set(Some(id), path, &value).unwrap();
    set(lower, "decal.wide", json!(true));
    set(lower, "decal.layer", json!(2));
    set(upper, "decal.layer", json!(1));
    let out = drawing(&solid);
    assert_eq!(items(&out, lower).len(), 2);
    let decals: Vec<u32> = out.items.iter().filter(|i| i.decal).map(|i| i.id).collect();
    assert_eq!(decals, [upper, lower, lower]);
}
