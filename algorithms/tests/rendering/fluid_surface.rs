use algorithms::rendering::fluid_surface::{Filter, Front};

const SIZE: usize = 80;
const RADIUS: f32 = 6.0;

/// A sheet of particles, and one drop far in front of its middle.
fn scene() -> Front {
    let row = |i: usize| i as f32 * 8.0;
    let mut particles: Vec<_> = (0..11 * 11)
        .map(|i| [row(i % 11), row(i / 11), 200.0])
        .collect();
    particles.push([40.0, 40.0, 100.0]);
    Front::new(SIZE, SIZE, &particles, RADIUS)
}

/// How much the sheet goes up and down next to the drop.
fn bumps(front: &Front) -> f32 {
    let depths = || (16..64).filter_map(|x| front.depth(x, 16));
    depths().fold(f32::MIN, f32::max) - depths().fold(f32::MAX, f32::min)
}

#[test]
fn balls_melt_into_one_surface() {
    let front = scene();
    assert!(bumps(&front) > 1.0);
    for filter in [Filter::Blur, Filter::Bilateral, Filter::NarrowRange] {
        let smooth = front.smoothed(filter, 12);
        assert!(bumps(&smooth) < 0.15 * bumps(&front), "{filter:?}");
        let [x, y, z] = smooth.normal(30, 20).unwrap();
        assert!(z > 0.99 && (x * x + y * y + z * z - 1.0).abs() < 1e-5);
    }
}

#[test]
fn a_drop_in_front_keeps_its_border() {
    let front = scene();
    let off = |filter: Filter| {
        let smooth = front.smoothed(filter, 12);
        let moved = |x: usize| (smooth.depth(x, 40).unwrap() - front.depth(x, 40).unwrap()).abs();
        // In the middle of the drop, and on the sheet close to it.
        moved(40).max(moved(48))
    };
    assert!(off(Filter::Blur) > 20.0);
    assert!(off(Filter::Bilateral) < RADIUS);
    assert!(off(Filter::NarrowRange) < 1.3 * RADIUS);
}
