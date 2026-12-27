use algorithms::more_statistic::Pcg32;
use algorithms::rendering::microfacet::*;
use algorithms::rendering::vector::{Vec3, vec3};
use std::f64::consts::{FRAC_PI_2, LN_2, TAU};

fn direction(angle: f64, around: f64) -> Vec3 {
    let radius = angle.sin();
    vec3(radius * around.cos(), radius * around.sin(), angle.cos())
}

fn surface(color: Vec3, roughness: f64, metalness: f64) -> Surface {
    Surface {
        color,
        roughness,
        metalness,
    }
}

/// Goes over the half ball above the surface in small steps of both angles. `visit` gets the
/// direction and the solid angle of each piece.
fn over_half_ball(steps: usize, mut visit: impl FnMut(Vec3, f64)) {
    let step = |i: usize| (i as f64 + 0.5) / steps as f64;
    for i in 0..steps {
        // Small steps near the normal, where a smooth surface has all of its mirrors.
        let angle = FRAC_PI_2 * step(i).powi(2);
        let high = FRAC_PI_2 * 2.0 * step(i) / steps as f64;
        for k in 0..steps {
            let size = angle.sin() * high * TAU / steps as f64;
            visit(direction(angle, TAU * step(k)), size);
        }
    }
}

fn integral(steps: usize, f: impl Fn(Vec3) -> f64) -> f64 {
    let mut sum = 0.0;
    over_half_ball(steps, |to, size| sum += f(to) * size);
    sum
}

#[test]
fn all_mirrors_together_cover_the_surface_once() {
    for width in [0.01, 0.1, 0.5, 1.0] {
        let area = integral(400, |half| distribution(half, width) * half.z);
        assert!((area - 1.0).abs() < 2e-3, "{width}: {area}");
    }
}

/// Smith's function must hide exactly so much that the eye sees each place once.
#[test]
fn the_visible_mirrors_have_the_area_of_the_view() {
    for width in [0.1, 0.5, 1.0] {
        for angle in [0.0, 0.7, 1.3] {
            let view = direction(angle, 0.4);
            let seen = integral(400, |half| {
                view.dot(half).max(0.0) * distribution(half, width) * visible_from(view, width)
            });
            assert!((seen - view.z).abs() < 3e-3, "{width} {angle}: {seen}");
        }
    }
}

#[test]
fn light_and_eye_can_change_places() {
    let mut random = Pcg32::new(1);
    for _ in 0..500 {
        let color = vec3(random.unit(), random.unit(), random.unit());
        let surface = surface(color, random.unit(), random.unit());
        let [a, b] = [(); 2].map(|()| direction(1.5 * random.unit(), TAU * random.unit()));
        let (there, back) = (surface.reflect(a, b), surface.reflect(b, a));
        assert!((there - back).length() <= 1e-9 * there.length());
        assert_eq!(surface.reflect(a, -b), Vec3::ZERO);
    }
}

#[test]
fn no_surface_gives_more_light_than_it_gets() {
    let mut before = 1.0;
    for roughness in [0.0, 0.2, 0.4, 0.6, 0.8, 1.0] {
        let total = |metalness, angle| {
            let white = surface(Vec3::ONE, roughness, metalness);
            white.total_reflected(direction(angle, 0.0), 40).x
        };
        for metalness in [0.0, 0.5, 1.0] {
            for angle in [0.0, 0.5, 1.0, 1.4, 1.55] {
                let total = total(metalness, angle);
                assert!(
                    total <= 1.0 + 1e-9,
                    "{roughness} {metalness} {angle}: {total}"
                );
            }
        }
        // The rougher the metal, the more light hits a second mirror.
        assert!(total(1.0, 0.5) <= before + 1e-9);
        before = total(1.0, 0.5);
    }
    // Seen straight on, the roughest metal has an exact answer: 1 − ln 2.
    let roughest = surface(Vec3::ONE, 1.0, 1.0);
    let total = roughest.total_reflected(direction(0.0, 0.0), 200).x;
    assert!((total - (1.0 - LN_2)).abs() < 1e-4, "{total}");
}

/// The average over chosen directions must be the plain integral over all directions.
#[test]
fn samples_and_the_formula_give_the_same_total() {
    for (roughness, metalness) in [(0.4, 1.0), (0.7, 0.0), (1.0, 0.6)] {
        let surface = surface(vec3(0.9, 0.5, 0.2), roughness, metalness);
        let view = direction(0.9, 0.3);
        let sampled = surface.total_reflected(view, 200).y;
        let exact = integral(500, |light| surface.reflect(view, light).y * light.z);
        assert!(
            (sampled - exact).abs() < 4e-3,
            "{roughness}: {sampled} {exact}"
        );
    }
}

#[test]
fn sampled_directions_follow_their_chance() {
    let mut random = Pcg32::new(5);
    let count = 60_000;
    for (width, angle) in [(0.3, 0.6), (0.8, 1.2)] {
        let view = direction(angle, 0.0);
        // Sort the directions into 4 rings of 6 fields each.
        let field = |light: Vec3| {
            let around = light.y.atan2(light.x).rem_euclid(TAU) / TAU * 6.0;
            ((light.z * 4.0) as usize).min(3) * 6 + (around as usize).min(5)
        };
        let mut found = [0.0; 24];
        for _ in 0..count {
            let mirror = sample_mirror(view, width, [random.unit(), random.unit()]);
            assert!(mirror.dot(view) > 0.0 && (mirror.length() - 1.0).abs() < 1e-9);
            let light = (-view).reflect(mirror);
            if light.z > 0.0 {
                found[field(light)] += 1.0 / f64::from(count);
            }
        }
        let mut expected = [0.0; 24];
        over_half_ball(400, |light, size| {
            expected[field(light)] += chance_of(view, light, width) * size;
        });
        for (f, e) in found.iter().zip(expected) {
            let spread = (e * (1.0 - e) / f64::from(count)).sqrt();
            assert!((f - e).abs() < 5.0 * spread + 2e-3, "{f} {e}");
        }
    }
}

/// A cut through the surface sees the slopes in one direction, added up over the other one.
#[test]
fn slopes_follow_the_distribution() {
    let width = 0.6;
    let density = |slope: f64| {
        let step = 0.005;
        let at = |i: i32| {
            let half = vec3(-slope, -step * f64::from(i), 1.0).unit();
            distribution(half, width) * half.z.powi(4) * step
        };
        (-10_000..=10_000).map(at).sum::<f64>()
    };
    for random in [0.1, 0.35, 0.5, 0.8, 0.95] {
        // Between two close random numbers, the slope changes by their distance over the density.
        let change = sample_slope(width, random + 1e-5) - sample_slope(width, random - 1e-5);
        let product = density(sample_slope(width, random)) * change / 2e-5;
        assert!((product - 1.0).abs() < 1e-3, "{random}: {product}");
    }
}

#[test]
fn a_ray_bounces_from_mirror_to_mirror() {
    let mut random = Pcg32::new(7);
    let down = [0.6, -0.8];
    let flat = Profile::new(0.0, 8, 4.0, &mut random);
    let (points, out) = flat.follow([-0.4, 0.8], down, 5);
    assert_eq!(points.len(), 2);
    assert!((points[1][0] - 0.2).abs() < 1e-12 && points[1][1].abs() < 1e-12);
    assert!((out[0] - 0.6).abs() < 1e-12 && (out[1] - 0.8).abs() < 1e-12);

    let rough = Profile::new(1.0, 60, 6.0, &mut random);
    let ends = [rough.corners()[0], rough.corners()[60]];
    assert!((ends[0][1] - ends[1][1]).abs() < 1e-9);
    let mut more_than_once = 0;
    for i in 0..100 {
        let origin = [0.04 * f64::from(i) - 2.0 - 3.75, 5.0];
        let (points, out) = rough.follow(origin, down, 50);
        assert!((out[0].hypot(out[1]) - 1.0).abs() < 1e-9);
        // Light that hits something leaves upward in the end.
        assert!(out[1] > 0.0 || points.len() == 1, "{out:?}");
        more_than_once += usize::from(points.len() > 2);
    }
    assert!(more_than_once > 10, "{more_than_once}");
}
