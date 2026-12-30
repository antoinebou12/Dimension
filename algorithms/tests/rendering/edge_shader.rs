use algorithms::rendering::edge_shader::{Buffers, Filter, Operator, change, ink};

const SIDE: usize = 24;

fn picture(value: impl Fn(f32, f32) -> f32) -> Vec<f32> {
    let at = |i: usize| value((i % SIDE) as f32, (i / SIDE) as f32);
    (0..SIDE * SIDE).map(at).collect()
}

fn gray(values: &[f32]) -> Vec<[f32; 3]> {
    values.iter().map(|v| [*v; 3]).collect()
}

fn filter(operator: Operator, reach: usize, bends: bool) -> Filter {
    Filter {
        operator,
        reach,
        limits: [0.1, 0.02, 0.4],
        bends,
    }
}

#[test]
fn a_step_gives_its_height_and_a_line_with_the_right_width() {
    let step = gray(&picture(|x, _| if x < 12.0 { 0.2 } else { 0.7 }));
    for (operator, reach, wide) in [
        (Operator::Sobel, 1, 2),
        (Operator::Sobel, 3, 6),
        (Operator::Roberts, 1, 1),
        (Operator::Roberts, 4, 4),
    ] {
        let filter = filter(operator, reach, true);
        let buffers = Buffers {
            width: SIDE,
            color: &step,
            nearness: &[],
            normals: &[],
        };
        let row: Vec<f32> = (0..SIDE)
            .map(|x| filter.changes(&buffers, x, 10)[0])
            .collect();
        let line: Vec<&f32> = row.iter().filter(|c| **c > 0.0).collect();
        assert_eq!(line.len(), wide, "{operator:?} {reach}");
        let height = 0.5 * 3.0_f32.sqrt();
        assert!(line.iter().all(|c| (**c - height).abs() < 1e-5), "{row:?}");
    }
}

#[test]
fn on_an_even_slope_sobel_finds_twice_the_slope_in_any_direction() {
    for degrees in [0.0_f32, 30.0, 45.0, 80.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let slope = |[x, y]: [isize; 2]| [0.03 * (x as f32 * cos + y as f32 * sin)];
        let found = change(Operator::Sobel, slope);
        assert!((found - 0.06).abs() < 1e-6, "{degrees}: {found}");
    }
}

/// The eye is 1 above a floor and looks straight ahead. Behind the floor stands a wall.
#[test]
fn a_flat_floor_is_no_line_but_the_outline_of_a_ball_is() {
    let floor = |y: f32| 0.02 * (y - 4.0);
    let nearness = picture(|x, y| {
        let in_ball = (x - 12.0).hypot(y - 16.0) < 4.0;
        if in_ball { 0.45 } else { floor(y).max(0.1) }
    });
    let buffers = Buffers {
        width: SIDE,
        color: &[],
        nearness: &nearness,
        normals: &[],
    };
    let lines = |bends| {
        let lines = filter(Operator::Sobel, 1, bends).lines(&buffers);
        move |x: usize, y: usize| lines[y * SIDE + x][1]
    };
    let (slopes, bends) = (lines(false), lines(true));
    assert!(slopes(3, 14) > 0.5, "a plain Sobel filter blackens it");
    assert!(bends(3, 14) < 1e-3, "an even change is no bend");
    assert!(bends(12, 12) > 0.9 && bends(8, 16) > 0.9, "the outline");
    assert!(bends(12, 16) < 1e-3, "the middle of the ball");
}

#[test]
fn the_ink_starts_at_the_limit() {
    assert!(ink(0.1, 0.1) < 1e-6 && ink(0.15, 0.1) > 1.0 - 1e-6);
    assert!((ink(0.125, 0.1) - 0.5).abs() < 1e-4);
}
