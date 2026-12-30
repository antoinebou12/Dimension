//! Pictures of layers, islands and sealed resin, against known areas and a slow search.

use algorithms::shapes::slicing::parts::Part;
use algorithms::shapes::slicing::regions::{area, covered};
use algorithms::shapes::slicing::resin::{
    Cell, Rule, Screen, Settings, Stack, inspect, light, slice,
};
use algorithms::shapes::slicing::{Mesh, outline};
use algorithms::statistic::Pcg32;

fn near(a: f64, b: f64, error: f64) {
    assert!((a - b).abs() <= error, "{a} is not {b}");
}

fn stack(part: Part, degrees: f64, settings: &Settings) -> Stack {
    slice(&part.mesh().tilted(degrees), settings).unwrap()
}

/// Area of a picture in square millimeters, with half bright pixels as half.
fn bright(picture: &[u8], screen: &Screen) -> f64 {
    picture.iter().map(|&p| f64::from(p) / 255.0).sum::<f64>() * screen.pixel_area()
}

/// Square millimeters of a kind in each layer.
fn areas(stack: &Stack, kind: Cell) -> Vec<f64> {
    let layers = stack.layers.iter();
    layers
        .map(|l| l.count(kind) as f64 * stack.screen.pixel_area())
        .collect()
}

#[test]
fn gray_pixels_keep_the_area() {
    let cylinder = Mesh::revolve(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]], 64);
    let loops = outline(&cylinder, 2.0).closed;
    for pixel in [0.3, 0.7, 1.3] {
        let screen = Screen::around(&cylinder, pixel).unwrap();
        let smooth = light(&loops, &screen, Rule::Winding, true);
        near(bright(&smooth, &screen) / area(&loops), 1.0, 0.005);
        let sharp = light(&loops, &screen, Rule::Winding, false);
        assert!(sharp.iter().all(|&p| p == 0 || p == 255));
        near(bright(&sharp, &screen) / area(&loops), 1.0, 0.03);
        // Without gray, only the middle of the pixel counts.
        for (i, &p) in sharp.iter().enumerate() {
            let inside =
                algorithms::shapes::slicing::regions::winding(&loops, screen.middle(i)) > 0;
            assert_eq!(p == 255, inside);
        }
    }
    // The border goes through the middle of the outer pixels.
    let block = Mesh::blocks(&[-2.5, 2.5], &[-2.0, 2.0], &[0.0, 1.0], |_| true);
    let screen = Screen {
        low: [-4.0, -4.0],
        pixel: 1.0,
        width: 8,
        height: 8,
    };
    let picture = light(&outline(&block, 0.5).closed, &screen, Rule::Winding, true);
    assert_eq!(picture[3 * 8..4 * 8], [0, 128, 255, 255, 255, 255, 128, 0]);
}

#[test]
fn only_the_winding_number_understands_overlapping_bodies() {
    let mesh = Part::Overlap.mesh();
    let loops = outline(&mesh, 12.5).closed;
    assert_eq!(loops.len(), 2);
    let union = area(&covered(&loops));
    let twice = area(&loops) - union;
    assert!(twice > 20.0);
    let screen = Screen::around(&mesh, 0.25).unwrap();
    let by = |rule| bright(&light(&loops, &screen, rule, true), &screen);
    near(by(Rule::Winding), union, 1.0);
    near(by(Rule::EvenOdd), union - twice, 1.0);
}

#[test]
fn the_hanging_block_of_the_arch_is_an_island_until_it_meets_the_bridge() {
    let settings = Settings::default();
    let arch = stack(Part::Arch, 0.0, &settings);
    // The block of 8 mm × 8 mm starts at a height of 16 mm. The bridge starts at 23 mm.
    let [(layer, pixels)] = arch.islands.as_slice() else {
        panic!("{} islands", arch.islands.len());
    };
    assert_eq!(*layer, 16);
    near(pixels.len() as f64 * arch.screen.pixel_area(), 64.0, 1e-9);
    for (k, loose) in areas(&arch, Cell::Loose).into_iter().enumerate() {
        near(loose, if (16..23).contains(&k) { 64.0 } else { 0.0 }, 1e-9);
    }
    // A column from the plate to the block holds it.
    let held = stack(
        Part::Arch,
        0.0,
        &Settings {
            supports: true,
            ..settings
        },
    );
    assert!(held.islands.is_empty() && areas(&held, Cell::Loose).iter().all(|&a| a == 0.0));
    assert_eq!((held.supports[0].from, held.supports[0].to), (0, 16));
    // On its back, there is nothing to hold.
    assert!(stack(Part::Arch, 180.0, &settings).islands.is_empty());
}

#[test]
fn a_pot_sucks_unless_it_leans_over_the_plate() {
    let settings = Settings::default();
    // With its bottom on the plate, the opening is always closed by the film.
    let upright = areas(&stack(Part::Pot, 0.0, &settings), Cell::Sealed);
    assert!(upright[..4].iter().all(|&a| a == 0.0));
    assert!(upright[4..].iter().all(|&a| a > 120.0), "{upright:?}");
    let radius: f64 = 6.5 + 5.5 * 13.5 / 24.0;
    near(
        upright[17] / (std::f64::consts::PI * radius * radius),
        1.0,
        0.02,
    );
    // With its rim on the plate, the plate closes the opening.
    let rim = areas(&stack(Part::Pot, 180.0, &settings), Cell::Sealed);
    assert!(rim[..24].iter().all(|&a| a > 120.0));
    // Tilted, air gets in below the rim.
    let tilted = areas(&stack(Part::Pot, 140.0, &settings), Cell::Sealed);
    assert!(
        tilted.iter().sum::<f64>() < 0.02 * rim.iter().sum::<f64>(),
        "{tilted:?}"
    );
}

#[test]
fn a_hollow_ball_keeps_the_resin_of_its_hole() {
    let settings = Settings {
        layer: 0.5,
        ..Settings::default()
    };
    let hole = Mesh::ball(10.0, 10.0).volume();
    near(
        stack(Part::HollowBall, 0.0, &settings).locked / hole,
        1.0,
        0.02,
    );
    for part in [Part::Pot, Part::Pawn, Part::Bracket] {
        assert_eq!(stack(part, 0.0, &settings).locked, 0.0);
    }
}

/// Pixels of `kind` that can be reached from the seeds through layers 0 to `top`, by trying again
/// and again until nothing changes.
fn slow_search(
    stack: &[Vec<bool>],
    width: usize,
    top: usize,
    kind: bool,
    seed: impl Fn(usize, usize) -> bool,
) -> Vec<Vec<bool>> {
    let size = stack[0].len();
    let mut found = vec![vec![false; size]; top + 1];
    loop {
        let mut changed = false;
        for k in 0..=top {
            for i in 0..size {
                if found[k][i] || stack[k][i] != kind {
                    continue;
                }
                let mut near = vec![];
                if i % width > 0 {
                    near.push((k, i - 1));
                }
                if i % width + 1 < width {
                    near.push((k, i + 1));
                }
                if i >= width {
                    near.push((k, i - width));
                }
                if i + width < size {
                    near.push((k, i + width));
                }
                if k > 0 {
                    near.push((k - 1, i));
                }
                if k < top {
                    near.push((k + 1, i));
                }
                if seed(k, i) || near.into_iter().any(|(k, i)| found[k][i]) {
                    found[k][i] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            return found;
        }
    }
}

#[test]
fn the_inspection_agrees_with_a_slow_search() {
    let mut random = Pcg32::new(5);
    let (width, height, layers) = (7, 6, 5);
    let mut seen = [0; 4];
    for round in 0..300 {
        let share = 0.3 + 0.5 * random.unit();
        let stack: Vec<Vec<bool>> = (0..layers)
            .map(|_| (0..width * height).map(|_| random.unit() < share).collect())
            .collect();
        let report = inspect(&stack, width);
        for k in 0..layers {
            let border = |_: usize, i: usize| {
                i < width
                    || i + width >= width * height
                    || i.is_multiple_of(width)
                    || i % width + 1 == width
            };
            let open = slow_search(&stack, width, k, false, border);
            let attached = slow_search(&stack, width, k, true, |k, _| k == 0);
            for i in 0..width * height {
                let expected = match (stack[k][i], attached[k][i], open[k][i]) {
                    (true, true, _) => Cell::Attached,
                    (true, false, _) => Cell::Loose,
                    (_, _, true) => Cell::Open,
                    _ => Cell::Sealed,
                };
                let found = report.cells[k][i];
                assert_eq!(found, expected, "round {round}, layer {k}, pixel {i}");
                seen[found as usize] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 100), "{seen:?}");
}
