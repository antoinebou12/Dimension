use algorithms::more_statistic::random::Pcg32;
use algorithms::shapes::predicates::{in_circle, turn};

/// The sign of `turn` with whole numbers, which are never rounded.
fn whole_turn(a: [i128; 2], b: [i128; 2], c: [i128; 2]) -> i128 {
    ((a[0] - c[0]) * (b[1] - c[1]) - (a[1] - c[1]) * (b[0] - c[0])).signum()
}

/// The sign of `in_circle` with whole numbers.
fn whole_in_circle(points: [[i128; 2]; 4]) -> i128 {
    let [a, b, c, d] = points;
    let from_d = |p: [i128; 2]| [p[0] - d[0], p[1] - d[1]];
    let square = |p: [i128; 2]| p[0] * p[0] + p[1] * p[1];
    let area = |p: [i128; 2], q: [i128; 2]| p[0] * q[1] - p[1] * q[0];
    let [a, b, c] = [a, b, c].map(from_d);
    (square(a) * area(b, c) + square(b) * area(c, a) + square(c) * area(a, b)).signum()
}

fn sign(x: f64) -> i128 {
    i128::from(x > 0.0) - i128::from(x < 0.0)
}

fn whole(random: &mut Pcg32, size: u32) -> [i128; 2] {
    [0, 1].map(|_| i128::from(random.below(2 * size)) - i128::from(size))
}

#[test]
fn signs_next_to_a_line_are_right() {
    // The picture from the paper of Shewchuk: places around (0.5, 0.5), as close as an f64 allows,
    // and the line from (12, 12) to (24, 24). All coordinates are whole numbers times 2⁻⁵³.
    let unit = 2_f64.powi(-53);
    let mut wrong = 0;
    for i in 0..64 {
        for j in 0..64 {
            let c = [0.5 + f64::from(i) * unit, 0.5 + f64::from(j) * unit];
            let whole = |x: f64| (x / unit) as i128;
            let exact = whole_turn(
                [whole(12.0); 2],
                [whole(24.0); 2],
                [whole(c[0]), whole(c[1])],
            );
            assert_eq!(sign(turn([12.0; 2], [24.0; 2], c)), exact);
            let rounded = (12.0 - c[0]) * (24.0 - c[1]) - (12.0 - c[1]) * (24.0 - c[0]);
            wrong += i32::from(sign(rounded) != exact);
        }
    }
    // The plain formula fails often here, so this is a real test.
    assert!(wrong > 1000, "{wrong}");
}

#[test]
fn signs_next_to_a_circle_are_right() {
    let mut random = Pcg32::new(3);
    let mut zeros = 0;
    for round in 0..20_000 {
        // Many points on a circle with whole numbers: (x, y), (−y, x) and so on.
        let size = [6, 1 << 28][round % 2];
        let center = whole(&mut random, size);
        let [x, y] = whole(&mut random, size);
        let mut points = [[x, y], [-y, x], [-x, -y], [y, -x]];
        random.shuffle(&mut points);
        let mut points = points.map(|p| [p[0] + center[0], p[1] + center[1]]);
        if random.below(2) == 0 {
            // One step away from the circle, or not at all.
            points[random.below(4) as usize][0] += i128::from(random.below(3)) - 1;
        }
        let exact = whole_in_circle(points);
        let [a, b, c, d] = points.map(|p| p.map(|x| x as f64));
        assert_eq!(sign(in_circle(a, b, c, d)), exact);
        zeros += usize::from(exact == 0);
    }
    assert!((5_000..20_000).contains(&zeros), "{zeros}");
}

#[test]
fn numbers_of_very_different_size_do_not_confuse_the_signs() {
    let mut random = Pcg32::new(8);
    let mut number = || {
        let size = 10_f64.powi(random.below(24) as i32 - 12);
        size * (2.0 * random.unit() - 1.0)
    };
    for _ in 0..3000 {
        // These eight points have the same distance from zero, whatever x and y are.
        let (x, y) = (number(), number());
        let circle = [[x, y], [-y, x], [-x, -y], [y, -x], [y, x], [-x, y]];
        for [i, j, k, l] in [[0, 1, 2, 3], [0, 4, 5, 1], [3, 5, 2, 4]] {
            let [a, b, c, d] = [i, j, k, l].map(|i| circle[i]);
            assert!(in_circle(a, b, c, d) == 0.0);
            assert!(turn(a, a, b) == 0.0 && turn(a, b, a) == 0.0);
        }
        // Swapping two points turns the sign around.
        let [a, b, c] = [0, 1, 2].map(|_| [number(), number()]);
        let near = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        assert_eq!(sign(turn(a, b, near)), -sign(turn(b, a, near)));
        assert_eq!(sign(turn(a, b, near)), sign(turn(near, a, b)));
        for p in [near, c, [x, y]] {
            let first = sign(in_circle(a, b, c, p));
            assert_eq!(first, -sign(in_circle(b, a, c, p)));
            assert_eq!(first, sign(in_circle(c, a, b, p)));
            assert_eq!(first, sign(in_circle(p, c, b, a)));
        }
    }
}
