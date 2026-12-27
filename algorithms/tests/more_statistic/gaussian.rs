use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal_density;
use algorithms::more_statistic::gaussian::*;

/// A matrix L·Lᵀ with a random L, so it is the covariance of some Gaussian.
fn random_gaussian<const N: usize>(random: &mut Pcg32) -> Gaussian<N> {
    let mut l = [[0.0; N]; N];
    for (i, row) in l.iter_mut().enumerate() {
        for v in &mut row[..i] {
            *v = 2.0 * random.unit() - 1.0;
        }
        row[i] = 0.5 + random.unit();
    }
    let entry = |i: usize, j: usize| (0..N).map(|k| l[i][k] * l[j][k]).sum();
    let covariance = std::array::from_fn(|i| std::array::from_fn(|j| entry(i, j)));
    let mean = std::array::from_fn(|_| 2.0 * random.unit() - 1.0);
    Gaussian::new(mean, covariance).unwrap()
}

#[test]
fn densities_match_the_formulas_in_books() {
    let mut random = Pcg32::new(1);
    for _ in 0..100 {
        let [x, y, z] = [0; 3].map(|_| 4.0 * random.unit() - 2.0);

        let line = random_gaussian::<1>(&mut random);
        let deviation = line.covariance()[0][0].sqrt();
        let expected = normal_density((x - line.mean()[0]) / deviation) / deviation;
        assert!((line.density([x]) / expected - 1.0).abs() < 1e-12);

        // The formula of the bivariate normal distribution with the correlation r.
        let plane = random_gaussian::<2>(&mut random);
        let [[xx, xy], [_, yy]] = plane.covariance();
        let [a, b] = [
            (x - plane.mean()[0]) / xx.sqrt(),
            (y - plane.mean()[1]) / yy.sqrt(),
        ];
        let r = xy / (xx * yy).sqrt();
        let rest = 1.0 - r * r;
        let exponent = (a * a - 2.0 * r * a * b + b * b) / (2.0 * rest);
        let expected = (-exponent).exp() / (std::f64::consts::TAU * (xx * yy * rest).sqrt());
        assert!((plane.density([x, y]) / expected - 1.0).abs() < 1e-11);

        // Without entries beside the diagonal, the blob is a product of three bells.
        let widths = [0.5, 1.0, 2.0];
        let square =
            std::array::from_fn(|i| std::array::from_fn(|j| widths[i] * widths[j] * same(i, j)));
        let blob = Gaussian::new([0.0; 3], square).unwrap();
        let bell = |v: f64, width: f64| normal_density(v / width) / width;
        let expected = bell(x, 0.5) * bell(y, 1.0) * bell(z, 2.0);
        assert!((blob.density([x, y, z]) / expected - 1.0).abs() < 1e-12);
    }
}

fn same(i: usize, j: usize) -> f64 {
    f64::from(u8::from(i == j))
}

#[test]
fn all_heights_of_a_blob_sum_up_to_one() {
    let blob = random_gaussian::<3>(&mut Pcg32::new(5));
    let (steps, size) = (60, 0.25);
    let place = |i: usize| (i as f64 - 0.5 * steps as f64) * size;
    let mut sum = 0.0;
    for i in 0..steps * steps * steps {
        let point = [i % steps, i / steps % steps, i / steps / steps].map(place);
        sum += blob.density(point);
    }
    // The grid ends a few widths away from the middle, so a tiny part of the tails is missing.
    assert!((sum * size.powi(3) - 1.0).abs() < 1e-5, "{sum}");
}

#[test]
fn samples_have_the_mean_and_the_covariance() {
    let mut random = Pcg32::new(2);
    let blob = random_gaussian::<3>(&mut random);
    let count = 100_000;
    let points: Vec<_> = (0..count).map(|_| blob.sample(&mut random)).collect();
    let average = |f: &dyn Fn(&[f64; 3]) -> f64| points.iter().map(f).sum::<f64>() / count as f64;
    for i in 0..3 {
        let mean = average(&|p| p[i]);
        assert!((mean - blob.mean()[i]).abs() < 0.02);
        for j in 0..3 {
            let covariance = average(&|p| (p[i] - blob.mean()[i]) * (p[j] - blob.mean()[j]));
            assert!((covariance - blob.covariance()[i][j]).abs() < 0.03);
        }
    }
}

#[test]
fn the_shares_are_those_of_counted_points() {
    let mut random = Pcg32::new(3);
    let line = random_gaussian::<1>(&mut random);
    let plane = random_gaussian::<2>(&mut random);
    let count = 50_000;
    for k in [1.0, 2.0, 3.0] {
        let mut inside = [0; 2];
        for _ in 0..count {
            let [on_line, in_plane] = [
                line.squared_distance(line.sample(&mut random)),
                plane.squared_distance(plane.sample(&mut random)),
            ];
            inside[0] += u32::from(on_line <= k * k);
            inside[1] += u32::from(in_plane <= k * k);
        }
        let [on_line, in_plane] = inside.map(|n| f64::from(n) / f64::from(count));
        assert!((on_line - share_within(k)).abs() < 0.007, "{k}: {on_line}");
        assert!(
            (in_plane - share_inside(k)).abs() < 0.007,
            "{k}: {in_plane}"
        );
    }
}

#[test]
fn sums_and_products_are_gaussians_again() {
    let mut random = Pcg32::new(4);
    for _ in 0..100 {
        let [a, b] = [0; 2].map(|_| random_gaussian::<3>(&mut random));
        let (factor, both) = a.times(&b).unwrap();
        let point = [0; 3].map(|_| 3.0 * random.unit() - 1.5);
        let expected = a.density(point) * b.density(point);
        assert!((factor * both.density(point) / expected - 1.0).abs() < 1e-9);
        // The order does not matter.
        let (other_factor, other) = b.times(&a).unwrap();
        assert!((factor - other_factor).abs() < 1e-12);
        assert!((both.density(point) - other.density(point)).abs() < 1e-9);
    }

    // The sum of two random numbers has the density ∫ a(t)·b(x − t) dt.
    let a = Gaussian::new([1.0], [[0.6]]).unwrap();
    let b = Gaussian::new([-2.0], [[1.7]]).unwrap();
    let sum = a.plus(&b).unwrap();
    for x in [-3.0, -1.0, 0.5] {
        let parts = (-2000..2000).map(|i| f64::from(i) * 0.01);
        let blurred: f64 = parts.map(|t| a.density([t]) * b.density([x - t])).sum();
        assert!((0.01 * blurred - sum.density([x])).abs() < 1e-12);
    }
}

#[test]
fn an_ellipse_and_its_covariance_say_the_same() {
    for step in 0..64 {
        let angle = f64::from(step) * std::f64::consts::PI / 64.0;
        let before = Ellipse {
            radii: [3.0, 0.5],
            direction: [angle.cos(), angle.sin()],
        };
        let after = Ellipse::of(before.covariance());
        assert!((after.radii[0] - 3.0).abs() < 1e-12 && (after.radii[1] - 0.5).abs() < 1e-12);
        // An axis has no front, so the direction may be the opposite one.
        let [c, s] = after.direction;
        assert!((c * angle.sin() - s * angle.cos()).abs() < 1e-12);
        // Along the axis, the end of the ellipse is one standard deviation away.
        let hill = Gaussian::new([0.0; 2], before.covariance()).unwrap();
        assert!((hill.squared_distance([3.0 * c, 3.0 * s]) - 1.0).abs() < 1e-9);
    }
    // A line, a point, and a circle, where every direction is right.
    assert_eq!(Ellipse::of([[4.0, 0.0], [0.0, 0.0]]).radii, [2.0, 0.0]);
    assert_eq!(Ellipse::of([[0.0; 2]; 2]).radii, [0.0, 0.0]);
    assert_eq!(Ellipse::of([[9.0, 0.0], [0.0, 9.0]]).radii, [3.0, 3.0]);
}

#[test]
fn a_covariance_must_have_a_width_in_every_direction() {
    let new = |matrix| Gaussian::new([0.0; 2], matrix).err();
    assert_eq!(new([[1.0, 0.0], [0.0, 1.0]]), None);
    assert_eq!(new([[1.0, 0.99], [0.99, 1.0]]), None);
    for flat in [
        [[1.0, 1.0], [1.0, 1.0]],
        [[1.0, 2.0], [2.0, 1.0]],
        [[0.0; 2]; 2],
        [[-1.0, 0.0], [0.0, 1.0]],
        [[f64::NAN; 2]; 2],
        [[f64::INFINITY, 0.0], [0.0, 1.0]],
    ] {
        assert_eq!(new(flat), Some(BadCovariance::NotPositive), "{flat:?}");
    }
    let skewed = [[1.0, 0.5], [0.4, 1.0]];
    assert_eq!(new(skewed), Some(BadCovariance::NotSymmetric));
}

#[test]
fn balls_on_a_board_of_pins_form_a_bell() {
    let mut random = Pcg32::new(6);
    for (rows, right) in [(12, 0.5), (16, 0.3), (1, 0.5)] {
        let mut board = PinBoard::new(rows, right);
        let balls = 40_000;
        for _ in 0..balls {
            let path = board.drop_ball(&mut random);
            assert_eq!(u64::from(path) >> rows, 0, "one bit for each row");
        }
        let bell = board.bell().unwrap();
        let share = |i: usize| f64::from(board.bins()[i]) / f64::from(balls);
        let mean: f64 = (0..=rows).map(|i| i as f64 * share(i)).sum();
        let variance: f64 = (0..=rows)
            .map(|i| (i as f64 - mean).powi(2) * share(i))
            .sum();
        assert!((mean - bell.mean()[0]).abs() < 0.04);
        assert!((variance / bell.covariance()[0][0] - 1.0).abs() < 0.03);
        for i in 0..=rows {
            // With a single row the two bins are far from a bell, so there is nothing to compare.
            if rows > 1 {
                let height = bell.density([i as f64]);
                assert!((share(i) - height).abs() < 0.02, "row {rows}, bin {i}");
            }
        }
    }
    assert!(PinBoard::new(0, 0.5).bell().is_err());
    assert!(PinBoard::new(5, 1.0).bell().is_err());
}
