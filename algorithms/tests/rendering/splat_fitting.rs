//! Learning a picture: the gradients against finite differences, and the way to the target.

use algorithms::images::picture::lighthouse;
use algorithms::rendering::splat_fitting::{Fitter, NUMBERS, Patch};

const SIZE: [usize; 2] = [24, 16];

fn patches() -> Vec<Patch> {
    let patch = |x, y, size, angle, color, opacity| Patch {
        center: [x, y],
        size,
        angle,
        color,
        opacity,
    };
    // They overlap, and one is cut by the edge of the picture.
    vec![
        patch(8.3, 6.1, [4.0, 1.5], 0.6, [0.9, 0.2, 0.1], 0.7),
        patch(11.0, 8.7, [2.5, 5.0], -0.4, [0.1, 0.8, 0.3], 0.4),
        patch(22.6, 3.2, [3.0, 2.0], 2.5, [0.3, 0.4, 1.0], 0.9),
        patch(12.0, 9.0, [7.0, 6.0], 0.0, [0.6, 0.6, 0.5], 0.8),
    ]
}

/// The error in twice the precision and without any limit, from the nine numbers of each patch.
fn slow_error(numbers: &[[f64; NUMBERS]], target: &[u8]) -> f64 {
    let mut sum = 0.0;
    for (i, target) in target.as_chunks::<3>().0.iter().enumerate() {
        let (x, y) = ((i % SIZE[0]) as f64 + 0.5, (i / SIZE[0]) as f64 + 0.5);
        let mut pixel = [0.0; 3];
        let mut light = 1.0;
        for [cx, cy, long, short, angle, r, g, b, strength] in numbers {
            let (sin, cos) = angle.sin_cos();
            let u = (cos * (x - cx) + sin * (y - cy)) / long.exp();
            let v = (cos * (y - cy) - sin * (x - cx)) / short.exp();
            let part = light * (-0.5 * (u * u + v * v)).exp() / (1.0 + (-strength).exp());
            light -= part;
            for (pixel, color) in pixel.iter_mut().zip([r, g, b]) {
                *pixel += part * color;
            }
        }
        let square = |(p, t): (f64, &u8)| (p - f64::from(*t) / 255.0).powi(2);
        sum += pixel.into_iter().zip(target).map(square).sum::<f64>();
    }
    sum / target.len() as f64
}

fn numbers(patch: &Patch) -> [f64; NUMBERS] {
    let [x, y] = patch.center.map(f64::from);
    let [long, short] = patch.size.map(|size| f64::from(size).ln());
    let [r, g, b] = patch.color.map(f64::from);
    let opacity = f64::from(patch.opacity);
    let strength = (opacity / (1.0 - opacity)).ln();
    [x, y, long, short, patch.angle.into(), r, g, b, strength]
}

#[test]
fn the_gradient_matches_finite_differences() {
    let target = lighthouse(SIZE[0], SIZE[1]);
    let patches = patches();
    let mut fitter = Fitter::with_patches(&target, SIZE, &patches);
    let error = f64::from(fitter.draw());
    let gradient = fitter.gradient();
    let start: Vec<_> = patches.iter().map(numbers).collect();
    let slow = slow_error(&start, &target);
    assert!((error - slow).abs() < 2e-3 * slow, "{error} and {slow}");
    let step = 1e-5;
    for number in 0..NUMBERS {
        let slope = |patch: usize| {
            let at = |side: f64| {
                let mut moved = start.clone();
                moved[patch][number] += side * step;
                slow_error(&moved, &target)
            };
            (at(1.0) - at(-1.0)) / (2.0 * step)
        };
        let slopes: Vec<f64> = (0..patches.len()).map(slope).collect();
        let largest = slopes.iter().fold(0.0_f64, |most, s| most.max(s.abs()));
        for (gradient, slope) in gradient.iter().zip(&slopes) {
            // The patches in the code end at e⁻⁶ of their strength, which costs a little.
            assert!(
                (f64::from(gradient[number]) - slope).abs() < 0.03 * largest,
                "number {number}: {} instead of {slope}",
                gradient[number]
            );
        }
    }
}

#[test]
fn a_blob_finds_the_blob_that_made_the_target() {
    let goal = Patch {
        center: [13.0, 7.0],
        size: [5.0, 2.0],
        angle: 0.5,
        color: [0.9, 0.7, 0.2],
        opacity: 0.8,
    };
    let black = vec![0; 3 * SIZE[0] * SIZE[1]];
    let mut painter = Fitter::with_patches(&black, SIZE, &[goal]);
    painter.draw();
    let bytes = |pixel: &[f32; 4]| [0, 1, 2].map(|i| (255.0 * pixel[i] + 0.5) as u8);
    let target: Vec<u8> = painter.picture().iter().flat_map(bytes).collect();
    let start = Patch {
        center: [9.0, 9.0],
        size: [3.0, 3.0],
        angle: 0.0,
        color: [0.5; 3],
        opacity: 0.5,
    };
    let mut fitter = Fitter::with_patches(&target, SIZE, &[start]);
    for _ in 0..800 {
        fitter.step();
    }
    assert!(fitter.step().sqrt() < 0.004);
    let found = fitter.patches()[0];
    for i in 0..2 {
        assert!((found.center[i] - goal.center[i]).abs() < 0.05, "{found:?}");
        assert!((found.covariance()[2 * i] - goal.covariance()[2 * i]).abs() < 0.3);
    }
    // Only the product of color and opacity is visible over black.
    for (own, goal) in found
        .color
        .iter()
        .map(|c| c * found.opacity)
        .zip(goal.color)
    {
        assert!((own - 0.8 * goal).abs() < 0.02, "{found:?}");
    }
}

#[test]
fn more_blobs_and_growing_blobs_come_closer() {
    let size = [60, 40];
    let target = lighthouse(size[0], size[1]);
    let learn = |start, most| {
        let mut fitter = Fitter::new(&target, size, start, most, 1);
        let first = fitter.step();
        for _ in 0..600 {
            fitter.step();
        }
        let error = fitter.draw();
        assert!(error < 0.05 * first, "{first} to {error}");
        assert!((most / 2..=most).contains(&fitter.patches().len()));
        error
    };
    let (few, many, grown) = (learn(30, 30), learn(150, 150), learn(50, 150));
    assert!(many < 0.6 * few, "{many} and {few}");
    assert!(grown < many, "{grown} and {many}");
    // Even a single one gets company.
    let mut fitter = Fitter::new(&target, size, 1, 4, 1);
    for _ in 0..250 {
        fitter.step();
    }
    assert_eq!(fitter.patches().len(), 4);
}

#[test]
fn learning_never_breaks() {
    let size = [30, 20];
    let noise = |i: u32| (i.wrapping_mul(2_654_435_761) >> 24) as u8;
    let targets = [
        vec![0; 1800],
        vec![255; 1800],
        (0..1800).map(noise).collect(),
    ];
    for target in &targets {
        for (start, most) in [(1, 1), (1, 40), (100, 100), (400, 800)] {
            let mut fitter = Fitter::new(target, size, start, most, 3);
            for _ in 0..450 {
                let error = fitter.step();
                assert!(error.is_finite() && error < 4.0, "{error}");
            }
            for patch in fitter.patches() {
                let [xx, _, yy] = patch.covariance();
                assert!(xx.is_finite() && yy.is_finite() && xx.min(yy) > 0.0);
                assert!((0.0..=1.0).contains(&patch.opacity));
            }
        }
    }
}
