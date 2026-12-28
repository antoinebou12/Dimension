use algorithms::linear::solve_in_place;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::markov::*;
use std::collections::{BTreeMap, BTreeSet};

fn random_chain(states: usize, random: &mut Pcg32) -> MarkovChain {
    let mut chances: Vec<f64> = (0..states * states).map(|_| random.unit()).collect();
    for row in chances.chunks_exact_mut(states) {
        let sum: f64 = row.iter().sum();
        row.iter_mut().for_each(|chance| *chance /= sum);
    }
    MarkovChain::new(states, chances).unwrap()
}

#[test]
fn chances_settle_at_the_solution_of_the_equations() {
    let mut random = Pcg32::new(1);
    for states in 1..=8 {
        let chain = random_chain(states, &mut random);
        // shares · chances = shares, and the last equation says that the sum is 1.
        let mut a = vec![0.0; states * states];
        let mut exact = vec![0.0; states];
        for from in 0..states {
            for to in 0..states {
                a[to * states + from] = chain.row(from)[to] - f64::from(u8::from(from == to));
            }
        }
        a[(states - 1) * states..].fill(1.0);
        exact[states - 1] = 1.0;
        solve_in_place(&mut a, &mut exact).unwrap();
        for start in 0..states {
            let mut first = vec![0.0; states];
            first[start] = 1.0;
            let (shares, _) = chain.settle(&first, 1e-13, 10_000).unwrap();
            let same = |(a, b): (&f64, &f64)| (a - b).abs() < 1e-11;
            assert!(shares.iter().zip(&exact).all(same));
        }
        assert!(chain.mixes());
    }
}

#[test]
fn a_long_walk_spends_its_time_like_the_shares() {
    let mut random = Pcg32::new(2);
    let chain = random_chain(4, &mut random);
    let (shares, _) = chain.settle(&[1.0, 0.0, 0.0, 0.0], 1e-12, 1000).unwrap();
    let mut counts = [0; 4];
    let mut state = 3;
    for _ in 0..100_000 {
        state = chain.jump(state, &mut random);
        counts[state] += 1;
    }
    for (count, share) in counts.into_iter().zip(shares) {
        assert!((f64::from(count) / 100_000.0 - share).abs() < 0.01);
    }
}

#[test]
fn a_circle_never_settles_and_parts_remember_the_start() {
    let circle = MarkovChain::new(3, vec![0., 1., 0., 0., 0., 1., 1., 0., 0.]).unwrap();
    assert!(!circle.mixes());
    assert_eq!(circle.settle(&[1.0, 0.0, 0.0], 1e-6, 1000), None);
    // One state that sometimes stays is enough to break the rhythm.
    let almost = MarkovChain::new(3, vec![0.1, 0.9, 0., 0., 0., 1., 1., 0., 0.]).unwrap();
    assert!(almost.mixes());

    let parts = MarkovChain::new(3, vec![0.5, 0.5, 0., 0.5, 0.5, 0., 0., 0., 1.]).unwrap();
    assert!(!parts.mixes());
    let from = |start: [f64; 3]| parts.settle(&start, 1e-12, 1000).unwrap().0;
    assert_eq!(from([1.0, 0.0, 0.0]), [0.5, 0.5, 0.0]);
    assert_eq!(from([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]);
}

#[test]
fn only_a_table_of_chances_is_a_chain() {
    let shape = |states, entries| Err(MarkovError::Shape { states, entries });
    assert_eq!(MarkovChain::new(0, vec![]), shape(0, 0));
    assert_eq!(MarkovChain::new(2, vec![1.0; 3]), shape(2, 3));
    let second = |a, b| MarkovChain::new(2, vec![1.0, 0.0, a, b]);
    assert_eq!(second(0.5, 0.6), Err(MarkovError::Row(1)));
    assert_eq!(second(1.5, -0.5), Err(MarkovError::Row(1)));
    assert_eq!(second(f64::NAN, 1.0), Err(MarkovError::Row(1)));
}

const TEXT: &str = "the cat sat on the mat, and the rat sat on the cat. ";

#[test]
fn followers_are_counted_like_by_hand() {
    let letters: Vec<char> = TEXT.chars().collect();
    let at = |i: usize| letters[i % letters.len()];
    for order in 0..=4 {
        let model = TextModel::learn(TEXT, order).unwrap();
        let state_at = |start: usize| -> Vec<char> { (start..start + order).map(at).collect() };
        let mut states = BTreeSet::new();
        for start in 0..letters.len() {
            let state = state_at(start);
            let mut counts = BTreeMap::new();
            for other in (0..letters.len()).filter(|&other| state_at(other) == state) {
                *counts.entry(at(other + order)).or_insert(0) += 1;
            }
            let wanted: Vec<_> = counts.into_iter().collect();
            assert_eq!(model.followers(&state), wanted);
            states.insert(state);
        }
        assert_eq!(model.states(), states.len());
    }
}

#[test]
fn new_text_only_has_letter_groups_of_the_old_one() {
    let twice = TEXT.repeat(2);
    let mut random = Pcg32::new(4);
    for order in 1..=4 {
        let model = TextModel::learn(TEXT, order).unwrap();
        let text: Vec<char> = model.write(500, &mut random).chars().collect();
        assert_eq!(text.len(), 500);
        for group in text.windows(order + 1) {
            assert!(twice.contains(&group.iter().collect::<String>()));
        }
    }
}

#[test]
fn short_and_strange_texts_are_fine() {
    assert_eq!(TextModel::learn("", 1), None);
    assert_eq!(TextModel::learn("ab", 3), None);
    let mut random = Pcg32::new(5);
    let one = TextModel::learn("é", 1).unwrap();
    assert_eq!(one.write(3, &mut random), "ééé");
    let two = TextModel::learn("ab", 2).unwrap();
    assert_eq!(two.write(1, &mut random).chars().count(), 1);
    assert_eq!(two.next(&['x', 'y'], &mut random), None);
    assert!(two.followers(&['a']).is_empty());
}
