use algorithms::language::tokenizer::*;
use algorithms::more_statistic::Pcg32;

/// Joins one pair everywhere, from left to right.
fn join(tokens: &[u32], pair: Pair, token: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i..].starts_with(&[pair.0, pair.1]) {
            out.push(token);
            i += 2;
        } else {
            out.push(tokens[i]);
            i += 1;
        }
    }
    out
}

/// Random bytes in which some pairs are much more frequent than others.
fn random_text(random: &mut Pcg32, length: u32, letters: u32) -> Vec<u8> {
    let mut byte = || b'a' + (random.below(letters) * random.below(letters) / letters) as u8;
    (0..length).map(|_| byte()).collect()
}

#[test]
fn the_known_example_gives_the_known_steps() {
    // From the article "Byte-pair encoding" of Wikipedia: ZabdZabac, ZYdZYac, XdXac.
    let mut training = Training::new(b"aaabdaaabac");
    let [a, b, c, d] = b"abcd".map(u32::from);
    let (z, y, x) = (256, 257, 258);
    assert_eq!(
        training.step().map(|m| (m.pair, m.token)),
        Some(((a, a), z))
    );
    assert_eq!(training.tokens(), [z, a, b, d, z, a, b, a, c]);
    assert_eq!(
        training.step().map(|m| (m.pair, m.token)),
        Some(((a, b), y))
    );
    assert_eq!(
        training.step().map(|m| (m.pair, m.token)),
        Some(((z, y), x))
    );
    assert_eq!(training.tokens(), [x, d, x, a, c]);
    // Now no pair is there twice.
    assert_eq!(training.step(), None);
    let tokenizer = training.tokenizer();
    assert_eq!(tokenizer.piece(x), Some(&b"aaab"[..]));
    assert_eq!(tokenizer.encode(b"aaabdaaabac"), [x, d, x, a, c]);
}

#[test]
fn training_and_encoding_match_the_simple_version() {
    let mut random = Pcg32::new(1);
    for letters in [1, 2, 3, 6, 20] {
        let text = random_text(&mut random, 400, letters);
        let mut training = Training::new(&text);
        let mut slow: Vec<u32> = text.iter().map(|&b| b.into()).collect();
        let mut merges = Vec::new();
        while let Some(merge) = training.step() {
            // The pair was the most frequent one, counted from scratch.
            let count = |pair: Pair| slow.windows(2).filter(|w| (w[0], w[1]) == pair).count();
            assert_eq!(count(merge.pair), merge.count as usize);
            assert!(
                slow.windows(2)
                    .all(|w| count((w[0], w[1])) <= merge.count as usize)
            );
            slow = join(&slow, merge.pair, merge.token);
            assert_eq!(slow, training.tokens());
            merges.push(merge);
        }
        // The counts are still right at the end.
        assert!(
            training
                .best_pairs(usize::MAX)
                .iter()
                .all(|(_, count)| *count == 1)
        );
        let pairs = training.best_pairs(usize::MAX).len();
        assert_eq!(pairs, slow.len().saturating_sub(1));

        // Another text, with the merges in the order of the training.
        let tokenizer = training.tokenizer();
        for length in [0, 1, 2, 3, 50, 300] {
            let text = random_text(&mut random, length, letters + 1);
            let start = text.iter().map(|&b| b.into()).collect();
            let expected = merges
                .iter()
                .fold(start, |t: Vec<u32>, m| join(&t, m.pair, m.token));
            assert_eq!(tokenizer.encode(&text), expected);
        }
    }
}

#[test]
fn any_bytes_come_back() {
    let story = "the cat and the dog and the bird, der Bär, 猫と犬, 🐈‍⬛".repeat(3);
    let tokenizer = Tokenizer::train(story.as_bytes(), 300);
    assert_eq!(tokenizer.vocabulary(), 300);
    let mut random = Pcg32::new(2);
    for length in [0, 1, 2, 100, 5000] {
        let bytes: Vec<u8> = (0..length).map(|_| random.next_u32() as u8).collect();
        assert_eq!(tokenizer.decode(&tokenizer.encode(&bytes)), Ok(bytes));
    }
    let tokens = tokenizer.encode(story.as_bytes());
    assert!(tokens.len() < story.len() / 2);
    assert_eq!(tokenizer.decode(&tokens), Ok(story.into_bytes()));
    assert_eq!(tokenizer.decode(&[65, 300]), Err(UnknownToken(300)));
    assert_eq!(UnknownToken(300).to_string(), "there is no token 300");
}

#[test]
fn the_smallest_texts_work() {
    for text in ["", "a", "ab"] {
        let tokenizer = Tokenizer::train(text.as_bytes(), 1000);
        assert_eq!(tokenizer.vocabulary(), 256);
        assert_eq!(tokenizer.encode(text.as_bytes()).len(), text.len());
    }
}
