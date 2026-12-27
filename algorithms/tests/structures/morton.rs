use algorithms::more_statistic::Pcg32;
use algorithms::structures::morton::*;
use std::ops::RangeInclusive;

/// The definition, one bit at a time.
fn zip(coordinates: &[u32], bits: u32) -> u64 {
    let n = coordinates.len() as u32;
    let bit = |i: u32| u64::from((coordinates[(i % n) as usize] >> (i / n)) & 1) << i;
    (0..n * bits).map(bit).sum()
}

#[test]
fn codes_zip_the_bits_and_come_back() {
    let mut random = Pcg32::new(1);
    for _ in 0..1000 {
        let [x, y, z] = [0; 3].map(|_| random.next_u32());
        assert_eq!(encode_2d(x, y), zip(&[x, y], 32));
        assert_eq!(decode_2d(encode_2d(x, y)), (x, y));
        let [a, b, c] = [x, y, z].map(|v| v >> 11);
        assert_eq!(encode_3d(a, b, c), zip(&[a, b, c], 21));
        assert_eq!(decode_3d(encode_3d(a, b, c)), (a, b, c));
    }
}

#[test]
fn ranges_cover_exactly_the_rectangle() {
    let mut random = Pcg32::new(2);
    for _ in 0..200 {
        let mut side = || {
            let (a, b) = (random.below(16), random.below(16));
            (a.min(b), a.max(b))
        };
        let ((x0, x1), (y0, y1)) = (side(), side());
        let ranges = covering_ranges((x0, y0), (x1, y1));
        for code in 0..256 {
            let (x, y) = decode_2d(code);
            let inside = (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
            let covered = ranges.iter().any(|r| r.contains(&code));
            assert_eq!(inside, covered, "({x}, {y})");
        }
        // Sorted, and with a gap between any two. Otherwise they would be one stretch.
        assert!(ranges.windows(2).all(|r| r[0].end() + 1 < *r[1].start()));
    }
}

#[test]
fn ranges_handle_the_edges_of_the_numbers() {
    let all = u32::MAX;
    let one = |from, to| [RangeInclusive::new(from, to)];
    assert_eq!(covering_ranges((0, 0), (all, all)), one(0, u64::MAX));
    assert_eq!(covering_ranges((0, 0), (0, 0)), one(0, 0));
    let corner = covering_ranges((all, all), (all, all));
    assert_eq!(corner, one(u64::MAX, u64::MAX));
    assert!(covering_ranges((3, 0), (2, 5)).is_empty());
}

#[test]
fn the_hilbert_curve_visits_every_cell_without_a_jump() {
    for bits in 1..=5 {
        let cells: Vec<_> = (0..1 << (2 * bits))
            .map(|i| hilbert_decode(i, bits))
            .collect();
        for (i, &(x, y)) in cells.iter().enumerate() {
            assert_eq!(hilbert_encode(x, y, bits), i as u64);
        }
        for pair in cells.windows(2) {
            let steps = pair[0].0.abs_diff(pair[1].0) + pair[0].1.abs_diff(pair[1].1);
            assert_eq!(steps, 1, "{pair:?}");
        }
    }
    let far = (u32::MAX, 12_345);
    assert_eq!(hilbert_decode(hilbert_encode(far.0, far.1, 32), 32), far);
}
