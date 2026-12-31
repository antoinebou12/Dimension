//! Scenes in which light is hard to find, each one for another reason.

use super::scenes::{painted, room, sphere};
use super::{Camera, Material, Object, Scene, Shape};
use crate::rendering::vector::{Vec3, vec3};

/// The roughness of the four plates, from the back to the front.
const PLATES: [f64; 4] = [0.08, 0.15, 0.24, 0.37];
/// The radius of the four lamps, from the left to the right.
const LAMPS: [f64; 4] = [0.05, 0.15, 0.4, 0.9];
const TINTS: [Vec3; 4] = [
    vec3(1.0, 0.5, 0.26),
    vec3(1.0, 0.82, 0.42),
    vec3(0.5, 0.95, 0.68),
    vec3(0.45, 0.68, 1.0),
];

/// Four round lamps above four metal plates, from almost a mirror to rough.
///
/// All lamps send out the same light in total, so the small ones are very bright. Each plate is
/// tilted so that you see the lamps in its middle. `roughness` and `size` multiply the roughness of
/// all plates and the radius of all lamps.
///
/// Veach and Guibas have used such a scene in 1995 to show that no single way to look for light is
/// good for all of it.
#[must_use]
pub fn plates(roughness: f64, size: f64) -> (Scene, Camera) {
    let eye = vec3(0.0, 4.4, 13.0);
    let lamps = vec3(0.0, 3.5, -1.2);
    let mut objects = vec![
        painted(
            vec3(-9.0, 0.0, -4.0),
            vec3(0.0, 0.0, 16.0),
            vec3(18.0, 0.0, 0.0),
            vec3(0.24, 0.24, 0.26),
        ),
        painted(
            vec3(-9.0, 0.0, -4.0),
            vec3(18.0, 0.0, 0.0),
            vec3(0.0, 9.0, 0.0),
            vec3(0.24, 0.24, 0.26),
        ),
    ];
    for (i, plate) in PLATES.into_iter().enumerate() {
        let step = i as f64;
        let middle = vec3(
            0.0,
            1.75 - 0.62 * step + 0.045 * step * step,
            0.2 + 1.12 * step,
        );
        // The normal of a mirror is in the middle between the two directions.
        let normal = ((eye - middle).unit() + (lamps - middle).unit()).unit();
        let across = vec3(7.4, 0.0, 0.0);
        let deep = across.cross(normal).unit() * 1.02;
        objects.push(Object::new(
            Shape::quad(middle - (across + deep) * 0.5, deep, across),
            Material::RoughMetal {
                color: vec3(0.9, 0.9, 0.92),
                roughness: (plate * roughness).clamp(0.0, 1.0),
            },
        ));
    }
    for (i, (radius, tint)) in LAMPS.into_iter().zip(TINTS).enumerate() {
        let radius = radius * size;
        let place = lamps + vec3([-3.1, -1.35, 0.55, 2.75][i], 0.0, 0.0);
        objects.push(Object::lamp(
            sphere(place, radius),
            tint * (1.5 / (radius * radius)),
        ));
    }
    let camera = Camera::new(eye, vec3(0.0, 1.95, 0.0), 0.44);
    (Scene::new(objects, Vec3::ZERO), camera)
}

/// A glass ball and a golden ring on a table, and one small lamp.
///
/// Both collect light like a lens, and the bright shapes that they draw on the table are called
/// caustics. A ray to the lamp cannot find that light, because the glass and the ring bend its way.
/// `turn` is where the lamp stands around the table, in radians.
#[must_use]
pub fn caustics(turn: f64) -> (Scene, Camera) {
    let (sin, cos) = turn.sin_cos();
    let gold = Material::Mirror(vec3(0.98, 0.76, 0.38));
    let objects = vec![
        painted(
            vec3(-6.0, 0.0, -3.0),
            vec3(0.0, 0.0, 9.0),
            vec3(12.0, 0.0, 0.0),
            vec3(0.7, 0.66, 0.6),
        ),
        painted(
            vec3(-6.0, 0.0, -3.0),
            vec3(12.0, 0.0, 0.0),
            vec3(0.0, 6.0, 0.0),
            vec3(0.16, 0.24, 0.34),
        ),
        // The things float a little, so that light can get out below them.
        Object::new(sphere(vec3(0.74, 0.452, -0.1), 0.45), Material::Glass(1.5)),
        Object::new(
            Shape::Tube {
                center: vec3(-0.62, 0.171, 0.22),
                radius: 0.56,
                half: 0.17,
            },
            gold,
        ),
        Object::lamp(
            sphere(vec3(2.9 * sin, 2.5, 2.9 * cos), 0.09),
            vec3(1.0, 0.93, 0.82) * 620.0,
        ),
    ];
    let camera = Camera::new(vec3(0.0, 3.1, 4.0), vec3(0.04, 0.12, 0.1), 0.5);
    (Scene::new(objects, Vec3::ZERO), camera)
}

/// The room of [`cornell_box`](super::cornell_box), but a plate below the lamp sends all of its
/// light to the ceiling first.
///
/// Almost no point of the room sees the lamp, so asking it is of no use. Most rooms are like that in
/// parts: a floor lamp, a window behind a curtain, or a corridor with the light in the next room.
#[must_use]
pub fn hidden_lamp() -> (Scene, Camera) {
    let side = |half: f64| [vec3(2.0 * half, 0.0, 0.0), vec3(0.0, 0.0, 2.0 * half)];
    let [across, deep] = side(0.3);
    let lamp = Shape::quad(vec3(-0.3, 1.52, -0.3), deep, across);
    let [across, deep] = side(0.36);
    let shade = painted(vec3(-0.36, 1.5, -0.36), across, deep, vec3(0.3, 0.3, 0.32));
    room(vec![Object::lamp(lamp, vec3(34.0, 30.0, 24.0)), shade])
}
