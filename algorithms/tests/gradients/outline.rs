use algorithms::gradients::outline::{
    Method, Point, ShapeFit, coverage, difference, edge_slope, hard, inside, soft_slope,
};
use algorithms::more_statistic::Pcg32;
use std::f64::consts::TAU;

const SIDE: usize = 24;

fn area(shape: &[Point]) -> f64 {
    let next = shape.iter().cycle().skip(1);
    let sum: f64 = shape
        .iter()
        .zip(next)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum();
    0.5 * sum
}

/// Corners around a middle, so the edges never cross.
fn random_shape(random: &mut Pcg32, corners: usize) -> Vec<Point> {
    (0..corners)
        .map(|i| {
            let angle = TAU * (i as f64 + 0.6 * random.unit()) / corners as f64;
            let far = 4.0 + 7.0 * random.unit();
            [12.0 + far * angle.cos(), 12.0 + far * angle.sin()]
        })
        .collect()
}

#[test]
fn exact_pixels_add_up_to_the_area() {
    let mut random = Pcg32::new(1);
    for corners in [3, 5, 9] {
        let mut shape = random_shape(&mut random, corners);
        let picture = coverage(&shape, SIDE);
        assert!((picture.iter().sum::<f64>() - area(&shape)).abs() < 1e-9);
        assert!(picture.iter().all(|p| (-1e-12..=1.0 + 1e-12).contains(p)));
        // The turn of the corners does not matter.
        shape.reverse();
        for (a, b) in coverage(&shape, SIDE).iter().zip(&picture) {
            assert!((a - b).abs() < 1e-12);
        }
        // A pixel is about as full as the part of many small points that lie inside.
        let pixel = 12 * SIDE + 6;
        let count = 200;
        let points = (0..count * count).map(|i| {
            let [x, y] = [i % count, i / count].map(|v| (v as f64 + 0.5) / f64::from(count as u32));
            [6.0 + x, 12.0 + y]
        });
        let part = points.filter(|p| inside(&shape, *p)).count() as f64 / (count * count) as f64;
        assert!((part - picture[pixel]).abs() < 0.01);
    }
}

#[test]
fn points_on_the_edges_give_the_change_of_the_exact_picture() {
    let mut random = Pcg32::new(5);
    let target = coverage(&random_shape(&mut random, 6), SIDE);
    for corners in [3, 5, 8] {
        let shape = random_shape(&mut random, corners);
        let at = |i: usize, change: f64| {
            let mut shape = shape.clone();
            shape.as_flattened_mut()[i] += change;
            difference(&coverage(&shape, SIDE), &target)
        };
        let picture = coverage(&shape, SIDE);
        let (even, points) = edge_slope(&shape, &picture, &target, SIDE, 5000, None);
        assert_eq!(points.len(), 5000 * corners);
        // Few random points are noisy, but right on average.
        let mut mean = vec![0.0; 2 * corners];
        for _ in 0..2000 {
            let random = Some(&mut random);
            let few = edge_slope(&shape, &picture, &target, SIDE, 4, random).0;
            for (mean, few) in mean.iter_mut().zip(few.as_flattened()) {
                *mean += few / 2000.0;
            }
        }
        for (i, (even, mean)) in even.as_flattened().iter().zip(&mean).enumerate() {
            let truth = (at(i, 1e-5) - at(i, -1e-5)) / 2e-5;
            assert!((even - truth).abs() < 0.01, "{corners} {i}: {even} {truth}");
            assert!((mean - truth).abs() < 0.25, "{corners} {i}: {mean} {truth}");
        }
    }
}

#[test]
fn hard_pixels_do_not_feel_a_small_change() {
    let mut random = Pcg32::new(3);
    let mut changed = 0;
    for _ in 0..200 {
        let shape = random_shape(&mut random, 3);
        let mut moved = shape.clone();
        moved[0][0] += 1e-4;
        changed += usize::from(hard(&shape, SIDE) != hard(&moved, SIDE));
    }
    assert!(changed <= 2, "{changed}");
}

#[test]
fn soft_edges_have_the_slope_of_their_own_picture() {
    let mut random = Pcg32::new(4);
    let target = coverage(&random_shape(&mut random, 4), SIDE);
    for blur in [0.3, 1.0, 4.0] {
        let shape = random_shape(&mut random, 4);
        let (_, slope) = soft_slope(&shape, &target, SIDE, blur);
        for (i, exact) in slope.as_flattened().iter().enumerate() {
            let at = |change: f64| {
                let mut shape = shape.clone();
                shape.as_flattened_mut()[i] += change;
                soft_slope(&shape, &target, SIDE, blur).0
            };
            let near = (at(1e-6) - at(-1e-6)) / 2e-6;
            assert!(
                (near - exact).abs() < 1e-3 * (1.0 + exact.abs()),
                "{blur} {i}: {near} {exact}"
            );
        }
    }
}

const GOAL: [Point; 3] = [[4.0, 3.0], [20.0, 8.0], [9.0, 21.0]];
const START: [Point; 3] = [[8.0, 8.0], [15.0, 9.0], [11.0, 15.0]];

#[test]
fn corners_find_their_places_if_the_shapes_overlap() {
    let target = coverage(&GOAL, SIDE);
    for (method, close) in [(Method::Edges(8), 0.3), (Method::Soft(1.0), 0.5)] {
        let mut fit = ShapeFit::new(START.to_vec(), target.clone(), SIDE);
        for _ in 0..300 {
            fit.step(method, 0.2);
        }
        for (corner, goal) in fit.shape.iter().zip(GOAL) {
            let off = (corner[0] - goal[0]).hypot(corner[1] - goal[1]);
            assert!(off < close, "{method:?} {corner:?} {goal:?}");
        }
    }
    let mut fit = ShapeFit::new(START.to_vec(), target, SIDE);
    fit.step(Method::Hard, 0.2);
    assert_eq!(fit.shape, START);
}

#[test]
fn sharp_edges_do_not_see_a_target_that_they_do_not_touch() {
    // The triangle covers only ground, so every edge wants to move in, and the triangle vanishes.
    let target = coverage(&[[15.0, 15.0], [22.0, 16.0], [16.0, 22.0]], SIDE);
    let start = vec![[2.0, 2.0], [9.0, 3.0], [3.0, 9.0]];
    let mut fit = ShapeFit::new(start, target.clone(), SIDE);
    for _ in 0..300 {
        fit.step(Method::Edges(8), 0.2);
    }
    let empty = target.iter().map(|t| t * t).sum::<f64>();
    assert!(fit.off() > 0.95 * empty, "{} {empty}", fit.off());
}
