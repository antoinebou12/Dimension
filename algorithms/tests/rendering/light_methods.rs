use algorithms::rendering::light_methods::{Method, Painting};
use algorithms::rendering::path_tracing::mis::{FlatPoint, Heuristic, Search};
use algorithms::rendering::path_tracing::*;
use algorithms::rendering::photon_mapping::{Photon, PhotonMap, shoot};
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::statistic::Pcg32;

const SEARCHES: [Search; 4] = [
    Search::Surface,
    Search::Lamp,
    Search::Both(Heuristic::Balance),
    Search::Both(Heuristic::Power),
];

fn painted(
    scene: (Scene, Camera),
    size: [usize; 2],
    method: Method,
    rounds: usize,
    seed: u64,
) -> Painting {
    let mut painting = Painting::new(scene, size, method, seed);
    painting.paint(rounds * size[0] * size[1]);
    painting
}

/// The average brightness of a picture.
fn brightness(painting: &Painting, pixels: usize) -> f64 {
    let sum: f64 = (0..pixels).map(|i| painting.color(i).brightness()).sum();
    sum / pixels as f64
}

#[test]
fn all_searches_find_the_same_light_and_both_together_have_the_least_noise() {
    let size = [36, 24];
    let [surface, lamp, balance, power] = SEARCHES.map(|search| {
        // Two rays per round for each of them.
        let paths = if matches!(search, Search::Both(_)) {
            1
        } else {
            2
        };
        let method = Method::Paths {
            search,
            bounces: 1,
            paths,
        };
        let painting = painted(plates(2.0, 1.5), size, method, 400, 7);
        let mean = brightness(&painting, size[0] * size[1]);
        (mean, painting.noise())
    });
    let all = [surface, lamp, balance, power];
    for (mean, _) in [surface, lamp, balance] {
        assert!((mean / power.0 - 1.0).abs() < 0.06, "{all:?}");
    }
    let best = surface.1.min(lamp.1);
    assert!(power.1.max(balance.1) < 0.6 * best, "{all:?}");
}

#[test]
fn the_flat_point_knows_the_noise_that_its_rays_have() {
    let point = FlatPoint {
        view: -0.6,
        roughness: 0.45,
        lamp: [1.6, 2.0],
        radius: 0.5,
    };
    let mut random = Pcg32::new(5);
    let pairs = 60_000;
    let exact = point.light_and_noise(Search::Lamp)[0];
    for search in SEARCHES {
        let [light, noise] = point.light_and_noise(search);
        assert!((light / exact - 1.0).abs() < 1e-9, "{light} {exact}");
        let rays = point.rays(search, pairs, &mut random);
        let means: Vec<f64> = (rays.chunks(2))
            .map(|pair| 0.5 * (pair[0].light + pair[1].light))
            .collect();
        let mean = means.iter().sum::<f64>() / means.len() as f64;
        let square = means.iter().map(|v| (v - mean).powi(2)).sum::<f64>();
        let spread = (square / means.len() as f64).sqrt();
        assert!((mean - exact).abs() < 5.0 * noise / f64::from(pairs).sqrt());
        assert!((spread / noise - 1.0).abs() < 0.05, "{spread} {noise}");
    }
    // A lamp below the ground lights nothing.
    let below = FlatPoint {
        lamp: [1.0, -2.0],
        ..point
    };
    assert_eq!(below.light_and_noise(SEARCHES[3]), [0.0; 2]);
}

/// Photons that rain evenly on a floor, where the exact answer is known.
#[test]
fn a_photon_map_measures_even_light() {
    let mut random = Pcg32::new(2);
    let count = 40_000;
    let down = vec3(0.0, -1.0, 0.0);
    let rain = |_| Photon {
        place: vec3(4.0 * random.unit() - 2.0, 0.0, 4.0 * random.unit() - 2.0),
        direction: down,
        light: Vec3::ONE * (16.0 / f64::from(count)),
    };
    let map = PhotonMap::new((0..count).map(rain).collect(), 0.3);
    let place = vec3(0.37, 0.0, -0.81);
    let mut found = 0;
    map.near(place, |photon, distance| {
        let way = photon.place - place;
        assert!((way.dot(way) - distance).abs() < 1e-12 && distance < 0.09);
        found += 1;
    });
    let slow = (map.photons().iter())
        .filter(|photon| (photon.place - place).length() < 0.3)
        .count();
    assert_eq!(found, slow);
    // One unit of light per area, and a white surface spreads it over all directions.
    let light = map.light_at(place, vec3(0.0, 1.0, 0.0)).x;
    assert!((light * std::f64::consts::PI - 1.0).abs() < 0.06, "{light}");
    assert_eq!(map.light_at(place, down), Vec3::ZERO);
}

/// A scene, how to build it, and how many paths each pixel needs.
type Case = (&'static str, fn() -> (Scene, Camera), usize);

/// Two methods without anything in common have to give the same picture.
#[test]
fn photons_and_paths_agree_on_every_scene() {
    let size = [16, 12];
    let pixels = size[0] * size[1];
    let photons = Method::Photons {
        count: 6000,
        radius: 0.12,
        progressive: true,
    };
    let paths = Method::paths(Search::Both(Heuristic::Power));
    let scenes: [Case; 4] = [
        ("room", cornell_box, 1500),
        ("hidden lamp", hidden_lamp, 6000),
        ("plates", || plates(2.5, 1.6), 3000),
        ("caustics", || caustics(0.8), 40_000),
    ];
    for (name, scene, rounds) in scenes {
        let by_paths = painted(scene(), size, paths, rounds, 3);
        let by_photons = painted(scene(), size, photons, 120, 4);
        let [a, b] = [&by_paths, &by_photons].map(|painting| brightness(painting, pixels));
        assert!((a / b - 1.0).abs() < 0.05, "{name}: {a} {b}");
    }
}

#[test]
fn photons_find_the_light_behind_glass_that_paths_miss() {
    let size = [48, 32];
    let photons = Method::Photons {
        count: 20_000,
        radius: 0.05,
        progressive: true,
    };
    let paths = Method::paths(Search::Both(Heuristic::Power));
    // A path of this scene costs about as much as the share of a pixel in the photons.
    let by_paths = painted(caustics(0.8), size, paths, 64, 1);
    let by_photons = painted(caustics(0.8), size, photons, 32, 1);
    assert!(
        by_photons.noise() < 0.3 * by_paths.noise(),
        "{} {}",
        by_photons.noise(),
        by_paths.noise()
    );
}

#[test]
fn photons_fly_from_the_lamp_and_land_where_the_map_has_them() {
    let (scene, _) = caustics(0.8);
    let lamp = scene.lamps()[0].shape;
    let mut landed = Vec::new();
    let mut last: Option<(u32, Vec3)> = None;
    let photons = shoot(&scene, 3000, &mut Pcg32::new(4), |flight| {
        match last {
            Some((photon, end)) if photon == flight.photon => assert_eq!(end, flight.from),
            _ => {
                let (center, radius) = lamp.surrounding_ball();
                assert!(((flight.from - center).length() - radius).abs() < 1e-9);
                assert!(!flight.stored, "direct light must not be stored");
            }
        }
        last = Some((flight.photon, flight.to));
        if flight.stored {
            landed.push(flight.to);
        }
    });
    assert!(photons.len() > 500, "{}", photons.len());
    let places: Vec<Vec3> = photons.iter().map(|photon| photon.place).collect();
    assert_eq!(places, landed);
}

/// The plate below the lamp is so close that light on the back of the lamp would leak to its lower
/// side, where it is dark.
#[test]
fn no_photon_stays_on_a_black_lamp() {
    let (scene, _) = hidden_lamp();
    let height = scene.lamps()[0].shape.surrounding_ball().0.y;
    let photons = shoot(&scene, 5000, &mut Pcg32::new(5), |_| ());
    assert!(photons.len() > 1000, "{}", photons.len());
    let on_lamp = |photon: &Photon| (photon.place.y - height).abs() < 1e-9;
    assert!(!photons.iter().any(on_lamp));
}
