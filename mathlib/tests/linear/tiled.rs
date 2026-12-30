use mathlib::linear::tiled::{TiledPhase, tiled_product};
use mathlib::{Matrix, Storage};

fn numbers(rows: usize, cols: usize, seed: usize) -> Matrix<f32> {
    let data: Vec<f32> = (0..rows * cols)
        .map(|i| ((i * 7 + seed) % 11) as f32 - 5.0)
        .collect();
    Matrix::from_vec(&data, rows, cols, Storage::Column)
}

#[test]
fn groups_of_any_size_give_the_product() {
    for (m, k, n) in [(4, 4, 4), (5, 3, 2), (2, 7, 9), (1, 1, 1)] {
        let (a, b) = (numbers(m, k, 1), numbers(k, n, 4));
        for size in [1, 2, 3, 4, 16] {
            let product = tiled_product(&a, &b, size).unwrap();
            let right = &a * &b;
            let same = |i, j| product.result.get(i, j) == right.get(i, j);
            let all = (0..m).all(|i| (0..n).all(|j| same(i, j)));
            assert!(all, "{m} x {k} x {n}, groups of {size}");
            let sums = &product.steps.last().unwrap().sums;
            assert_eq!(sums, product.result.data());
        }
    }
}

#[test]
fn larger_groups_read_less() {
    let (a, b) = (numbers(8, 8, 1), numbers(8, 8, 4));
    let reads = |size| tiled_product(&a, &b, size).unwrap().reads;
    // Alone, each of the 64 workers reads a whole row and a whole column.
    assert_eq!(reads(1), 64 * 16);
    assert_eq!(reads(4), 64 * 4);
    assert_eq!(reads(8), 64 * 2);
}

#[test]
fn steps_fetch_multiply_and_write() {
    use TiledPhase::{Fetch, Multiply, Write};

    let product = tiled_product(&numbers(2, 3, 0), &numbers(3, 2, 0), 2).unwrap();
    let phases: Vec<TiledPhase> = product.steps.iter().map(|step| step.phase).collect();
    let expected = [
        Fetch(0),
        Multiply(0),
        Multiply(1),
        Fetch(2),
        Multiply(2),
        Write,
    ];
    assert_eq!(phases, expected);
}

#[test]
fn shapes_that_do_not_fit_give_nothing() {
    assert!(tiled_product(&numbers(2, 3, 0), &numbers(2, 3, 0), 2).is_none());
    assert!(tiled_product(&numbers(2, 2, 0), &numbers(2, 2, 0), 0).is_none());
    let by_row = Matrix::from_vec(&[1.0_f32; 4], 2, 2, Storage::Row);
    assert!(tiled_product(&by_row, &by_row, 2).is_none());
}
