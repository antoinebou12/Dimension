use algorithms::rendering::path_tracing::*;
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::statistic::Pcg32;
use std::f64::consts::PI;

const BOTH: [bool; 2] = [true, false];
/// So many bounces that chance ends the paths before.
const LONG: u32 = 1000;

fn settings(bounces: u32, ask_lamps: bool) -> Settings {
    Settings { bounces, ask_lamps }
}

fn sphere(center: Vec3, radius: f64) -> Shape {
    Shape::Sphere { center, radius }
}

/// The average of many paths along one ray, and the standard error of its red part.
fn average(scene: &Scene, ray: Ray, settings: Settings, count: u32) -> (Vec3, f64) {
    let mut random = Pcg32::new(3);
    let (mut sum, mut squares) = (Vec3::ZERO, 0.0);
    for _ in 0..count {
        let light = trace(scene, ray, settings, &mut random, |_| ());
        sum += light;
        squares += light.x * light.x;
    }
    let n = f64::from(count);
    let mean = sum * (1.0 / n);
    (mean, ((squares / n - mean.x * mean.x) / n).max(0.0).sqrt())
}

/// The white furnace: things that lose no light cannot be seen in even light.
#[test]
fn white_things_disappear_in_white_light() {
    let floor = Shape::quad(
        vec3(-3.0, -1.0, -7.0),
        vec3(0.0, 0.0, 6.0),
        vec3(6.0, 0.0, 0.0),
    );
    let things = vec![
        Object::new(
            sphere(vec3(-1.1, 0.0, -4.0), 1.0),
            Material::Diffuse(Vec3::ONE),
        ),
        Object::new(
            sphere(vec3(1.1, 0.0, -4.0), 1.0),
            Material::Mirror(Vec3::ONE),
        ),
        Object::new(sphere(vec3(0.0, 1.5, -3.5), 0.8), Material::Glass(1.5)),
        Object::new(floor, Material::Diffuse(Vec3::ONE)),
    ];
    let scene = Scene::new(things, Vec3::ONE);
    let camera = Camera::new(Vec3::ZERO, vec3(0.0, 0.0, -4.0), 1.2);
    for ask_lamps in BOTH {
        let mut film = Film::new(12, 12, 1);
        for index in (0..144).cycle().take(1440) {
            let settings = settings(LONG, ask_lamps);
            let light = film.sample(index, &scene, &camera, settings, |_| ());
            // Every single path gives the exact result, not only the average.
            assert!((light - Vec3::ONE).length() < 1e-9, "{light:?}");
        }
        assert!(film.noise(0..144) < 1e-6);
    }
}

/// Inside a glowing ball, the light is E (1 + c + c² + …) for the color c of the wall.
#[test]
fn a_closed_furnace_gives_the_sum_of_all_bounces() {
    let color = [0.6, 0.6, 0.0];
    let wall = Object {
        shape: sphere(Vec3::ZERO, 2.0),
        material: Material::Diffuse(vec3(color[0], color[1], color[2])),
        emission: vec3(2.0, 1.0, 5.0),
    };
    let scene = Scene::new(vec![wall], Vec3::ZERO);
    let ray = Ray {
        origin: vec3(0.3, 0.2, 0.1),
        direction: vec3(0.6, 0.0, 0.8),
    };
    for ask_lamps in BOTH {
        for bounces in [0, 1, 2, LONG] {
            let (mean, error) = average(&scene, ray, settings(bounces, ask_lamps), 20_000);
            let found: [f64; 3] = mean.into();
            for (i, emission) in [2.0, 1.0, 5.0].into_iter().enumerate() {
                let last = f64::powi(color[i], bounces as i32 + 1);
                let exact = emission * (1.0 - last) / (1.0 - color[i]);
                let limit = 5.0 * error + 1e-9;
                assert!(
                    (found[i] - exact).abs() < limit,
                    "{found:?} {exact} ± {error}"
                );
            }
        }
    }
}

/// The light below the middle of a square lamp follows from the angles to its sides.
#[test]
fn a_lamp_lights_a_floor_as_much_as_the_formula_says() {
    let (half, height) = (0.5_f64, 0.8_f64);
    let floor = Shape::quad(
        vec3(-9.0, 0.0, -9.0),
        vec3(0.0, 0.0, 18.0),
        vec3(18.0, 0.0, 0.0),
    );
    let lamp = Shape::quad(
        vec3(-half, height, -half),
        vec3(2.0 * half, 0.0, 0.0),
        vec3(0.0, 0.0, 2.0 * half),
    );
    let objects = vec![
        Object::new(floor, Material::Diffuse(vec3(0.5, 0.5, 0.5))),
        Object::lamp(lamp, vec3(3.0, 3.0, 3.0)),
    ];
    let scene = Scene::new(objects, Vec3::ZERO);
    // Four corners, each with the view factor of a rectangle that starts above the point.
    let side = half / height;
    let long = (1.0 + side * side).sqrt();
    let factor = 4.0 / PI * (side / long) * (side / long).atan();
    // The ray passes below the lamp and hits the floor under its middle.
    let ray = Ray {
        origin: vec3(-0.8, 0.6, 0.0),
        direction: vec3(0.8, -0.6, 0.0),
    };
    for ask_lamps in BOTH {
        let (mean, error) = average(&scene, ray, settings(1, ask_lamps), 40_000);
        let exact = 0.5 * 3.0 * factor;
        assert!((mean.x - exact).abs() < 5.0 * error, "{} {exact}", mean.x);
        assert!(error < 0.02);
    }
}

#[test]
fn both_ways_to_find_light_agree_and_asking_is_less_noisy() {
    let (scene, camera) = cornell_box();
    let pixels = 20 * 20;
    let [(asked, asked_error), (chance, chance_error)] = BOTH.map(|ask_lamps| {
        let mut film = Film::new(20, 20, 5);
        for index in (0..pixels).cycle().take(60 * pixels) {
            let settings = settings(LONG, ask_lamps);
            film.sample(index, &scene, &camera, settings, |_| ());
        }
        let sum: f64 = (0..pixels).map(|i| film.color(i).brightness()).sum();
        let squares: f64 = (0..pixels).map(|i| film.error(i).powi(2)).sum();
        (sum, squares.sqrt())
    });
    let error = asked_error.hypot(chance_error);
    assert!(
        (asked - chance).abs() < 4.0 * error,
        "{asked} {chance} ± {error}"
    );
    assert!(error < 0.05 * asked);
    assert!(
        asked_error < 0.8 * chance_error,
        "{asked_error} {chance_error}"
    );
}

#[test]
fn the_steps_of_a_path_connect_and_add_up() {
    let (scene, camera) = cornell_box();
    let mut random = Pcg32::new(9);
    let mut bright = 0;
    for i in 0..2000 {
        let ray = camera.ray(random.unit() - 0.5, random.unit() - 0.5);
        let (mut sum, mut end) = (Vec3::ZERO, ray.origin);
        let light = trace(
            &scene,
            ray,
            settings(8, i % 2 == 0),
            &mut random,
            |step| match step {
                Step::Hit {
                    from, to, light, ..
                } => {
                    assert_eq!(from, end);
                    end = to;
                    sum += light;
                }
                Step::Asked { from, light, .. } => {
                    assert_eq!(from, end);
                    sum += light;
                }
                Step::Miss { light, .. } => sum += light,
                Step::Scattered { .. } => unreachable!("nothing here scatters inside"),
            },
        );
        assert!((light - sum).length() < 1e-12);
        bright += usize::from(light.brightness() > 0.0);
    }
    assert!(bright > 800, "{bright}");
}

#[test]
fn fresnel_and_snell_have_the_known_values() {
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-4, "{a} {b}");
    let into_glass = |degrees: f64| fresnel(degrees.to_radians().cos(), 1.0 / 1.5);
    let out_of_glass = |degrees: f64| fresnel(degrees.to_radians().cos(), 1.5);
    close(into_glass(0.0), 0.04);
    close(into_glass(60.0), 0.0892);
    close(into_glass(90.0), 1.0);
    close(out_of_glass(0.0), 0.04);
    // At Brewster's angle, one of the two polarizations is not reflected at all.
    let brewster = 1.5_f64.atan();
    let other = (2.0 * brewster).cos().powi(2);
    close(into_glass(brewster.to_degrees()), 0.5 * other);
    // Light cannot leave glass beyond 41.8 degrees.
    assert!(out_of_glass(41.7) < 1.0);
    close(out_of_glass(41.9), 1.0);
    close(fresnel(0.3, 1.0), 0.0);

    let angle = 0.7_f64;
    let ray = vec3(angle.sin(), -angle.cos(), 0.0);
    let bent = refract(ray, vec3(0.0, 1.0, 0.0), 1.0 / 1.5);
    close(bent.x, angle.sin() / 1.5);
    close(bent.length(), 1.0);
}

#[test]
fn an_empty_scene_shows_the_background() {
    let scene = Scene::new(Vec::new(), vec3(0.1, 0.2, 0.3));
    let camera = Camera::new(Vec3::ZERO, vec3(1.0, 0.0, 0.0), 1.0);
    let mut film = Film::new(1, 1, 0);
    assert_eq!(film.color(0), Vec3::ZERO);
    assert_eq!(film.error(0), f64::INFINITY);
    let light = film.sample(0, &scene, &camera, settings(5, true), |_| ());
    assert_eq!(light, vec3(0.1, 0.2, 0.3));
}
