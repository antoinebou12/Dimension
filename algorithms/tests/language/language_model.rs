use algorithms::language::adam::{AdamW, limit_length};
use algorithms::language::language_model::*;
use algorithms::more_statistic::Pcg32;

const SMALL: Shape = Shape {
    vocabulary: 7,
    context: 6,
    width: 12,
    heads: 3,
    blocks: 2,
};

fn tokens(random: &mut Pcg32, count: usize) -> Vec<u32> {
    (0..count).map(|_| random.below(7)).collect()
}

#[test]
fn the_gradient_is_the_slope_of_the_loss() {
    let mut random = Pcg32::new(1);
    let model = LanguageModel::new(SMALL, 3);
    let text = tokens(&mut random, SMALL.context + 1);
    let mut trainer = Trainer::new(&model);
    trainer.read(&model, &text);
    let gradient = trainer.gradient().to_vec();
    assert_eq!(gradient.len(), SMALL.weights());

    // Walks a little forward and backward in some direction and compares the losses.
    let mut slope = |direction: &[f32]| {
        let step = 4e-3;
        let mut loss = |step: f32| {
            let mut moved = model.clone();
            for (w, d) in moved.weights_mut().iter_mut().zip(direction) {
                *w += step * d;
            }
            f64::from(trainer.read(&moved, &text))
        };
        (loss(step) - loss(-step)) / (2.0 * f64::from(step))
    };
    let along =
        |a: &[f32], b: &[f32]| -> f64 { a.iter().zip(b).map(|(x, y)| f64::from(x * y)).sum() };

    // Each matrix alone, because one with small slopes would not be noticed among the others. The
    // direction is partly random, so that every weight counts, and partly the gradient itself.
    let (v, w) = (SMALL.vocabulary, SMALL.width);
    let block = [w * w, w * w, w * w, w * w, 4 * w * w, 4 * w * w];
    let sizes = [vec![v * w], block.to_vec(), block.to_vec(), vec![w * v]].concat();
    assert_eq!(sizes.iter().sum::<usize>(), gradient.len());
    let mut start = 0;
    for (matrix, size) in sizes.into_iter().enumerate() {
        let part = start..start + size;
        start += size;
        let length = along(&gradient[part.clone()], &gradient[part.clone()]).sqrt();
        assert!(length > 1e-4, "matrix {matrix} learns nothing");
        for _ in 0..4 {
            let mut direction = vec![0.0; gradient.len()];
            for i in part.clone() {
                let noise = 4.0 * (random.unit_f32() - 0.5) / (size as f32).sqrt();
                direction[i] = noise + gradient[i] / length as f32;
            }
            let (found, expected) = (slope(&direction), along(&gradient, &direction));
            assert!(
                (found - expected).abs() < 0.01 * length + 2e-4,
                "matrix {matrix}: {found} and {expected}"
            );
        }
    }
}

#[test]
fn a_memory_gives_the_same_scores_as_reading_everything_again() {
    let mut random = Pcg32::new(5);
    let model = LanguageModel::new(SMALL, 4);
    let text = tokens(&mut random, SMALL.context);
    let mut once = Memory::new(SMALL);
    let all = model.read(&text, &mut once).to_vec();

    // One by one, and in pieces of different length.
    for pieces in [vec![1; 6], vec![3, 2, 1], vec![5, 1]] {
        let mut memory = Memory::new(SMALL);
        let mut found = Vec::new();
        let mut rest = &text[..];
        for piece in pieces {
            let (now, later) = rest.split_at(piece);
            found.extend_from_slice(model.read(now, &mut memory));
            rest = later;
        }
        assert_eq!(memory.seen(), text.len());
        for (a, b) in found.iter().zip(&all) {
            assert!((a - b).abs() < 1e-5, "{a} and {b}");
        }
    }
    let shares = once.attention(1, 2, 3);
    assert_eq!(shares.len(), 4);
    assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
}

/// When the memory is full, each token must look around before the next one of the same call pushes
/// out another old token.
#[test]
fn long_texts_can_be_read_in_pieces_of_any_length() {
    let mut random = Pcg32::new(11);
    let model = LanguageModel::new(SMALL, 3);
    let text = tokens(&mut random, 10 * SMALL.context);
    let mut memory = Memory::new(SMALL);
    let mut one_by_one = Vec::new();
    for &token in &text {
        one_by_one.extend_from_slice(model.read(&[token], &mut memory));
    }
    for _ in 0..20 {
        memory.clear();
        let mut found = Vec::new();
        let mut rest = &text[..];
        while !rest.is_empty() {
            let count = 1 + random.below(SMALL.context as u32) as usize;
            let (now, later) = rest.split_at(count.min(rest.len()));
            found.extend_from_slice(model.read(now, &mut memory));
            rest = later;
        }
        assert_eq!(found.len(), one_by_one.len());
        for (i, (a, b)) in found.iter().zip(&one_by_one).enumerate() {
            let token = i / SMALL.vocabulary;
            assert!((a - b).abs() < 1e-5, "after token {token}: {a} and {b}");
        }
    }
}

#[test]
fn a_full_memory_slides_along_the_text() {
    // With one block, a score depends on the last `context` tokens only. The positions are much
    // larger here, but only distances matter.
    let shape = Shape { blocks: 1, ..SMALL };
    let model = LanguageModel::new(shape, 6);
    let text = tokens(&mut Pcg32::new(7), 40);
    let mut sliding = Memory::new(shape);
    let mut scores = Vec::new();
    for &token in &text {
        scores = model.read(&[token], &mut sliding).to_vec();
    }
    let mut fresh = Memory::new(shape);
    let last = model.read(&text[40 - shape.context..], &mut fresh);
    let last = &last[last.len() - shape.vocabulary..];
    for (a, b) in scores.iter().zip(last) {
        assert!((a - b).abs() < 1e-4, "{a} and {b}");
    }
    assert_eq!(sliding.attention(0, 0, 0).len(), shape.context);
}

#[test]
fn a_new_model_guesses_and_training_beats_counting() {
    // After 0 comes 1 or 2, depending on the token before the 0. Counting pairs cannot know that.
    let mut random = Pcg32::new(8);
    let mut text = vec![1, 0];
    for _ in 0..300 {
        let next = if text[text.len() - 2] == 1 { 2 } else { 1 };
        text.extend([next, 0]);
    }
    let shape = Shape {
        vocabulary: 3,
        context: 8,
        width: 16,
        heads: 2,
        blocks: 1,
    };
    let mut model = LanguageModel::new(shape, 9);
    let mut trainer = Trainer::new(&model);
    let first = trainer.read(&model, &text[..9]);
    assert!((first - 3_f32.ln()).abs() < 0.1, "{first}");
    let mut loss = first;
    for _ in 0..150 {
        for _ in 0..2 {
            let start = random.below(500) as usize;
            loss = trainer.read(&model, &text[start..start + 9]);
        }
        trainer.update(&mut model, 0.01);
    }
    assert_eq!(trainer.optimizer().steps(), 150);
    // Every second token is one of two, so counting pairs has a loss of at least ln(2) / 2 = 0.35.
    assert!(loss < 0.2, "{loss}");
}

/// The page trains with a rate of at most 0.005. The limit on the length of the gradient keeps the
/// model alive even at a rate that is far too large.
#[test]
fn a_rate_ten_times_too_large_gives_no_broken_numbers() {
    let mut random = Pcg32::new(6);
    let mut model = LanguageModel::new(SMALL, 5);
    let mut trainer = Trainer::new(&model);
    for _ in 0..2000 {
        let text = tokens(&mut random, 7);
        assert!(trainer.read(&model, &text).is_finite());
        trainer.update(&mut model, 0.05);
    }
    assert!(model.weights().iter().all(|w| w.is_finite()));
}

#[test]
fn weights_fit_into_8_bits() {
    let model = LanguageModel::new(SMALL, 10);
    let bytes = model.to_bytes();
    assert!(bytes.len() < 3 * model.weights().len() / 2);
    let copy = LanguageModel::from_bytes(SMALL, &bytes).unwrap();
    let largest = model.weights().iter().fold(0.0, |m: f32, w| m.max(w.abs()));
    for (a, b) in model.weights().iter().zip(copy.weights()) {
        assert!((a - b).abs() <= largest / 254.0);
    }
    assert!(LanguageModel::from_bytes(SMALL, &bytes[1..]).is_none());
    assert!(LanguageModel::from_bytes(SMALL, &[]).is_none());
}

#[test]
fn adam_takes_the_steps_of_the_paper() {
    let mut optimizer = AdamW::new(2);
    optimizer.decay = 0.1;
    let mut weights = [1.0, -2.0];
    optimizer.update(&mut weights, &[0.5, -4.0], 0.01);
    // The first step has the full length for every gradient, plus 0.01 × 0.1 of the weight.
    assert!((weights[0] - (1.0 - 0.001 - 0.01)).abs() < 1e-6);
    assert!((weights[1] - (-2.0 + 0.002 + 0.01)).abs() < 1e-6);
    optimizer.update(&mut weights, &[-0.5, -4.0], 0.01);
    // By hand: m = 0.9 × 0.05 − 0.05 = −0.005, m̂ = m / 0.19 and v̂ = 0.25.
    let expected = 0.989 * 0.999 + 0.01 * 0.005 / 0.19 / 0.5;
    assert!((weights[0] - expected).abs() < 1e-6, "{}", weights[0]);

    let (gradient, square) = optimizer.averages(0);
    // The correction 1 − 0.999² is a small difference of large numbers, so `f32` loses a few digits.
    assert!((gradient + 0.005 / 0.19).abs() < 1e-6 && (square - 0.5).abs() < 1e-4);

    let mut gradient = [3.0, 4.0];
    assert_eq!(limit_length(&mut gradient, 1.0), 5.0);
    assert!((gradient[0] - 0.6).abs() < 1e-6 && (gradient[1] - 0.8).abs() < 1e-6);
    assert!((limit_length(&mut gradient, 2.0) - 1.0).abs() < 1e-6);
}
