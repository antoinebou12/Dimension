use algorithms::more_statistic::Pcg32;
use algorithms::structures::search_tree::SearchTree;
use std::collections::BTreeMap;
use std::ops::Bound;

/// Walks through the tree, checks the rules, and returns the height below a node and the largest
/// index of a node.
fn check(tree: &SearchTree<u32, u32>, node: Option<u32>, keys: &mut Vec<u32>) -> (u32, u32) {
    let Some(node) = node else { return (0, 0) };
    let [left, right] = tree.children(node);
    let (left, a) = check(tree, left, keys);
    keys.push(*tree.key(node));
    let (right, b) = check(tree, right, keys);
    assert!(left.abs_diff(right) <= 1, "node {node}: {left} and {right}");
    (1 + left.max(right), node.max(a).max(b))
}

#[test]
fn it_behaves_like_the_map_of_the_standard_library() {
    let mut random = Pcg32::new(1);
    let mut tree = SearchTree::new();
    let mut map = BTreeMap::new();
    let mut most = 0;
    for step in 0..4000 {
        // Grows for a while, then shrinks, and so on.
        let grow = if step / 500 % 2 == 0 { 7 } else { 3 };
        let key = random.below(300);
        if random.below(10) < grow {
            assert_eq!(tree.insert(key, step), map.insert(key, step));
        } else {
            assert_eq!(tree.remove(&key), map.remove(&key));
        }
        most = most.max(map.len());

        let mut keys = Vec::new();
        let (height, last) = check(&tree, tree.root(), &mut keys);
        assert!(keys.iter().eq(map.keys()));
        assert_eq!((tree.height(), tree.len()), (height, map.len()));
        // Places of removed keys are used again.
        assert!((last as usize) < most.max(1));

        let probe = random.below(300);
        assert_eq!(tree.get(&probe), map.get(&probe));
        let (from, to) = (random.below(300), random.below(300));
        let range = from.min(to)..=from.max(to);
        assert!(tree.range(range.clone()).eq(map.range(range)));
    }
    let open = (Bound::Excluded(50), Bound::Excluded(200));
    assert!(tree.range(open).eq(map.range(open)));
    assert!(tree.range(..).eq(map.range(..)));
}

#[test]
fn sorted_keys_give_a_perfect_tree_or_a_line() {
    let mut tree = SearchTree::new();
    let mut line = SearchTree::unbalanced();
    for key in 1..=1023 {
        tree.insert(key, ());
        line.insert(key, ());
    }
    assert_eq!((tree.height(), line.height()), (10, 1023));
    assert_eq!(tree.visited(&1023).count(), 10);
    assert_eq!(line.visited(&1023).count(), 1023);
    for key in (1..=1023).step_by(2) {
        assert_eq!(line.remove(&key), Some(()));
        assert_eq!(line.get(&key), None);
    }
    assert!(
        line.range(..)
            .map(|(key, ())| *key)
            .eq((2..=1022).step_by(2))
    );
}

/// Keys of the nodes that went down while a key was inserted after others.
fn rotations(keys: [u32; 3]) -> Vec<u32> {
    let mut tree = SearchTree::new();
    let mut seen = Vec::new();
    for key in keys {
        tree.insert_watched(key, (), &mut |tree, node| {
            // Before the rotation, the tree is complete, but out of balance.
            assert_eq!(tree.range(..).count(), 3);
            seen.push(*tree.key(node));
        });
    }
    let root = tree.root().unwrap();
    assert_eq!((*tree.key(root), tree.height()), (2, 2));
    seen
}

#[test]
fn a_line_needs_one_rotation_and_a_corner_two() {
    assert_eq!(rotations([1, 2, 3]), [1]);
    assert_eq!(rotations([3, 2, 1]), [3]);
    assert_eq!(rotations([1, 3, 2]), [3, 1]);
    assert_eq!(rotations([3, 1, 2]), [1, 3]);
}
