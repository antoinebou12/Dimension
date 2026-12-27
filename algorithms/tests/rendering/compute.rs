use algorithms::rendering::compute::{Grid, sum_rounds};

fn picture(count: usize) -> Vec<f32> {
    (0..count)
        .map(|i| ((i * 37) % 101) as f32 / 100.0)
        .collect()
}

#[test]
fn groups_make_the_same_picture_with_fewer_reads() {
    for (width, height) in [(24, 18), (17, 5), (1, 1), (8, 8)] {
        let input = picture(width * height);
        for group in [1, 3, 8, 40] {
            for radius in [0, 1, 4] {
                let grid = Grid {
                    width,
                    height,
                    group,
                };
                let (alone, together) = (
                    grid.blur_alone(&input, radius),
                    grid.blur_in_groups(&input, radius),
                );
                for (a, b) in alone.cells.iter().zip(&together.cells) {
                    assert!(
                        (a - b).abs() < 1e-5,
                        "{a} and {b} with {grid:?}, radius {radius}"
                    );
                }
                let [columns, rows] = grid.groups();
                assert_eq!(alone.reads, width * height * (2 * radius + 1).pow(2));
                assert_eq!(together.reads, columns * rows * (group + 2 * radius).pow(2));
            }
        }
    }
    let grid = Grid {
        width: 64,
        height: 64,
        group: 8,
    };
    let input = picture(64 * 64);
    assert_eq!(grid.blur_alone(&input, 2).reads, 102_400);
    assert_eq!(grid.blur_in_groups(&input, 2).reads, 9_216);
}

#[test]
fn a_blur_keeps_a_flat_picture() {
    let grid = Grid {
        width: 9,
        height: 7,
        group: 4,
    };
    assert!(
        grid.blur_in_groups(&[0.5; 63], 3)
            .cells
            .iter()
            .all(|c| (c - 0.5).abs() < 1e-6)
    );
}

#[test]
fn pairs_need_few_rounds_and_keep_the_sum() {
    for count in 0..70_u32 {
        let numbers: Vec<f64> = (0..count).map(f64::from).collect();
        let rounds = sum_rounds(&numbers);
        let sum = f64::from(count * count.saturating_sub(1) / 2);
        assert!(rounds.iter().all(|round| round.iter().sum::<f64>() == sum));
        assert_eq!(
            rounds.len(),
            1 + count.max(1).next_power_of_two().ilog2() as usize
        );
    }
}
