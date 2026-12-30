use algorithms::rendering::microfacet;
use algorithms::rendering::path_tracing::*;
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::statistic::Pcg32;
use std::f64::consts::PI;

/// Chance ends all paths before.
const SETTINGS: Settings = Settings {
    bounces: 1000,
    ask_lamps: true,
};

fn sphere(center: Vec3, radius: f64) -> Shape {
    Shape::Sphere { center, radius }
}

const UP: Vec3 = vec3(0.0, 0.0, 1.0);

/// The direction to a surface with the normal z, for the angle between ray and normal.
fn toward_surface(degrees: f64) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec3(sin, 0.0, -cos)
}

fn metal(color: Vec3, roughness: f64) -> Material {
    Material::RoughMetal { color, roughness }
}

fn glass(roughness: f64, inside: Medium) -> Material {
    Material::Dielectric {
        index: 1.5,
        roughness,
        inside,
    }
}

fn coat(base: Base, roughness: f64) -> Material {
    Material::Coated {
        base,
        index: 1.5,
        roughness,
    }
}

const MILK: Medium = Medium {
    scattering: vec3(4.0, 5.0, 6.0),
    absorption: Vec3::ZERO,
};

/// All materials without a loss of light.
fn white_materials() -> Vec<Material> {
    let mut all = vec![
        Material::Diffuse(Vec3::ONE),
        Material::Mirror(Vec3::ONE),
        Material::Glass(1.5),
        Material::ThinGlass(1.5),
        Material::Film {
            index: 1.33,
            thickness: [600.0, 200.0],
        },
    ];
    for roughness in [0.0, 0.1, 0.3, 0.6, 1.0] {
        let paint = Base::Paint(Vec3::ONE);
        let shiny = Base::Metal {
            color: Vec3::ONE,
            roughness: 0.5,
        };
        all.extend([
            metal(Vec3::ONE, roughness),
            glass(roughness, Medium::CLEAR),
            glass(roughness, MILK),
            coat(paint, roughness),
            coat(shiny, roughness),
        ]);
    }
    all
}

/// The furnace for every material: a white ball and a white block give back exactly what they get,
/// even if the light bounces inside of a rough surface or in milk many times.
#[test]
fn no_material_gains_or_loses_light() {
    let half = vec3(0.7, 0.8, 0.9);
    let center = vec3(0.0, 0.0, -4.0);
    for material in white_materials() {
        for shape in [sphere(center, 1.0), Shape::Block { center, half }] {
            let scene = Scene::new(vec![Object::new(shape, material)], Vec3::ONE);
            let mut random = Pcg32::new(11);
            let (mut sum, count) = (Vec3::ZERO, 3000);
            for _ in 0..count {
                let (x, y) = (random.unit() - 0.5, random.unit() - 0.5);
                let ray = Ray {
                    origin: Vec3::ZERO,
                    direction: vec3(0.5 * x, 0.5 * y, -1.0).unit(),
                };
                let light = trace(&scene, ray, SETTINGS, &mut random, |_| ());
                // Apart from the film, even each single path keeps the sum of its colors.
                let sum_of_colors = light.x + light.y + light.z;
                assert!(
                    matches!(material, Material::Film { .. }) || (sum_of_colors - 3.0).abs() < 1e-6,
                    "{material:?}: {light:?}"
                );
                sum += light;
            }
            let mean = sum * (1.0 / f64::from(count));
            assert!((mean - Vec3::ONE).length() < 0.1, "{material:?}: {mean:?}");
        }
    }
}

/// Smooth glass reflects by Fresnel's equations, and slightly rough glass does nearly the same.
#[test]
fn glass_reflects_the_right_part() {
    let count = 40_000;
    let reflected = |material: Material, degrees: f64, from_inside: bool| {
        let mut random = Pcg32::new(4);
        // From inside, the ray goes the same way as the normal.
        let outward = if from_inside { -UP } else { UP };
        let bounces = (0..count).filter(|_| {
            let (out, light) = material.bounce(toward_surface(degrees), outward, &mut random);
            assert!((out.length() - 1.0).abs() < 1e-9 && light == Vec3::ONE);
            out.z > 0.0
        });
        bounces.count() as f64 / f64::from(count)
    };
    // ((n − 1) / (n + 1))² straight on, from both sides.
    for (index, exact) in [(1.33, 0.0201), (1.5, 0.04), (2.4, 0.1696)] {
        assert!((fresnel(1.0, 1.0 / index) - exact).abs() < 1e-4);
        for from_inside in [false, true] {
            let found = reflected(Material::Glass(index), 0.0, from_inside);
            assert!((found - exact).abs() < 0.01, "{found} {exact}");
        }
    }
    for degrees in [20.0, 60.0, 80.0] {
        let exact = fresnel(f64::to_radians(degrees).cos(), 1.0 / 1.5);
        for roughness in [0.0, 0.05] {
            let found = reflected(glass(roughness, Medium::CLEAR), degrees, false);
            assert!((found - exact).abs() < 0.015, "{found} {exact}");
        }
    }
    // Beyond 41.8 degrees, nothing gets out of the glass.
    assert!(reflected(Material::Glass(1.5), 41.0, true) < 1.0);
    assert_eq!(reflected(Material::Glass(1.5), 42.0, true), 1.0);
}

/// The formula for rough metal gives up on light that hits a second mirror. So the walk agrees with
/// it for nearly smooth metal, and finds a little more for rough metal.
///
/// Black metal reflects only at flat angles, so not much is left after a second mirror.
#[test]
fn rough_metal_agrees_with_the_formula_for_one_mirror() {
    let mut random = Pcg32::new(6);
    for (roughness, degrees, more) in [(0.2, 60.0, 1.02), (0.5, 80.0, 1.12), (0.8, 70.0, 1.12)] {
        let black = microfacet::Surface {
            color: Vec3::ZERO,
            roughness,
            metalness: 1.0,
        };
        let ray = toward_surface(degrees);
        let formula = black.total_reflected(-ray, 200).x;
        let count = 100_000;
        let (mut mean, mut squares) = (0.0, 0.0);
        for _ in 0..count {
            let light = metal(Vec3::ZERO, roughness)
                .bounce(ray, UP, &mut random)
                .1
                .x;
            mean += light / f64::from(count);
            squares += light * light / f64::from(count);
        }
        let error = ((squares - mean * mean) / f64::from(count)).sqrt();
        assert!(mean > formula - 5.0 * error, "{mean} {formula} ± {error}");
        assert!(
            mean < more * formula + 5.0 * error,
            "{mean} {formula} ± {error}"
        );
    }
    // White metal shows the difference: the formula loses light, and the walk does not.
    let white = microfacet::Surface {
        color: Vec3::ONE,
        roughness: 1.0,
        metalness: 1.0,
    };
    let formula = white.total_reflected(-toward_surface(60.0), 200).x;
    assert!(formula < 0.8, "{formula}");
}

/// The average way of light through a ball is n² · 4 V / S, whatever happens to it inside.
///
/// This follows from the second law of thermodynamics: a ball in even light must swallow as much
/// as it would send out at the same temperature. So the test covers the surface, the scattering
/// and the absorption at once.
#[test]
fn a_ball_swallows_as_much_as_it_must() {
    let (radius, absorption, n) = (1.0, 0.004, 1.5_f64);
    let everywhere = n * n;
    // In a smooth clear ball, no light from outside gets to the ways that never lead out.
    let clear = (n.powi(3) - (n * n - 1.0).powf(1.5)) / n;
    for (roughness, scattering, ways) in [
        (0.0, 0.0, clear),
        (0.4, 0.0, everywhere),
        (0.0, 3.0, everywhere),
        (0.6, 8.0, everywhere),
    ] {
        let exact = ways * 4.0 / 3.0 * radius * absorption;
        let inside = Medium {
            scattering: Vec3::ONE * scattering,
            absorption: Vec3::ONE * absorption,
        };
        let ball = Object::new(sphere(Vec3::ZERO, radius), glass(roughness, inside));
        let scene = Scene::new(vec![ball], Vec3::ONE);
        let mut random = Pcg32::new(8);
        let (count, mut lost, mut squares) = (60_000, 0.0, 0.0);
        for _ in 0..count {
            // Even light: any point of the surface, and more light from above than from the side.
            let point = ball.shape.random_point(&mut random);
            let (a, b) = point.frame();
            let (square, angle) = (random.unit(), 2.0 * PI * random.unit());
            let flat = (a * angle.cos() + b * angle.sin()) * square.sqrt();
            let direction = flat - point * (1.0 - square).sqrt();
            let ray = Ray {
                origin: point - direction * 0.5,
                direction,
            };
            // Roulette turns a small loss into a rare one, which the average does not notice.
            let light = trace(&scene, ray, SETTINGS, &mut random, |_| ()).x;
            lost += (1.0 - light) / f64::from(count);
            squares += (1.0 - light).powi(2) / f64::from(count);
        }
        let error = ((squares - lost * lost) / f64::from(count)).sqrt();
        // A longer way swallows a little less than in proportion.
        let limit = 5.0 * error + 0.06 * exact;
        assert!((lost - exact).abs() < limit, "{lost} {exact} ± {error}");
    }
}

/// A thick piece of a measured material gives back about as much as the paper says.
///
/// The numbers of the paper come from another method, a formula for soft light far below the
/// surface.
#[test]
fn thick_pieces_have_the_measured_color() {
    for real in MEASURED {
        let stuff = Material::Dielectric {
            index: real.index,
            roughness: 0.0,
            inside: real.medium,
        };
        // Half a meter of it, seen from above.
        let half = vec3(500.0, 500.0, 250.0);
        let center = vec3(0.0, 0.0, -300.0);
        let block = Shape::Block { center, half };
        let scene = Scene::new(vec![Object::new(block, stuff)], Vec3::ONE);
        let ray = Ray {
            origin: Vec3::ZERO,
            direction: vec3(0.0, 0.0, -1.0),
        };
        let mut random = Pcg32::new(3);
        let light = (0..3000).fold(Vec3::ZERO, |sum, _| {
            sum + trace(&scene, ray, SETTINGS, &mut random, |_| ()) * (1.0 / 3000.0)
        });
        // What the surface reflects at once is not part of the numbers.
        let direct = fresnel(1.0, 1.0 / real.index);
        let inner: [f64; 3] = ((light - Vec3::ONE * direct) * (1.0 / (1.0 - direct))).into();
        for (found, known) in inner.into_iter().zip(<[f64; 3]>::from(real.returned)) {
            assert!((found - known).abs() < 0.05, "{}: {inner:?}", real.name);
        }
    }
}

/// The colors of a soap film: dark if it is very thin, and otherwise by the wavelength.
#[test]
fn thin_films_make_waves_add_up_or_cancel_out() {
    let film = |thickness| film_reflection(1.0, 1.33, thickness, 550.0);
    assert!(film(0.0) < 1e-12);
    let quarter = 550.0 / (4.0 * 1.33);
    // Half a wave of difference on top of the jump at the first side: the brightest film.
    let one_side = fresnel(1.0, 1.0 / 1.33);
    let brightest = 4.0 * one_side / (1.0 + one_side).powi(2);
    assert!((film(quarter) - brightest).abs() < 1e-9);
    assert!(film(2.0 * quarter) < 1e-12);
    // The average over many thicknesses is a normal pane, where the waves do not matter.
    for cos in [1.0, 0.5, 0.2] {
        let steps = 2000;
        let period = 550.0 / (2.0 * (1.33_f64.powi(2) - (1.0 - cos * cos)).sqrt());
        let mean = (0..steps)
            .map(|i| period * f64::from(i) / f64::from(steps))
            .map(|thickness| film_reflection(cos, 1.33, thickness, 550.0))
            .sum::<f64>()
            / f64::from(steps);
        assert!((mean - pane_reflection(cos, 1.33)).abs() < 1e-6, "{mean}");
    }
    // Two sides of a window reflect almost twice as much as one.
    assert!((pane_reflection(1.0, 1.5) - 0.0769).abs() < 1e-4);
}
