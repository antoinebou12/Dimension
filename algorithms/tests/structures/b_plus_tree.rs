use algorithms::more_statistic::Pcg32;
use algorithms::structures::b_plus_tree::BPlusTree;
use std::collections::BTreeMap;
use std::ops::Range;

/// Walks through all pages and checks the rules. Returns the leaves from left to right.
fn check(tree: &BPlusTree) -> Vec<u32> {
    fn walk(
        tree: &BPlusTree,
        number: u32,
        depth: usize,
        limits: Range<u64>,
        leaves: &mut Vec<u32>,
    ) -> usize {
        let page = tree.page(number);
        let keys: Vec<_> = (0..page.len()).map(|i| u64::from(page.key(i))).collect();
        assert!(keys.is_sorted_by(|a, b| a < b));
        assert!(keys.iter().all(|key| limits.contains(key)));
        assert!(page.len() <= tree.capacity());
        if number != tree.root() {
            assert!(page.len() >= tree.capacity() / 2, "page {number}");
        }
        if page.is_leaf() {
            assert_eq!(depth, tree.height());
            leaves.push(number);
            return 1;
        }
        let mut pages = 1;
        for (i, child) in page.children().enumerate() {
            let from = if i == 0 { limits.start } else { keys[i - 1] };
            let to = keys.get(i).copied().unwrap_or(limits.end);
            pages += walk(tree, child, depth + 1, from..to, leaves);
        }
        pages
    }
    let mut leaves = Vec::new();
    let pages = walk(tree, tree.root(), 1, 0..1 << 32, &mut leaves);
    assert_eq!(pages, tree.pages());
    for (i, &leaf) in leaves.iter().enumerate() {
        assert_eq!(tree.page(leaf).next_leaf(), leaves.get(i + 1).copied());
    }
    leaves
}

#[test]
fn it_behaves_like_the_map_of_the_standard_library() {
    let mut random = Pcg32::new(1);
    for keys_per_page in 3..=6 {
        let mut tree = BPlusTree::new(8 + 8 * (keys_per_page + 1));
        assert_eq!(tree.capacity(), keys_per_page);
        let mut map = BTreeMap::new();
        for step in 0..3000 {
            // Grows for a while, then shrinks, and so on.
            let grow = if step / 500 % 2 == 0 { 8 } else { 2 };
            let key = random.below(200);
            if random.below(10) < grow {
                assert_eq!(tree.insert(key, step), map.insert(key, step));
            } else {
                assert_eq!(tree.remove(key), map.remove(&key));
            }
            check(&tree);
            assert_eq!(tree.len(), map.len());
            let probe = random.below(200);
            assert_eq!(tree.get(probe), map.get(&probe).copied());
            assert_eq!(tree.path(probe).len(), tree.height());
            let (a, b) = (random.below(200), random.below(200));
            let range = a.min(b)..=a.max(b);
            let expected = map.range(range.clone()).map(|(key, value)| (*key, *value));
            assert!(tree.range(range).eq(expected));
        }
        while let Some((key, value)) = map.pop_first() {
            assert_eq!(tree.remove(key), Some(value));
        }
        check(&tree);
        assert_eq!((tree.len(), tree.pages(), tree.height()), (0, 1, 1));
    }
}

#[test]
fn a_large_tree_has_few_levels() {
    let mut tree = BPlusTree::new(4096);
    let mut keys: Vec<u32> = (0..100_000).map(|i| i * 42_000).collect();
    Pcg32::new(2).shuffle(&mut keys);
    for &key in &keys {
        assert_eq!(tree.insert(key, !key), None);
    }
    let leaves = check(&tree);
    assert_eq!(tree.height(), 2);
    assert!(keys.iter().all(|&key| tree.get(key) == Some(!key)));
    assert_eq!(tree.get(1), None);
    assert_eq!(tree.range(0..=u32::MAX).count(), keys.len());
    // Pages are half full at least, and with random keys usually more than two thirds.
    assert!(leaves.len() < keys.len() * 3 / 2 / tree.capacity());
}

#[test]
fn a_page_has_the_layout_of_the_documentation() {
    let mut tree = BPlusTree::new(40);
    tree.insert(0x0102_0304, 0xaabb_ccdd);
    tree.insert(5, u32::MAX);
    let expected = [
        &[0, 0, 2, 0][..],         // A leaf with two keys,
        &[0xff; 4],                // and no leaf after it.
        &[5, 0, 0, 0, 4, 3, 2, 1], // The sorted keys,
        &[0; 8],                   // and room for two more.
        &[0xff, 0xff, 0xff, 0xff], // The values
        &[0xdd, 0xcc, 0xbb, 0xaa], // in the same order.
        &[0; 8],
    ];
    assert_eq!(tree.page(tree.root()).bytes(), expected.concat());
}

#[test]
#[should_panic(expected = "no pages of 39 bytes")]
fn a_page_needs_room_for_three_keys() {
    let _ = BPlusTree::new(39);
}
