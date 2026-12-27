use algorithms::language::word_vectors::*;
use algorithms::more_statistic::Pcg32;

#[test]
fn neighbors_are_counted_in_a_window() {
    let sentences: [&[u32]; 3] = [&[0, 1, 2], &[2, 0], &[]];
    let one = count_neighbors(&sentences, 3, 1);
    assert_eq!(one, [0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0]);
    // Two places away, 0 and 2 also meet in the first sentence.
    let two = count_neighbors(&sentences, 3, 2);
    assert_eq!(two[2], 2.0);

    // By hand: 6 counts, and each word has a sum of 2, so 1 is more than the expected 2 · 2 / 6.
    let table = positive_mutual_information(&one, 3);
    assert!((table[1] - 1.5_f32.ln()).abs() < 1e-6);
    assert_eq!(table[0], 0.0);
    assert!(
        positive_mutual_information(&[0.0; 4], 2)
            .iter()
            .all(|v| *v == 0.0)
    );
}

/// Words 0 to 3 are always next to 8, and words 4 to 7 next to 9.
fn two_groups(random: &mut Pcg32) -> Vec<[u32; 2]> {
    (0..400)
        .map(|_| {
            let word = random.below(8);
            [word, 8 + word / 4]
        })
        .collect()
}

/// The page lets the reader drag five arrows into the corners and take steps of size 1 without end.
#[test]
fn the_largest_steps_of_the_page_come_to_rest() {
    let corners = [[2.0, 1.65], [-2.0, -1.65], [2.0, -1.65], [0.0, 0.0]];
    for shift in 0..4 {
        let mut center = corners[shift];
        let mut others = [1, 0, 2, 3].map(|i| corners[(i + shift) % 4]);
        let mut loss = 0.0;
        for step in 0..10_000 {
            let mut change = [0.0; 2];
            loss = 0.0;
            for (i, other) in others.iter_mut().enumerate() {
                loss += compare(&center, other, i == 0, 1.0, &mut change);
            }
            center[0] += change[0];
            center[1] += change[1];
            let longest = others.iter().flatten().chain(&center);
            assert!(
                longest.fold(0.0_f32, |m, x| m.max(x.abs())) < 50.0,
                "{step}"
            );
        }
        assert!(loss < 0.1, "start {shift}: {loss}");
    }
}

/// The page starts with a rate of 0.055, reads 12,000 sentences and has no control for the rate.
#[test]
fn the_training_of_the_page_keeps_the_arrows_short() {
    let sentences = two_groups(&mut Pcg32::new(3));
    let mut model = SkipGram::new(&[50, 50, 50, 50, 50, 50, 50, 50, 200, 200], 16, 2);
    for sentence in sentences.iter().cycle().take(12_000) {
        let (loss, _) = model.learn(sentence, 2, 5, 0.055);
        assert!(loss.is_finite());
    }
    assert!(model.vectors().iter().all(|n| n.abs() < 5.0));
}

#[test]
fn words_with_the_same_neighbors_get_the_same_direction() {
    let mut random = Pcg32::new(1);
    let sentences = two_groups(&mut random);
    let mut counts = [0; 10];
    sentences
        .iter()
        .flatten()
        .for_each(|&w| counts[w as usize] += 1);
    let mut model = SkipGram::new(&counts, 6, 2);
    let mut losses = Vec::new();
    for _ in 0..30 {
        let mut sum = 0.0;
        for sentence in &sentences {
            let (loss, pairs) = model.learn(sentence, 2, 3, 0.05);
            assert_eq!(pairs, 2);
            sum += loss;
        }
        losses.push(sum / (2 * sentences.len()) as f32);
    }
    // At the very start, all four guesses are 1/2, which is a loss of 4 · ln(2) = 2.77.
    assert!((2.0..2.77).contains(&losses[0]), "{losses:?}");
    assert!(losses[29] < 0.35 * losses[0], "{losses:?}");
    let vectors = model.vectors();
    for word in 0..8 {
        let close = nearest(vectors, 6, word, 3);
        assert!(
            close.iter().all(|(other, _)| other / 4 == word / 4),
            "{word}: {close:?}"
        );
    }
}

#[test]
fn training_goes_down_the_slope_of_the_loss() {
    // Without random words, one pair moves by rate × (1 − σ(c · n)) × the other arrow.
    let mut model = SkipGram::new(&[1, 1], 4, 3);
    model.learn(&[0, 1], 1, 0, 0.5);
    let (c, n) = (model.vectors().to_vec(), model.neighbor_vectors().to_vec());
    let (loss, pairs) = model.learn(&[0, 1], 1, 0, 0.1);
    assert_eq!(pairs, 2);
    assert!(loss < 2.0 * 2_f32.ln());
    let dot: f32 = (0..4).map(|i| c[i] * n[4 + i]).sum();
    for i in 0..4 {
        let expected = c[i] + 0.1 * (1.0 - sigmoid(dot)) * n[4 + i];
        assert!((model.vectors()[i] - expected).abs() < 1e-6);
    }
}

#[test]
fn the_view_shows_the_widest_directions() {
    // Points that are spread by 5, 2 and 0.1 along three turned directions around (1, 2, 3).
    let mut random = Pcg32::new(4);
    let s = 0.5_f32.sqrt();
    let directions = [[s, s, 0.0], [s, -s, 0.0], [0.0, 0.0, 1.0]];
    let mut points = Vec::new();
    for _ in 0..500 {
        let along = [5.0, 2.0, 0.1].map(|spread| spread * (random.unit_f32() - 0.5));
        for (i, middle) in [1.0, 2.0, 3.0].into_iter().enumerate() {
            let parts = along.iter().zip(&directions).map(|(a, d)| a * d[i]);
            points.push(middle + parts.sum::<f32>());
        }
    }
    let mut axes = [1.0, 0.0, 0.2, 0.0, 1.0, 0.3];
    widest_view(&points, 3, &mut axes, 30);
    assert!(cosine(&axes[..3], &directions[0]).abs() > 0.995);
    assert!(cosine(&axes[3..], &directions[1]).abs() > 0.995);
    let places = project(&points, 3, &axes);
    assert_eq!(places.len(), 1000);
    let mean: f32 = places.iter().step_by(2).sum::<f32>() / 500.0;
    assert!(mean.abs() < 1e-3);
}
