use algorithms::more_statistic::Pcg32;
use algorithms::structures::sorting::*;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;

type Sort<T> = fn(&mut [T]);

fn comparing<T: Ord + Copy>() -> [(&'static str, Sort<T>); 4] {
    [
        ("insertion", insertion_sort),
        ("heap", heapsort),
        ("merge", |items| merge_sort(items, &mut Vec::new())),
        ("quick", quicksort),
    ]
}

/// Lists of all short lengths and some longer ones, with few and with many different numbers.
fn lists() -> Vec<Vec<u32>> {
    let mut random = Pcg32::new(1);
    let mut lists = vec![vec![u32::MAX, 0, u32::MAX, 1 << 31, 1, 0]];
    for length in (0..40).chain([100, 255, 256, 257, 1000]) {
        for limit in [2, 300, u32::MAX] {
            lists.push((0..length).map(|_| random.below(limit)).collect());
        }
        lists.push((0..length).collect());
        lists.push((0..length).rev().collect());
    }
    lists
}

#[test]
fn all_of_them_sort() {
    let mut buffer = Vec::new();
    for list in lists() {
        let mut expected = list.clone();
        expected.sort_unstable();
        for (name, sort) in comparing() {
            let mut items = list.clone();
            sort(&mut items);
            assert_eq!(items, expected, "{name} of {list:?}");
        }
        let mut items = list.clone();
        radix_sort(&mut items, &mut buffer);
        assert_eq!(items, expected, "radix of {list:?}");
    }
}

/// Only the key counts. The place tells two items with the same key apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Card {
    key: u32,
    place: usize,
}

impl Ord for Card {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

impl PartialOrd for Card {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[test]
fn insertion_and_merge_keep_the_order_of_equal_items() {
    let mut random = Pcg32::new(2);
    let mut card = |place| Card {
        key: random.below(10),
        place,
    };
    let deck: Vec<_> = (0..500).map(&mut card).collect();
    for (name, sort) in comparing() {
        let mut cards = deck.clone();
        sort(&mut cards);
        let stable = cards
            .windows(2)
            .all(|c| (c[0].key, c[0].place) < (c[1].key, c[1].place));
        assert_eq!(stable, ["insertion", "merge"].contains(&name), "{name}");
    }
}

/// Number of comparisons and of writes. Also checks that the steps lead to the sorted list.
fn count(method: Method, list: &[u32]) -> (usize, usize) {
    let (mut compared, mut written) = (0, 0);
    let mut items = list.to_vec();
    let mut replay = list.to_vec();
    sort_watched(method, &mut items, &mut |step| match step {
        Step::Compare(a, b) => {
            assert!(a.max(b) < list.len());
            compared += 1;
        }
        Step::Write(place, item) => {
            replay[place] = item;
            written += 1;
        }
    });
    assert!(items.is_sorted());
    assert_eq!(replay, items, "{method:?}");
    (compared, written)
}

#[test]
fn the_steps_are_as_many_as_the_theory_says() {
    let n = 1024;
    let sorted: Vec<u32> = (0..n).collect();
    let reversed: Vec<u32> = (0..n).rev().collect();
    let mut random = sorted.clone();
    Pcg32::new(3).shuffle(&mut random);
    let n = n as usize;

    assert_eq!(count(Method::Insertion, &sorted), (n - 1, 0));
    assert_eq!(count(Method::Insertion, &reversed).0, n * (n - 1) / 2);
    assert_eq!(count(Method::Merge, &sorted), (n - 1, 0));
    assert_eq!(count(Method::Radix, &random), (0, 2 * n));
    let n_log_n = 10 * n;
    for list in [&sorted, &reversed, &random] {
        // Each merge needs one comparison more than usual, to see whether it can be skipped.
        assert!(count(Method::Merge, list).0 < n_log_n + n);
        assert!(count(Method::Heap, list).0 < 2 * n_log_n);
        assert!(count(Method::Quick, list).0 < 5 * n_log_n / 4);
    }
}

/// Decides the order of the items only when it is asked, always to the disadvantage of quicksort.
/// From McIlroy, *A Killer Adversary for Quicksort*, 1999.
struct Enemy {
    values: RefCell<Vec<u32>>,
    next: Cell<u32>,
    pivot: Cell<usize>,
    comparisons: Cell<usize>,
}

/// An item without a value yet. It is larger than all that have one.
const OPEN: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Trap<'a>(usize, &'a Enemy);

impl Ord for Trap<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        let enemy = self.1;
        let mut values = enemy.values.borrow_mut();
        enemy.comparisons.set(enemy.comparisons.get() + 1);
        if values[self.0] == OPEN && values[other.0] == OPEN {
            let fixed = if self.0 == enemy.pivot.get() {
                self.0
            } else {
                other.0
            };
            values[fixed] = enemy.next.get();
            enemy.next.set(enemy.next.get() + 1);
        }
        if values[self.0] == OPEN {
            enemy.pivot.set(self.0);
        } else if values[other.0] == OPEN {
            enemy.pivot.set(other.0);
        }
        values[self.0].cmp(&values[other.0])
    }
}

impl PartialOrd for Trap<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Trap<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Trap<'_> {}

#[test]
fn no_input_makes_quicksort_slow() {
    let n = 4096;
    let enemy = Enemy {
        values: RefCell::new(vec![OPEN; n]),
        next: Cell::new(0),
        pivot: Cell::new(0),
        comparisons: Cell::new(0),
    };
    let mut items: Vec<_> = (0..n).map(|i| Trap(i, &enemy)).collect();
    quicksort(&mut items);
    let comparisons = enemy.comparisons.get();
    // The best case is about 12 per item.
    assert!(
        comparisons > 20 * n && comparisons < 60 * n,
        "{comparisons}"
    );

    let equal = vec![7; n];
    assert!(count(Method::Quick, &equal).0 < 20 * n);
}
