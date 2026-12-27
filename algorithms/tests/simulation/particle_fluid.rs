use algorithms::more_statistic::Pcg32;
use algorithms::simulation::kernels::{Kernel, Shape};
use algorithms::simulation::particle_fluid::*;

const FRAME: f32 = 1.0 / 60.0;
const SPACING: f32 = 0.05;

/// Particles at random places in a box that is much larger, so that no wall is near.
fn cloud(count: usize) -> ParticleFluid {
    let mut water = ParticleFluid::new([3.0, 3.0], SPACING);
    let mut random = Pcg32::new(3);
    for _ in 0..count {
        let mut coordinate = || 1.2 + 0.6 * random.unit_f32();
        water.add([coordinate(), coordinate()]);
    }
    water
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f64 {
    f64::from(a[0] - b[0]).hypot(f64::from(a[1] - b[1]))
}

/// Density of calm water: one particle on each square, measured without any shortcut.
fn calm_density(kernel: Kernel) -> f64 {
    let along = |i: i32| f64::from(i) * f64::from(SPACING);
    let square = (-3..=3).flat_map(|x| (-3..=3).map(move |y| (x, y)));
    square
        .map(|(x, y)| kernel.weight(along(x).hypot(along(y))))
        .sum()
}

#[test]
fn densities_and_pushes_match_the_formulas() {
    let mut water = cloud(150);
    water.cohesion = 1.0;
    water.relaxation = 0.0;
    water.find_pairs();
    water.measure_density();
    let radius = f64::from(water.radius());
    let weight = Kernel::new(Shape::Poly6, radius, 2);
    let push = Kernel::new(Shape::Spiky, radius, 2);
    let calm = calm_density(weight);
    let mut pairs = 0;
    for (i, &here) in water.positions.iter().enumerate() {
        let mut density = 0.0;
        let (mut own, mut squares) = ([0.0; 2], 0.0);
        for (j, &there) in water.positions.iter().enumerate() {
            let r = distance(here, there);
            density += weight.weight(r) / calm;
            if i != j {
                pairs += usize::from(r < radius);
                let slope = push.slope(r) / calm;
                squares += slope * slope;
                own[0] += slope * f64::from(here[0] - there[0]) / r;
                own[1] += slope * f64::from(here[1] - there[1]) / r;
            }
        }
        let expected = -(density - 1.0) / (own[0] * own[0] + own[1] * own[1] + squares);
        let near = |a: f32, b: f64| (f64::from(a) - b).abs() < 2e-3 * (0.01 + b.abs());
        assert!(near(water.densities[i], density), "{density}");
        assert!(
            near(water.pushes[i], expected),
            "{} {expected}",
            water.pushes[i]
        );
    }
    assert_eq!(water.pair_count(), pairs / 2);
}

#[test]
fn a_wall_counts_as_water() {
    let radius = f64::from(2.5 * SPACING);
    let weight = Kernel::new(Shape::Poly6, radius, 2);
    for part in [0.2, 0.4, 0.7, 1.1] {
        // The part of the kernel behind the wall, added up over a fine grid.
        let height = part * radius;
        let cell = radius / 200.0;
        let cells = (0..200).flat_map(|x| (0..200).map(move |y| (x, y)));
        let behind = cells.map(|(x, y)| {
            let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            2.0 * cell * cell * weight.weight((x * cell).hypot(height + y * cell))
        });
        let expected = weight.weight(0.0) / calm_density(weight) + behind.sum::<f64>();

        let mut water = ParticleFluid::new([1.0, 1.0], SPACING);
        water.add([0.5, height as f32]);
        water.find_pairs();
        water.measure_density();
        let found = f64::from(water.densities[0]);
        assert!(
            (found - expected).abs() < 0.005,
            "{part}: {found} {expected}"
        );
    }
}

#[test]
fn corrections_make_the_water_even_and_keep_the_momentum() {
    let mut water = cloud(200);
    water.gravity = [0.0; 2];
    water.viscosity = 0.1;
    let mut random = Pcg32::new(4);
    for v in &mut water.velocities {
        *v = [random.unit_f32(), random.unit_f32() - 0.7];
    }
    let momentum = |water: &ParticleFluid| {
        let sum = |k: usize| water.velocities.iter().map(|v| v[k]).sum::<f32>();
        [sum(0), sum(1)]
    };
    let highest = |water: &ParticleFluid| water.densities.iter().copied().fold(0.0, f32::max);
    let start = momentum(&water);
    water.find_pairs();
    water.measure_density();
    let before = highest(&water);
    (0..5).for_each(|_| water.step(FRAME));
    assert!(
        before > 2.0 && highest(&water) < 1.1,
        "{before} {}",
        highest(&water)
    );
    let end = momentum(&water);
    assert!(
        (0..2).all(|k| (end[k] - start[k]).abs() < 0.1),
        "{start:?} {end:?}"
    );
}

#[test]
fn water_in_a_box_becomes_calm_at_the_right_height() {
    let mut water = ParticleFluid::new([1.0, 2.0], SPACING);
    water.fill([0.0, 0.0], [0.5, 1.0]);
    assert_eq!(water.positions.len(), 200);
    (0..400).for_each(|_| water.step(FRAME));
    // Half of the width at first, so half as high at the end. The middle of the water is at 0.25.
    let middle = water.positions.iter().map(|p| p[1]).sum::<f32>() / 200.0;
    assert!((middle - 0.25).abs() < 0.02, "{middle}");
    let speed = water
        .velocities
        .iter()
        .map(|v| v[0].hypot(v[1]))
        .sum::<f32>()
        / 200.0;
    assert!(speed < 0.3, "{speed}");
    assert!(water.densities.iter().all(|d| *d < 1.3));
    // Sorting must not lose anyone.
    let mut ids = water.ids.clone();
    ids.sort_unstable();
    assert!(ids.iter().enumerate().all(|(i, id)| i as u32 == *id));
}

#[test]
fn nothing_leaves_the_box_and_nothing_sticks_together() {
    let mut water = ParticleFluid::new([0.7, 0.4], SPACING);
    (0..30).for_each(|_| water.add([0.0, 0.0]));
    (0..10).for_each(|i| water.add([0.5, 0.2 + 0.01 * i as f32]));
    water.velocities.fill([900.0, -1e5]);
    for _ in 0..120 {
        water.step(FRAME);
        let inside = |p: &[f32; 2]| (0.0..=0.7).contains(&p[0]) && (0.0..=0.4).contains(&p[1]);
        assert!(water.positions.iter().all(inside));
    }
    assert!(water.densities.iter().all(|d| *d < 1.5));
}

#[test]
fn a_box_can_be_empty_or_hold_one_drop() {
    let mut water = ParticleFluid::new([1.0, 1.0], SPACING);
    water.step(FRAME);
    assert_eq!(water.pair_count(), 0);
    water.add([0.5, 0.9]);
    (0..120).for_each(|_| water.step(FRAME));
    assert!(water.positions[0][1] < 0.1, "{:?}", water.positions);
}
