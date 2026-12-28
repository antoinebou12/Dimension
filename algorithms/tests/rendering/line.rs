use algorithms::more_statistic::Pcg32;
use algorithms::rendering::line::draw_line;

fn pixels(from: [i32; 2], to: [i32; 2]) -> Vec<[i32; 2]> {
    let mut out = Vec::new();
    draw_line(from, to, |x, y, _| out.push([x, y]));
    out
}

#[test]
fn lines_stay_within_half_a_pixel() {
    let mut random = Pcg32::new(1);
    let mut place = || random.below(41) as i32 - 20;
    for _ in 0..500 {
        let (from, to) = ([place(), place()], [place(), place()]);
        let line = pixels(from, to);
        let sides = [0, 1].map(|i| to[i] - from[i]);
        let long = usize::from(sides[1].abs() > sides[0].abs());
        assert_eq!(line.len(), sides[long].unsigned_abs() as usize + 1);
        assert_eq!((line[0], line[line.len() - 1]), (from, to));
        for (i, pixel) in line.iter().enumerate() {
            // One pixel per step along the longer side, and the rounded true place on the other.
            let step = i as i32 * sides[long].signum();
            assert_eq!(pixel[long], from[long] + step);
            let part = i as f64 / (line.len() - 1).max(1) as f64;
            let exact = f64::from(from[1 - long]) + part * f64::from(sides[1 - long]);
            assert!((f64::from(pixel[1 - long]) - exact).abs() < 0.5 + 1e-9);
        }
    }
}

#[test]
fn the_error_belongs_to_the_diagonal_neighbor() {
    draw_line([0, 0], [7, 3], |x, y, error| {
        let line = |x: i32, y: i32| i64::from(7 * y - 3 * x);
        assert_eq!(error, line(x + 1, y + 1));
    });
}

#[test]
fn one_point_and_the_largest_numbers_work() {
    assert_eq!(pixels([3, 4], [3, 4]), [[3, 4]]);
    let far = i32::MAX;
    assert_eq!(pixels([far - 2, far], [far, far]).len(), 3);
    assert_eq!(pixels([-far, 1 - far], [-far, -far]).len(), 2);
}
