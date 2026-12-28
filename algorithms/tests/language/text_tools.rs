//! Edit distance, n-grams and naive Bayes.

use algorithms::language::bayes::NaiveBayes;
use algorithms::language::edit_distance::{Edit, distance, edits, suggestions, table};
use algorithms::language::ngrams::{PairModel, count_ngrams};
use algorithms::more_statistic::Pcg32;

/// The definition: tries all three edits at every letter.
fn slow_distance(a: &[u32], b: &[u32]) -> usize {
    match (a, b) {
        ([], rest) | (rest, []) => rest.len(),
        ([x, a @ ..], [y, b @ ..]) if x == y => slow_distance(a, b),
        ([_, a_rest @ ..], [_, b_rest @ ..]) => {
            let ways = [(a_rest, b_rest), (a_rest, b), (a, b_rest)];
            1 + ways
                .map(|(a, b)| slow_distance(a, b))
                .into_iter()
                .min()
                .unwrap()
        }
    }
}

#[test]
fn distances_match_the_definition() {
    let mut random = Pcg32::new(1);
    for _ in 0..300 {
        let mut word = || -> Vec<u32> {
            let length = random.below(7);
            (0..length).map(|_| random.below(3)).collect()
        };
        let (a, b) = (word(), word());
        let expected = slow_distance(&a, &b);
        assert_eq!(distance(&a, &b), expected);
        assert_eq!(distance(&b, &a), expected);
        assert_eq!(table(&a, &b).last(), Some(&expected));

        // The edits really turn one word into the other, and their number is the distance.
        let way = edits(&a, &b);
        assert_eq!(way.iter().filter(|e| **e != Edit::Keep).count(), expected);
        let (mut from, mut to) = (a.iter(), b.iter());
        let mut built: Vec<&u32> = Vec::new();
        for edit in way {
            match edit {
                Edit::Keep => {
                    to.next();
                    built.extend(from.next());
                }
                Edit::Delete => _ = from.next(),
                Edit::Insert => built.extend(to.next()),
                Edit::Replace => {
                    from.next();
                    built.extend(to.next());
                }
            }
        }
        assert_eq!(built, b.iter().collect::<Vec<_>>());
        assert_eq!(from.next(), None);
    }
}

#[test]
fn suggestions_are_close_words_in_the_order_of_the_list() {
    let list = ["the", "they", "then", "hat", "über"];
    assert_eq!(suggestions("teh", &list, 2, 2), [("the", 2), ("they", 2)]);
    assert_eq!(suggestions("uber", &list, 1, 9), [("über", 1)]);
    assert!(suggestions("elephant", &list, 2, 9).is_empty());
    assert_eq!(suggestions("", &["a", "bb"], 1, 9), [("a", 1)]);
}

#[test]
fn ngrams_are_counted_like_by_hand() {
    let text = b"banana";
    let expected = [(&b"an"[..], 2), (&b"na"[..], 2), (&b"ba"[..], 1)];
    assert_eq!(count_ngrams(text, 2), expected);
    assert_eq!(count_ngrams(text, 6), [(&text[..], 1)]);
    assert!(count_ngrams(text, 7).is_empty() && count_ngrams(text, 0).is_empty());

    // Every row of probabilities adds up to 1, and the loss of a new pair is ln(vocabulary).
    let model = PairModel::new(&[0, 1, 2, 0, 1, 1], 4);
    for token in 0..4 {
        let sum: f64 = (0..4).map(|next| model.probability(token, next)).sum();
        assert!((sum - 1.0).abs() < 1e-12);
    }
    assert!((model.loss(&[3, 0]) - 4_f64.ln()).abs() < 1e-12);
    // After 0 came 1 twice, so its probability is (2 + 1) / (2 + 4).
    assert!((model.loss(&[0, 1]) - 2_f64.ln()).abs() < 1e-12);
}

#[test]
fn naive_bayes_gives_the_numbers_of_the_textbook() {
    // The example in Introduction to Information Retrieval, table 13.1: is a text about China?
    let mut classifier = NaiveBayes::new(2);
    for text in [
        "Chinese Beijing Chinese",
        "Chinese Chinese Shanghai",
        "Chinese Macao",
    ] {
        classifier.learn(text, 0);
    }
    classifier.learn("Tokyo Japan Chinese", 1);
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} and {b}");
    assert_eq!(classifier.vocabulary(), 6);
    close(classifier.class_probability(0), 3.0 / 4.0);
    close(classifier.word_probability("chinese", 0), 3.0 / 7.0);
    close(classifier.word_probability("tokyo", 0), 1.0 / 14.0);
    close(classifier.word_probability("chinese", 1), 2.0 / 9.0);
    close(classifier.word_probability("japan", 1), 2.0 / 9.0);

    let text = "Chinese Chinese Chinese Tokyo Japan, unknown";
    let china = 0.75 * (3.0_f64 / 7.0).powi(3) * (1.0_f64 / 14.0).powi(2);
    let other = 0.25 * (2.0_f64 / 9.0).powi(5);
    let chances = classifier.probabilities(text);
    close(chances[0], china / (china + other));
    close(chances[0] + chances[1], 1.0);

    // The pushes and the classes together give the same answer.
    let pushes = classifier.pushes(text, 0, 1);
    assert_eq!(pushes.len(), 5);
    let sum = pushes.iter().map(|(_, push)| push).sum::<f64>() + 3_f64.ln();
    close(sum.exp(), china / other);
}

#[test]
fn naive_bayes_without_examples_does_not_know() {
    let mut classifier = NaiveBayes::new(2);
    assert_eq!(classifier.probabilities("hello"), [0.5, 0.5]);
    classifier.learn("hello", 1);
    assert_eq!(classifier.probabilities("hello"), [0.0, 1.0]);
    assert_eq!(classifier.probabilities(""), [0.0, 1.0]);
}
