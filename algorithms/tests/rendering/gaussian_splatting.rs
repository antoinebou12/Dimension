//! Gaussian splatting against random points and against a slow renderer without any shortcut.

use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use algorithms::rendering::gaussian_splatting::{
    Blob, Camera, Renderer, Style, sort_by_depth, to_bytes,
};
use algorithms::rendering::splat_scene::island;

const SIZE: [usize; 2] = [96, 64];

fn camera(yaw: f32, pitch: f32, distance: f32) -> Camera {
    Camera::orbit([0.0; 3], distance, [yaw, pitch], 1.2, SIZE)
}

fn random_blobs(count: usize, seed: u64) -> Vec<Blob> {
    let mut random = Pcg32::new(seed);
    let mut unit = |low: f32, high: f32| low + (high - low) * random.unit() as f32;
    (0..count)
        .map(|_| Blob {
            center: [unit(-1.5, 1.5), unit(-1.0, 1.0), unit(-1.5, 1.5)],
            size: [unit(0.02, 0.4), unit(0.02, 0.4), unit(0.02, 0.4)],
            turn: [
                unit(-1.0, 1.0),
                unit(-1.0, 1.0),
                unit(-1.0, 1.0),
                unit(-1.0, 1.0),
            ],
            color: [unit(0.0, 1.0), unit(0.0, 1.0), unit(0.0, 1.0)],
            opacity: unit(0.1, 1.0),
        })
        .collect()
}

#[test]
fn the_covariance_matches_the_turn_and_the_sizes() {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let mut blob = Blob {
        center: [0.0; 3],
        size: [3.0, 2.0, 1.0],
        // A quarter turn around z, from x to y.
        turn: [half, 0.0, 0.0, half],
        color: [1.0; 3],
        opacity: 1.0,
    };
    let expected = [[4.0, 0.0, 0.0], [0.0, 9.0, 0.0], [0.0, 0.0, 1.0]];
    for scale in [1.0, 5.0] {
        // The length of the quaternion does not matter.
        blob.turn = blob.turn.map(|v| v * scale);
        let covariance = blob.covariance();
        for i in 0..3 {
            for j in 0..3 {
                assert!((covariance[i][j] - expected[i][j]).abs() < 1e-5);
            }
        }
    }
}

#[test]
fn the_jacobian_is_the_slope_of_the_projection() {
    let camera = camera(0.7, 0.4, 5.0);
    let point = [0.4, -0.3, 0.8];
    let jacobian = camera.jacobian(camera.to_view(point));
    let step = 0.01;
    for (axis, direction) in camera.view.iter().enumerate() {
        let at = |side: f32| {
            let moved = [0, 1, 2].map(|i| point[i] + side * step * direction[i]);
            camera.project(moved).unwrap()
        };
        let (before, after) = (at(-1.0), at(1.0));
        for pixel in 0..2 {
            let slope = (after[pixel] - before[pixel]) / (2.0 * step);
            assert!(
                (slope - jacobian[pixel][axis]).abs() < 0.05,
                "{slope} instead of {:?}",
                jacobian[pixel]
            );
        }
    }
}

#[test]
fn the_ellipse_matches_points_that_are_projected_one_by_one() {
    let camera = camera(0.6, 0.35, 6.0);
    let mut random = Pcg32::new(4);
    for mut blob in random_blobs(6, 9) {
        blob.size = blob.size.map(|size| 0.5 * size);
        let splat = camera.splat(&blob).unwrap();
        let axes = blob.axes();
        let count = 60_000;
        let (mut sums, mut squares) = ([0.0_f64; 2], [0.0_f64; 3]);
        for _ in 0..count {
            let steps = [0; 3].map(|_| normal(&mut random, 0.0, 1.0) as f32);
            let point = [0, 1, 2]
                .map(|i| blob.center[i] + (0..3).map(|k| axes[k][i] * steps[k]).sum::<f32>());
            let pixel = camera.project(point).unwrap();
            let [x, y] = [0, 1].map(|i| f64::from(pixel[i] - splat.center[i]));
            sums = [sums[0] + x, sums[1] + y];
            squares = [squares[0] + x * x, squares[1] + x * y, squares[2] + y * y];
        }
        let n = f64::from(count);
        let largest = f64::from(splat.covariance[0].max(splat.covariance[2]));
        assert!(
            sums.iter()
                .all(|sum| (sum / n).abs() < 0.1 * largest.sqrt())
        );
        for (sum, expected) in squares.iter().zip(splat.covariance) {
            // The perspective bends the blob a little, which J leaves out.
            assert!(
                (sum / n - f64::from(expected)).abs() < 0.04 * largest,
                "{} instead of {expected}",
                sum / n
            );
        }
    }
}

/// Evaluates every blob at every pixel, from the front to the back, without any limit.
fn slow_picture(blobs: &[Blob], camera: &Camera, scale: f64) -> Vec<[f64; 4]> {
    let mut splats: Vec<_> = blobs
        .iter()
        .filter_map(|blob| Some((camera.splat(blob)?, blob)))
        .collect();
    splats.sort_by(|(a, _), (b, _)| a.depth.total_cmp(&b.depth));
    let mut pixels = Vec::new();
    for i in 0..camera.width * camera.height {
        let place = [(i % camera.width) as f64, (i / camera.width) as f64];
        let mut pixel = [0.0, 0.0, 0.0, 1.0];
        for (splat, blob) in &splats {
            let [xx, xy, yy] = splat.covariance.map(|v| f64::from(v) * scale * scale);
            let before = xx * yy - xy * xy;
            let (xx, yy) = (xx + 0.1, yy + 0.1);
            let area = xx * yy - xy * xy;
            let [x, y] = [0, 1].map(|i| place[i] + 0.5 - f64::from(splat.center[i]));
            let square = (yy * x * x - 2.0 * xy * x * y + xx * y * y) / area;
            let fade = (before / area).max(0.0).sqrt();
            let part = pixel[3] * f64::from(blob.opacity) * fade * (-0.5 * square).exp();
            for c in 0..3 {
                pixel[c] += part * f64::from(blob.color[c]);
            }
            pixel[3] -= part;
        }
        pixels.push(pixel);
    }
    pixels
}

#[test]
fn the_picture_is_the_same_as_without_shortcuts() {
    let blobs = random_blobs(40, 3);
    let mut renderer = Renderer::default();
    for (yaw, scale) in [(0.0, 1.0), (2.0, 1.0), (4.0, 0.3)] {
        let camera = camera(yaw, 0.3, 5.0);
        let style = Style {
            scale,
            ..Style::default()
        };
        renderer.draw(&blobs, &camera, style);
        let slow = slow_picture(&blobs, &camera, f64::from(scale));
        let mut worst = 0.0_f64;
        for (fast, slow) in renderer.pixels().iter().zip(&slow) {
            for i in 0..4 {
                worst = worst.max((f64::from(fast[i]) - slow[i]).abs());
            }
        }
        // Each blob ends where it adds less than 1/255. A few of these ends can meet in one pixel.
        assert!(worst < 0.015, "{worst} at {yaw}");
    }
}

#[test]
fn blobs_come_sorted_by_depth() {
    let mut random = Pcg32::new(8);
    let depths: Vec<f32> = (0..5000)
        .map(|_| 2.0 + 9.0 * random.unit() as f32)
        .collect();
    let (mut order, mut buffer) = (Vec::new(), Vec::new());
    sort_by_depth(&depths, &mut order, &mut buffer);
    let mut all = order.clone();
    all.sort_unstable();
    assert!(all.iter().zip(0..5000).all(|(a, b)| *a == b));
    for pair in order.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|i| depths[i as usize]);
        assert!(a <= b + 9.0 / 500_000.0, "{a} before {b}");
    }
    // Blobs at the same depth keep the order of the list.
    for depths in [&[][..], &[3.0], &[2.0, 2.0, 2.0]] {
        sort_by_depth(depths, &mut order, &mut buffer);
        assert!(order.iter().zip(0..).all(|(a, b)| *a == b));
        assert_eq!(order.len(), depths.len());
    }
}

#[test]
fn the_order_changes_the_picture() {
    let [red, blue] = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let blob = |z, color| Blob {
        center: [0.0, 0.0, z],
        size: [0.6; 3],
        turn: [1.0, 0.0, 0.0, 0.0],
        color,
        opacity: 0.8,
    };
    let blobs = [blob(-1.0, blue), blob(1.0, red)];
    let mut renderer = Renderer::default();
    let middle = SIZE[0] * SIZE[1] / 2 + SIZE[0] / 2;
    let mut look = |yaw: f32, sorted: bool| {
        let style = Style {
            sorted,
            ..Style::default()
        };
        assert_eq!(renderer.draw(&blobs, &camera(yaw, 0.0, 5.0), style), 2);
        renderer.pixels()[middle]
    };
    let [r, _, b, light] = look(0.0, true);
    assert!((r - 0.8).abs() < 0.01 && (b - 0.16).abs() < 0.01);
    assert!((light - 0.04).abs() < 0.01);
    // From the other side, blue is in front.
    let [r, _, b, _] = look(std::f32::consts::PI, true);
    assert!((b - 0.8).abs() < 0.01 && (r - 0.16).abs() < 0.01);
    // Without sorting, the first one in the list wins, from both sides.
    let [r, _, b, _] = look(0.0, false);
    assert!(b > r);
}

#[test]
fn blobs_behind_the_camera_or_without_size_are_invisible() {
    let good = random_blobs(1, 2)[0];
    let camera = camera(0.0, 0.0, 5.0);
    let mut renderer = Renderer::default();
    let nothing = [0.0, 0.0, 0.0, 1.0];
    let cases = [
        Blob {
            center: [0.0, 0.0, 7.0],
            ..good
        },
        // Exactly at the eye.
        Blob {
            center: [0.0, 0.0, 5.0],
            ..good
        },
        Blob {
            size: [0.0; 3],
            ..good
        },
        Blob {
            center: [900.0, 0.0, 0.0],
            ..good
        },
        Blob {
            opacity: 0.0,
            ..good
        },
        Blob {
            center: [f32::NAN; 3],
            ..good
        },
        Blob {
            size: [f32::INFINITY; 3],
            ..good
        },
    ];
    for blob in cases {
        for solid in [false, true] {
            let style = Style {
                solid,
                ..Style::default()
            };
            assert_eq!(renderer.draw(&[blob], &camera, style), 0, "{blob:?}");
            assert!(renderer.pixels().iter().all(|pixel| *pixel == nothing));
        }
    }
    // A quaternion of length zero is no turn at all.
    let blob = Blob {
        turn: [0.0; 4],
        ..good
    };
    assert!(blob.covariance().iter().flatten().all(|v| v.is_finite()));
    // A flat blob, seen from its thin side, is fainter than a pixel is wide. From above, it is not.
    let flat = Blob {
        center: [0.0; 3],
        size: [0.5, 0.0, 0.5],
        turn: [1.0, 0.0, 0.0, 0.0],
        ..good
    };
    assert_eq!(renderer.draw(&[flat], &camera, Style::default()), 0);
    let above = Camera::orbit([0.0; 3], 5.0, [0.0, 1.2], 1.2, SIZE);
    assert_eq!(renderer.draw(&[flat], &above, Style::default()), 1);
}

#[test]
fn every_setting_of_the_page_gives_a_valid_picture() {
    let blobs = island();
    let mut renderer = Renderer::default();
    let mut bytes = Vec::new();
    let size = [120, 80];
    for scale in [0.0, 0.05, 1.0, 1.5] {
        for (yaw, pitch) in [(0.0, -1.5), (1.0, 0.0), (30.0, 1.5), (-9.0, 0.3)] {
            for distance in [0.5, 3.0, 12.0] {
                for (sorted, solid) in [(true, false), (false, false), (true, true)] {
                    let target = [0.0, 0.6, 0.0];
                    let camera = Camera::orbit(target, distance, [yaw, pitch], 1.7, size);
                    let style = Style {
                        scale,
                        sorted,
                        solid,
                    };
                    let drawn = renderer.draw(&blobs, &camera, style);
                    assert!(drawn <= blobs.len());
                    let range = -1e-3..=1.001;
                    let mut channels = renderer.pixels().iter().flatten();
                    assert!(channels.all(|v| range.contains(v)));
                    to_bytes(renderer.pixels(), [1.0; 3], &mut bytes);
                    assert_eq!(bytes.len(), 4 * size[0] * size[1]);
                }
            }
        }
    }
    // Without any size, only the background is left.
    let style = Style {
        scale: 0.0,
        ..Style::default()
    };
    assert_eq!(renderer.draw(&blobs, &camera(0.0, 0.3, 6.0), style), 0);
}

#[test]
fn solid_ellipses_have_a_sharp_border_at_one_deviation() {
    let blob = Blob {
        center: [0.0; 3],
        size: [0.5; 3],
        turn: [1.0, 0.0, 0.0, 0.0],
        color: [1.0; 3],
        opacity: 0.3,
    };
    let camera = camera(0.0, 0.0, 5.0);
    let mut renderer = Renderer::default();
    let style = Style {
        solid: true,
        ..Style::default()
    };
    renderer.draw(&[blob], &camera, style);
    let covered: f32 = renderer.pixels().iter().map(|pixel| 1.0 - pixel[3]).sum();
    let radius = camera.focal * 0.5 / 5.0;
    let area = std::f32::consts::PI * radius * radius;
    assert!((covered / area - 1.0).abs() < 0.05, "{covered} and {area}");
    let half_covered = |pixel: &[f32; 4]| pixel[3] > 0.0 && pixel[3] < 1.0;
    assert!(!renderer.pixels().iter().any(half_covered));
}
