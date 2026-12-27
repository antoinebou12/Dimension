use algorithms::language::attention::*;
use algorithms::language::sampling::{Sampler, draw};
use algorithms::more_statistic::Pcg32;

fn numbers(random: &mut Pcg32, count: usize) -> Vec<f32> {
    (0..count).map(|_| 2.0 * random.unit_f32() - 1.0).collect()
}

fn assert_close(a: &[f32], b: &[f32], tolerance: f32) {
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert!((x - y).abs() <= tolerance, "number {i}: {x} and {y}");
    }
}

#[test]
fn softmax_handles_huge_and_forbidden_scores() {
    let mut shares = [1000.0, 1001.0, f32::NEG_INFINITY];
    softmax(&mut shares);
    // The same as for 0 and 1: 1 / (1 + e) and e / (1 + e).
    assert_close(&shares, &[0.268_941, 0.731_059, 0.0], 1e-5);
}

/// All numbers on the page about attention go from -9 to 9.
#[test]
fn the_largest_numbers_of_the_page_stay_finite() {
    let words = [9.0; 5 * 4];
    let mut signs = [9.0; 4 * 2];
    signs[..4].fill(-9.0);
    signs[4] = 8.9;
    for matrix in [[9.0; 8], signs] {
        let table = multiply(&words, &matrix, 4);
        for causal in [false, true] {
            let steps = attention(&table, &table, &table, 2, causal);
            assert!(steps.output.iter().all(|n| n.is_finite()));
            for row in steps.weights.as_chunks::<5>().0 {
                assert!((row.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{row:?}");
            }
        }
    }
}

#[test]
fn a_word_never_sees_a_later_one() {
    let mut random = Pcg32::new(1);
    let (words, size) = (6, 4);
    let [q, k, v] = [0; 3].map(|_| numbers(&mut random, words * size));
    let before = attention(&q, &k, &v, size, true);
    for row in before.weights.chunks_exact(words) {
        assert!((row.iter().sum::<f32>() - 1.0).abs() < 1e-6);
    }
    // Change everything about the last two words.
    let (mut k2, mut v2) = (k.clone(), v.clone());
    k2[4 * size..].copy_from_slice(&numbers(&mut random, 2 * size));
    v2[4 * size..].copy_from_slice(&numbers(&mut random, 2 * size));
    let after = attention(&q, &k2, &v2, size, true);
    assert_eq!(before.output[..4 * size], after.output[..4 * size]);
    assert_ne!(before.output[4 * size..], after.output[4 * size..]);
}

#[test]
fn heads_work_on_their_own_part() {
    let mut random = Pcg32::new(2);
    let (words, width) = (5, 8);
    let [q, k, v] = [0; 3].map(|_| numbers(&mut random, words * width));
    let one = multi_head(&q, &k, &v, width, 1, false);
    assert_eq!(one, attention(&q, &k, &v, width, false).output);

    // A change in the values of the second head only changes the second half of the answers.
    let two = multi_head(&q, &k, &v, width, 2, true);
    let mut v2 = v.clone();
    v2.chunks_exact_mut(width).for_each(|row| row[4] += 1.0);
    let other = multi_head(&q, &k, &v2, width, 2, true);
    for (a, b) in two.chunks_exact(width).zip(other.chunks_exact(width)) {
        assert_eq!(a[..4], b[..4]);
        // The shares add up to 1, so all outputs move by the same amount.
        assert!((b[4] - a[4] - 1.0).abs() < 1e-5);
    }
}

#[test]
fn rotary_scores_depend_on_the_distance_only() {
    let mut random = Pcg32::new(3);
    let speeds = rotary_speeds(8);
    assert_close(&speeds, &[1.0, 0.1, 0.01, 0.001], 1e-6);
    let (q, k) = (numbers(&mut random, 8), numbers(&mut random, 8));
    let score = |m: f32, n: f32| {
        let (mut q, mut k) = (q.clone(), k.clone());
        rotate(&mut q, m, &speeds);
        rotate(&mut k, n, &speeds);
        dot(&q, &k)
    };
    for distance in [0.0, 1.0, 7.0] {
        for start in [0.0, 3.0, 40.0, 500.0] {
            let moved = score(start + distance, start);
            assert!((moved - score(distance, 0.0)).abs() < 1e-3);
        }
    }
    assert!((score(0.0, 0.0) - score(7.0, 0.0)).abs() > 0.01);
    let mut back = q.clone();
    rotate(&mut back, 9.0, &speeds);
    rotate(&mut back, -9.0, &speeds);
    assert_close(&back, &q, 1e-6);
}

/// The page allows temperatures from 0 to 2, and top-p from 0.05.
#[test]
fn the_sampler_works_at_every_setting_of_the_page() {
    let scores: Vec<f32> = (0..39).map(|i| (i * 7 % 39) as f32 * 5.0 - 100.0).collect();
    for temperature in [0.0, 0.05, 2.0] {
        for top_k in [0, 1, 20] {
            for top_p in [0.05, 1.0] {
                let sampler = Sampler {
                    temperature,
                    top_k,
                    top_p,
                };
                let probabilities = sampler.probabilities(&scores);
                let sum: f32 = probabilities.iter().sum();
                assert!((sum - 1.0).abs() < 1e-5, "{sampler:?}: {sum}");
                for random in [0.0, 0.5, 1.0] {
                    assert!(probabilities[draw(&probabilities, random)] > 0.0);
                }
            }
        }
    }
}

#[test]
fn the_sampler_drops_unlikely_words() {
    // Probabilities 0.5, 0.25, 0.125 and 0.125.
    let scores = [0.5_f32, 0.25, 0.125, 0.125].map(f32::ln);
    let sampler = Sampler::default();
    let all = sampler.probabilities(&scores);
    assert_close(&all, &[0.5, 0.25, 0.125, 0.125], 1e-6);
    // Two words have 0.75 together, so 0.7 needs both and 0.4 only the first.
    let nucleus = |top_p| Sampler { top_p, ..sampler }.probabilities(&scores);
    assert_close(&nucleus(0.7), &[2.0 / 3.0, 1.0 / 3.0, 0.0, 0.0], 1e-6);
    assert_close(&nucleus(0.4), &[1.0, 0.0, 0.0, 0.0], 0.0);
    assert_close(&nucleus(0.0), &[1.0, 0.0, 0.0, 0.0], 0.0);
    // At temperature 0.5, the probabilities are squared and then scaled to a sum of 1.
    let cold = Sampler {
        temperature: 0.5,
        ..sampler
    };
    let expected = [8.0, 2.0, 0.5, 0.5].map(|p| p / 11.0);
    assert_close(&cold.probabilities(&scores), &expected, 1e-6);
    let generous = Sampler {
        top_k: 100,
        ..sampler
    };
    assert_eq!(generous.probabilities(&scores), all);

    let mut random = Pcg32::new(4);
    let mut counts = [0.0; 4];
    for _ in 0..8000 {
        counts[draw(&all, random.unit_f32())] += 1.0 / 8000.0;
    }
    assert_close(&counts, &all, 0.02);
    assert_eq!(draw(&[0.0, 0.3, 0.0], 0.99), 1);
}
