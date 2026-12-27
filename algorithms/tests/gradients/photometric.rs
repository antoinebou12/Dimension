use algorithms::gradients::photometric::{
    Patch, Photo, find_patches, heights, patches_of, photograph,
};
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use std::f64::consts::TAU;

const WIDTH: usize = 40;

/// Two hills and a painted pattern.
fn surface() -> (Vec<f64>, Vec<Patch>) {
    let mut height = Vec::new();
    let mut paint = Vec::new();
    for i in 0..WIDTH * WIDTH {
        let [x, y] = [i % WIDTH, i / WIDTH].map(|v| v as f64);
        let hill = |a: f64, b: f64, wide: f64| {
            (-((x - a).powi(2) + (y - b).powi(2)) / (wide * wide)).exp()
        };
        height.push(5.0 * hill(14.0, 16.0, 7.0) + 3.0 * hill(28.0, 26.0, 5.0));
        paint.push(if (x as usize / 5 + y as usize / 5).is_multiple_of(2) {
            0.9
        } else {
            0.3
        });
    }
    let patches = patches_of(&height, &paint, WIDTH);
    (height, patches)
}

fn photos(patches: &[Patch], count: usize, noise: f64, random: &mut Pcg32) -> Vec<Photo> {
    (0..count)
        .map(|i| {
            let around = TAU * i as f64 / count as f64;
            let light = [0.5 * around.cos(), 0.5 * around.sin(), 0.75_f64.sqrt()];
            let mut photo = photograph(patches, light);
            for pixel in &mut photo.pixels {
                *pixel += normal(random, 0.0, noise);
            }
            photo
        })
        .collect()
}

/// Typical error of the direction in degrees.
fn error(truth: &[Patch], found: &[Option<Patch>]) -> f64 {
    let squares = truth.iter().zip(found).map(|(a, b)| {
        let b = b.expect("each pixel has enough light");
        let cos: f64 = a.normal.iter().zip(b.normal).map(|(a, b)| a * b).sum();
        cos.clamp(-1.0, 1.0).acos().to_degrees().powi(2)
    });
    (squares.sum::<f64>() / truth.len() as f64).sqrt()
}

#[test]
fn three_photos_give_the_surface_and_its_paint_back() {
    let (_, truth) = surface();
    let photos = photos(&truth, 3, 0.0, &mut Pcg32::new(1));
    for (truth, found) in truth.iter().zip(find_patches(&photos, 1e-6)) {
        let found = found.unwrap();
        assert!((truth.brightness - found.brightness).abs() < 1e-12);
        for (a, b) in truth.normal.iter().zip(found.normal) {
            assert!((a - b).abs() < 1e-12);
        }
    }
}

#[test]
fn more_photos_help_against_noise() {
    let (_, truth) = surface();
    let mut random = Pcg32::new(2);
    let mut at = |count| {
        let photos = photos(&truth, count, 0.02, &mut random);
        error(&truth, &find_patches(&photos, 1e-6))
    };
    // Four times as many photos: about half of the error.
    let (few, many) = (at(4), at(16));
    assert!((0.4..0.6).contains(&(many / few)), "{few} {many}");
}

#[test]
fn a_shadow_leaves_a_hole_only_if_too_few_photos_are_left() {
    let patch = [Patch {
        normal: [0.8, 0.0, 0.6],
        brightness: 0.7,
    }];
    // The last light shines on the back of the patch.
    let lights = [
        [0.0, 0.6, 0.8],
        [0.6, 0.0, 0.8],
        [0.0, 0.0, 1.0],
        [-0.8, 0.0, 0.6],
    ];
    let photos = lights.map(|light| photograph(&patch, light));
    assert_eq!(photos[3].pixels, [0.0]);
    let found = find_patches(&photos, 1e-3)[0].unwrap();
    assert!((found.normal[0] - 0.8).abs() < 1e-12);
    assert_eq!(find_patches(&photos[1..], 1e-3), [None]);
    // Three lights in one plane say nothing about the direction across.
    let flat = [[0.6, 0.0, 0.8], [0.0, 0.0, 1.0], [0.8, 0.0, 0.6]];
    let photos = flat.map(|light| photograph(&patch, light));
    assert_eq!(find_patches(&photos, 1e-3), [None]);
    assert!(find_patches(&[], 1e-3).is_empty());
}

#[test]
fn normals_give_the_heights_back() {
    let (truth, patches) = surface();
    let patches: Vec<_> = patches.into_iter().map(Some).collect();
    let found = heights(&patches, WIDTH);
    let mean = truth.iter().sum::<f64>() / truth.len() as f64;
    for (truth, found) in truth.iter().zip(&found) {
        assert!((truth - mean - found).abs() < 0.12, "{truth} {found}");
    }
    // Holes and walls still give finite heights.
    let mut broken = patches;
    broken[500] = None;
    broken[700] = Some(Patch {
        normal: [1.0, 0.0, 0.0],
        brightness: 1.0,
    });
    assert!(heights(&broken, WIDTH).iter().all(|h| h.is_finite()));
}
