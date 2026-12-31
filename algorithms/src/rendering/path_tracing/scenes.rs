//! Rooms for pictures and tests.

use super::{Base, Camera, MEASURED, Material, Medium, Object, Scene, Shape};
use crate::rendering::vector::{Vec3, vec3};

/// A flat piece that sends light into all directions.
pub(super) fn painted(corner: Vec3, u: Vec3, v: Vec3, color: Vec3) -> Object {
    Object::new(Shape::quad(corner, u, v), Material::Diffuse(color))
}

pub(super) fn sphere(center: Vec3, radius: f64) -> Shape {
    Shape::Sphere { center, radius }
}

/// A room with one lamp, two colored walls, a block, a mirror ball and a glass ball, and a camera in
/// front of it.
///
/// Rooms like this are the usual test for programs that compute light, since one was built and
/// measured at Cornell University in 1984. Here, you can see soft shadows, walls that color their
/// neighbors, and the bright spot under the glass.
#[must_use]
pub fn cornell_box() -> (Scene, Camera) {
    room(vec![Object::lamp(
        Shape::quad(
            vec3(-0.3, 1.999, -0.3),
            vec3(0.6, 0.0, 0.0),
            vec3(0.0, 0.0, 0.6),
        ),
        vec3(17.0, 15.0, 12.0),
    )])
}

/// The room of [`cornell_box`] with other lamps.
pub(super) fn room(lamps: Vec<Object>) -> (Scene, Camera) {
    let (right, up, deep) = (
        vec3(2.0, 0.0, 0.0),
        vec3(0.0, 2.0, 0.0),
        vec3(0.0, 0.0, 2.0),
    );
    let white = vec3(0.74, 0.73, 0.7);
    let low = vec3(-1.0, 0.0, -1.0);
    let mut objects = vec![
        painted(low, deep, right, white),
        painted(low + up, right, deep, white),
        painted(low, right, up, white),
        painted(low, up, deep, vec3(0.72, 0.24, 0.09)),
        painted(low + right, deep, up, vec3(0.1, 0.32, 0.68)),
    ];
    objects.extend(lamps);
    objects.extend([
        Object::new(
            sphere(vec3(0.42, 0.421, -0.35), 0.42),
            Material::Mirror(vec3(0.95, 0.95, 0.95)),
        ),
        // The balls float a little. If the floor were inside of the glass, light could not get out.
        Object::new(sphere(vec3(-0.05, 0.271, 0.5), 0.27), Material::Glass(1.5)),
    ]);
    // The block has no bottom, because nobody can see it.
    let (a, b) = (vec3(0.55, 0.0, 0.17), vec3(0.17, 0.0, -0.55));
    let (base, tall) = (vec3(-0.83, 0.0, -0.17), vec3(0.0, 1.15, 0.0));
    for (corner, u, v) in [
        (base, a, tall),
        (base + a, b, tall),
        (base + a + b, -a, tall),
        (base + b, -b, tall),
        (base + tall, a, b),
    ] {
        objects.push(painted(corner, u, v, white));
    }
    let camera = Camera::new(vec3(0.0, 1.0, 4.4), vec3(0.0, 1.0, 0.0), 0.575);
    (Scene::new(objects, Vec3::ZERO), camera)
}

/// A ball of the gallery.
#[derive(Debug, Clone, PartialEq)]
pub struct Exhibit {
    /// What the ball is made of.
    pub name: String,
    /// The middle of the ball.
    pub center: Vec3,
    /// How large it is.
    pub radius: f64,
    /// The material.
    pub material: Material,
}

/// The balls of the gallery have this radius, which stands for 15 mm.
const BALL: f64 = 0.27;
/// How many millimeters a length of 1 is in the gallery.
const MILLIMETERS: f64 = 15.0 / BALL;
/// The size of one step of the stairs: width per ball, height and depth.
const STAIR: Vec3 = vec3(0.68, 0.52, 0.62);

const GOLD: Vec3 = vec3(1.0, 0.77, 0.34);
const SILVER: Vec3 = vec3(0.97, 0.96, 0.92);

/// A ball that is `millimeters` for each length of 1, filled with a measured material.
fn filled(name: &str, roughness: f64, millimeters: f64) -> Option<Material> {
    let real = MEASURED.iter().find(|real| real.name == name)?;
    Some(Material::Dielectric {
        index: real.index,
        roughness,
        inside: real.medium.scaled(millimeters),
    })
}

/// The materials of one step of the stairs, from left to right.
fn row_of(step: usize) -> [(String, Material); 5] {
    let rough = [0.0, 0.25, 0.5, 0.75, 1.0];
    match step {
        0 => rough.map(|roughness| {
            let color = GOLD;
            let gold = Material::RoughMetal { color, roughness };
            (format!("Gold, roughness {roughness}"), gold)
        }),
        1 => rough.map(|roughness| {
            let glass = Material::Dielectric {
                index: 1.5,
                roughness,
                inside: Medium::CLEAR,
            };
            (format!("Glass, roughness {roughness}"), glass)
        }),
        2 => ["Skin", "Whole milk", "Marble", "Potato", "Ketchup"].map(|name| {
            let real = filled(name, 0.3, MILLIMETERS);
            (name.to_owned(), real.unwrap_or(Material::Glass(1.5)))
        }),
        _ => [
            ("Silver mirror", Material::Mirror(SILVER)),
            (
                "Green glass",
                Material::Dielectric {
                    index: 1.5,
                    roughness: 0.0,
                    inside: Medium::tinted(vec3(3.2, 0.5, 2.2)),
                },
            ),
            (
                "Soap bubble",
                Material::Film {
                    index: 1.33,
                    thickness: [620.0, 160.0],
                },
            ),
            (
                "Glazed pottery",
                Material::Coated {
                    base: Base::Paint(vec3(0.05, 0.22, 0.62)),
                    index: 1.5,
                    roughness: 0.0,
                },
            ),
            (
                "Car paint",
                Material::Coated {
                    base: Base::Metal {
                        color: vec3(0.78, 0.06, 0.09),
                        roughness: 0.55,
                    },
                    index: 1.5,
                    roughness: 0.0,
                },
            ),
        ]
        .map(|(name, material)| (name.to_owned(), material)),
    }
}

fn exhibits() -> Vec<Exhibit> {
    let mut balls = Vec::new();
    for step in 0..4 {
        for (i, (name, material)) in row_of(step).into_iter().enumerate() {
            balls.push(Exhibit {
                name,
                center: vec3(
                    (i as f64 - 2.0) * STAIR.x,
                    step as f64 * STAIR.y + BALL + 0.002,
                    -(step as f64) * STAIR.z,
                ),
                radius: BALL,
                material,
            });
        }
    }
    balls
}

/// Two lamps for objects near the origin: a large one on the upper left and a narrow one on the
/// right. Large lamps make soft shadows, and their mirror images show the shape of smooth things.
fn studio_lamps() -> [Object; 2] {
    [
        Object::lamp(
            Shape::quad(
                vec3(-3.6, 2.4, 2.0),
                vec3(2.5, 1.0, 1.2),
                vec3(0.0, 1.9, -1.9),
            ),
            vec3(4.9, 4.6, 4.1),
        ),
        Object::lamp(
            Shape::quad(
                vec3(2.6, 0.3, 2.4),
                vec3(0.5, 0.0, -1.3),
                vec3(0.0, 2.8, 0.0),
            ),
            vec3(2.6, 3.2, 4.1),
        ),
    ]
}

/// Twenty balls on stairs, each from another material.
///
/// From the front to the back: gold and glass from smooth to frosted, things that light gets into,
/// and a mirror, colored glass, a soap bubble and two kinds of clear coat.
#[must_use]
pub fn gallery() -> (Scene, Camera, Vec<Exhibit>) {
    let balls = exhibits();
    let mut objects: Vec<_> = balls
        .iter()
        .map(|ball| Object::new(sphere(ball.center, ball.radius), ball.material))
        .collect();
    let wide = 6.0;
    let checks = Material::Checks {
        colors: [vec3(0.62, 0.6, 0.57), vec3(0.2, 0.24, 0.32)],
        size: 0.17,
    };
    for step in 0..4 {
        let (y, front) = (f64::from(step) * STAIR.y, (0.5 - f64::from(step)) * STAIR.z);
        // The first step is as deep as the floor in front of the stairs.
        let near = if step == 0 { 2.6 } else { front };
        let corner = vec3(-0.5 * wide, y, front - STAIR.z);
        let across = vec3(wide, 0.0, 0.0);
        objects.push(Object::new(
            Shape::quad(corner, vec3(0.0, 0.0, near - front + STAIR.z), across),
            checks,
        ));
        // The front of the next step, or the wall behind the last one.
        let (height, color) = if step < 3 {
            (STAIR.y, vec3(0.42, 0.43, 0.46))
        } else {
            (2.5, vec3(0.1, 0.27, 0.36))
        };
        objects.push(painted(corner, across, vec3(0.0, height, 0.0), color));
    }
    objects.extend(studio_lamps());
    let camera = Camera::new(vec3(0.0, 2.55, 6.2), vec3(0.0, 0.98, -0.75), 0.375);
    (Scene::new(objects, vec3(0.2, 0.24, 0.3)), camera, balls)
}

/// A large ball and a block from the same material, with a strong lamp behind them.
///
/// Light from behind shows best what happens inside. The ball stands for a real one with this
/// radius in `millimeters`, because the same milk looks clearer in a drop than in a glass.
#[must_use]
pub fn sample_scene(material: Material, millimeters: f64) -> (Scene, Camera) {
    let radius = 0.52;
    let material = match material {
        Material::Dielectric {
            index,
            roughness,
            inside,
        } => Material::Dielectric {
            index,
            roughness,
            inside: inside.scaled(millimeters / radius),
        },
        other => other,
    };
    let floor = Material::Checks {
        colors: [vec3(0.66, 0.64, 0.6), vec3(0.16, 0.2, 0.28)],
        size: 0.32,
    };
    let objects = vec![
        Object::new(sphere(vec3(-0.5, radius + 0.002, 0.1), radius), material),
        Object::new(
            Shape::Block {
                center: vec3(0.62, 0.362, 0.0),
                half: vec3(0.26, 0.36, 0.36),
            },
            material,
        ),
        Object::new(
            Shape::quad(
                vec3(-4.0, 0.0, -2.4),
                vec3(0.0, 0.0, 7.0),
                vec3(8.0, 0.0, 0.0),
            ),
            floor,
        ),
        painted(
            vec3(-4.0, 0.0, -2.4),
            vec3(8.0, 0.0, 0.0),
            vec3(0.0, 4.0, 0.0),
            vec3(0.1, 0.27, 0.36),
        ),
        // Behind the objects, on the right.
        Object::lamp(
            Shape::quad(
                vec3(-0.6, 1.6, -2.0),
                vec3(3.0, 0.0, 0.3),
                vec3(0.0, 1.8, 0.5),
            ),
            vec3(8.0, 7.2, 6.0),
        ),
        // In front, on the left.
        Object::lamp(
            Shape::quad(
                vec3(-3.4, 1.3, 1.4),
                vec3(1.7, 0.0, 1.5),
                vec3(0.0, 2.2, 0.0),
            ),
            vec3(2.9, 3.2, 3.7),
        ),
    ];
    let camera = Camera::new(vec3(0.75, 1.25, 3.6), vec3(0.02, 0.46, 0.0), 0.46);
    (Scene::new(objects, vec3(0.2, 0.24, 0.3)), camera)
}

/// The white furnace: the balls of the gallery without any loss of light, in even gray light.
///
/// Each ball sends on exactly what it gets, so nothing must be visible. A material that adds or
/// loses light shows up.
#[must_use]
pub fn furnace() -> (Scene, Camera) {
    let (_, camera, balls) = gallery();
    let objects = balls
        .iter()
        .map(|ball| Object::new(sphere(ball.center, ball.radius), ball.material.whitened()))
        .collect();
    (Scene::new(objects, Vec3::ONE * 0.5), camera)
}
