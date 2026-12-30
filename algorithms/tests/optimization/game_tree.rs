use algorithms::optimization::game_tree::{Event, Tree};

/// Values that look random, from 0 to 99.
fn values(count: usize, seed: u32) -> Vec<i32> {
    let mut x = seed;
    (0..count)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 16) as i32 % 100
        })
        .collect()
}

#[test]
fn a_small_tree_by_hand() {
    // The second player answers with the smallest value: 3, 2 and 1. So the first move is best.
    let tree = Tree::new(3, vec![3, 12, 8, 2, 4, 6, 14, 5, 1]).unwrap();
    let found = tree.search(true);
    assert_eq!(found.value, 3);
    // After the 2, the second move can not beat the 3 any more: 4 and 6 are never read.
    assert_eq!(found.read, 7);
    let cuts: Vec<_> = found
        .steps
        .iter()
        .filter(|s| s.event == Event::Cut)
        .collect();
    assert_eq!(cuts.len(), 1);
    assert_eq!((cuts[0].node, cuts[0].alpha, cuts[0].beta), (2, 3, 2));
}

#[test]
fn skipping_never_changes_the_value() {
    for (branching, count) in [(2, 16), (2, 32), (3, 27), (4, 64), (3, 81)] {
        for seed in 0..200 {
            let tree = Tree::new(branching, values(count, seed)).unwrap();
            let (all, some) = (tree.search(false), tree.search(true));
            assert_eq!(all.value, some.value);
            assert_eq!(all.read, count);
            assert!(some.read <= count && some.read >= tree.fewest_reads());
        }
    }
}

#[test]
fn with_the_best_move_first_the_search_reads_as_little_as_possible() {
    // All values are different.
    let tree = Tree::new(3, (0..81).map(|i| i * 37 % 81).collect()).unwrap();
    let [best, worst] = [true, false].map(|first| tree.sorted(first));
    assert_eq!(tree.fewest_reads(), 9 + 9 - 1);
    assert_eq!(best.search(true).read, tree.fewest_reads());
    assert!(worst.search(true).read > best.search(true).read);
    for other in [best, worst] {
        assert_eq!(other.search(true).value, tree.search(true).value);
        let [mut a, mut b] = [&other, &tree].map(|t| t.leaves().to_vec());
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
    }
}

#[test]
fn wrong_numbers_of_values_are_errors() {
    assert!(Tree::new(1, vec![1]).is_err());
    assert!(Tree::new(2, vec![1]).is_err());
    assert!(Tree::new(2, vec![1, 2, 3]).is_err());
    assert!(Tree::new(3, Vec::new()).is_err());
}
