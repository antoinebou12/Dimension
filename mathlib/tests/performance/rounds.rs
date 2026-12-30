use mathlib::cpu::rounds::{Round, Work, rounds_f32, rounds_f64};
use mathlib::cpu::{sequential, simd};

fn instructions(rounds: &[Round]) -> usize {
    rounds.iter().map(|round| round.instructions).sum()
}

fn results(rounds: &[Round]) -> Vec<f32> {
    let of = |round: &Round| round.results[..round.lanes].to_vec();
    rounds.iter().flat_map(of).map(|x| x as f32).collect()
}

/// The pictures show these rounds, so they have to end where the real loops end, to the last bit.
#[test]
fn rounds_give_the_same_numbers_as_the_loops() {
    let all: Vec<f32> = (0..30).map(|i| (i as f32 * 0.7).sin()).collect();
    for n in 0..=15 {
        let (a, b) = (&all[..n], &all[15..15 + n]);
        let mut out = vec![0.0; n];
        for lanes in [false, true] {
            simd::add_f32(a, b, &mut out);
            assert_eq!(results(&rounds_f32(Work::Add, a, b, lanes)), out);
            simd::scalar_mul_f32(1.5, a, &mut out);
            assert_eq!(results(&rounds_f32(Work::Scale(1.5), a, b, lanes)), out);
            let loops = if lanes {
                simd::dot_f32
            } else {
                sequential::dot_f32
            };
            let total = rounds_f32(Work::Dot, a, b, lanes)
                .last()
                .map_or(0.0, |r| r.total);
            assert_eq!(total, f64::from(loops(a, b)), "{n} numbers, lanes: {lanes}");
        }
    }
}

/// Ten numbers are two registers of `f32` and two single numbers. `f64` needs twice the registers.
#[test]
fn ten_numbers_need_known_counts_of_instructions() {
    let (single, double) = ([1.0_f32; 10], [1.0_f64; 10]);
    for (work, alone, f32s, f64s) in [
        (Work::Add, 10, 4, 6),
        (Work::Scale(2.0), 10, 4, 6),
        (Work::Dot, 20, 14, 16),
    ] {
        let count = |lanes| instructions(&rounds_f32(work, &single, &single, lanes));
        assert_eq!([count(false), count(true)], [alone, f32s], "{work:?}");
        assert_eq!(
            instructions(&rounds_f64(work, &double, &double, true)),
            f64s
        );
    }
}
