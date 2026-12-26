//! Five ways to sort a list.
//!
//! Insertion sort is best for a few items, but its work grows with the square of their number.
//! Heapsort, merge sort and quicksort divide the work into halves, so n items need about n · log₂ n
//! comparisons. Radix sort does not compare at all: it puts numbers on piles by their digits,
//! which costs the same for every number.
//!
//! | Function | Steps for n items | Extra memory | Equal items keep their order |
//! |---|---|---|---|
//! | [`insertion_sort`] | n², or n if already sorted | none | yes |
//! | [`heapsort`] | n · log n | none | no |
//! | [`merge_sort`] | n · log n | half of the items | yes |
//! | [`quicksort`] | n · log n | a short stack | no |
//! | [`radix_sort`] | 4 · n | all items | yes |

/// Quicksort gives parts up to this length to insertion sort, which is faster there.
const SMALL: usize = 16;
/// The same for merge sort, where dividing further costs less.
const TINY: usize = 4;

/// Sorts by putting each item into the sorted part in front of it.
///
/// The way that people sort cards in their hand. It is the fastest one for up to about 16 items,
/// and for lists that are almost sorted.
///
/// # Examples
///
/// ```
/// use algorithms::structures::sorting::insertion_sort;
///
/// let mut cards = [7, 3, 9, 1];
/// insertion_sort(&mut cards);
/// assert_eq!(cards, [1, 3, 7, 9]);
/// ```
pub fn insertion_sort<T: Ord + Copy>(items: &mut [T]) {
    insertion(items, 0, &mut |_| {});
}

/// Sorts with a heap: a tree in which no item is larger than the one above it.
///
/// The largest item is always on top. Take it away, repair the heap, and repeat. It never needs
/// extra memory and never gets slow, but it jumps around in memory. Williams, 1964.
pub fn heapsort<T: Ord + Copy>(items: &mut [T]) {
    heap(items, 0, &mut |_| {});
}

/// Sorts both halves, and then merges them into one.
///
/// The buffer holds one half during a merge. Pass the same one again to save the allocation.
pub fn merge_sort<T: Ord + Copy>(items: &mut [T], buffer: &mut Vec<T>) {
    merge(items, 0, buffer, &mut |_| {});
}

/// Splits the items into smaller and larger ones than a pivot, and then sorts both parts.
///
/// This is Hoare's algorithm (1962) with three improvements: the pivot is the median of three
/// items, small parts go to insertion sort, and if the parts stay large for too long, heapsort
/// takes over. So no input can make it slow (Musser, *Introspective Sorting and Selection
/// Algorithms*, 1997).
pub fn quicksort<T: Ord + Copy>(items: &mut [T]) {
    quick(items, 0, splits(items.len()), &mut |_| {});
}

/// Sorts numbers by their digits, from the last digit to the first, without any comparison.
///
/// A digit is one byte here, so four passes are enough for 32 bits. Each pass keeps the order of
/// numbers with the same digit, and that is why the passes before are not lost. A pass in which all
/// numbers have the same digit is skipped. The buffer grows to the size of the list, and can be used
/// again.
pub fn radix_sort(items: &mut [u32], buffer: &mut Vec<u32>) {
    radix(items, buffer, &mut |_| {});
}

/// One of the five algorithms, for [`sort_watched`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// [`insertion_sort`]
    Insertion,
    /// [`heapsort`]
    Heap,
    /// [`merge_sort`]
    Merge,
    /// [`quicksort`]
    Quick,
    /// [`radix_sort`]
    Radix,
}

impl Method {
    /// All five.
    pub const ALL: [Self; 5] = [
        Self::Insertion,
        Self::Heap,
        Self::Merge,
        Self::Quick,
        Self::Radix,
    ];
}

/// One thing that an algorithm does. The numbers are places in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<T> {
    /// It compares the items from two places.
    Compare(usize, usize),
    /// It puts an item at a place.
    Write(usize, T),
}

/// Sorts like the functions above, and tells `watch` about every step, to count or to draw them.
pub fn sort_watched(method: Method, items: &mut [u32], watch: &mut impl FnMut(Step<u32>)) {
    match method {
        Method::Insertion => insertion(items, 0, watch),
        Method::Heap => heap(items, 0, watch),
        Method::Merge => merge(items, 0, &mut Vec::new(), watch),
        Method::Quick => quick(items, 0, splits(items.len()), watch),
        Method::Radix => radix(items, &mut Vec::new(), watch),
    }
}

// The algorithms. `items` can be a part of the whole list that begins at `start`, which only
// matters for the places in the steps. An empty `watch` costs nothing, the compiler removes it.

fn insertion<T: Ord + Copy>(items: &mut [T], start: usize, watch: &mut impl FnMut(Step<T>)) {
    for i in 1..items.len() {
        let item = items[i];
        let mut gap = i;
        while gap > 0 {
            watch(Step::Compare(start + gap - 1, start + i));
            if items[gap - 1] <= item {
                break;
            }
            items[gap] = items[gap - 1];
            watch(Step::Write(start + gap, items[gap]));
            gap -= 1;
        }
        if gap < i {
            items[gap] = item;
            watch(Step::Write(start + gap, item));
        }
    }
}

fn heap<T: Ord + Copy>(items: &mut [T], start: usize, watch: &mut impl FnMut(Step<T>)) {
    for top in (0..items.len() / 2).rev() {
        sink(items, top, start, watch);
    }
    for end in (1..items.len()).rev() {
        swap(items, 0, end, start, watch);
        sink(&mut items[..end], 0, start, watch);
    }
}

/// Moves an item down until nothing below it is larger. The items below `i` are at 2i + 1 and
/// 2i + 2.
fn sink<T: Ord + Copy>(
    items: &mut [T],
    mut i: usize,
    start: usize,
    watch: &mut impl FnMut(Step<T>),
) {
    loop {
        let mut child = 2 * i + 1;
        if child >= items.len() {
            return;
        }
        if child + 1 < items.len() && less(items, child, child + 1, start, watch) {
            child += 1;
        }
        if !less(items, i, child, start, watch) {
            return;
        }
        swap(items, i, child, start, watch);
        i = child;
    }
}

fn merge<T: Ord + Copy>(
    items: &mut [T],
    start: usize,
    buffer: &mut Vec<T>,
    watch: &mut impl FnMut(Step<T>),
) {
    if items.len() <= TINY {
        return insertion(items, start, watch);
    }
    let middle = items.len() / 2;
    merge(&mut items[..middle], start, buffer, watch);
    merge(&mut items[middle..], start + middle, buffer, watch);
    if !less(items, middle, middle - 1, start, watch) {
        return; // Both halves together are already in order.
    }
    buffer.clear();
    buffer.extend_from_slice(&items[..middle]);
    let (mut left, mut right, mut to) = (0, middle, 0);
    while left < middle {
        // From equal items, the left one goes first. So they keep their order.
        let take_right = right < items.len() && {
            watch(Step::Compare(start + left, start + right));
            items[right] < buffer[left]
        };
        if take_right {
            items[to] = items[right];
            right += 1;
        } else {
            items[to] = buffer[left];
            left += 1;
        }
        watch(Step::Write(start + to, items[to]));
        to += 1;
    }
    // What is left of the right half is already in its place.
}

/// How often quicksort may split before heapsort takes over: twice as often as in the best case.
fn splits(count: usize) -> u32 {
    2 * (usize::BITS - count.leading_zeros())
}

fn quick<T: Ord + Copy>(
    mut items: &mut [T],
    mut start: usize,
    mut splits: u32,
    watch: &mut impl FnMut(Step<T>),
) {
    while items.len() > SMALL {
        if splits == 0 {
            return heap(items, start, watch);
        }
        splits -= 1;
        let middle = partition(items, start, watch);
        let (left, right) = std::mem::take(&mut items).split_at_mut(middle);
        // The function calls itself for the shorter part only. So the stack never gets deep.
        if left.len() < right.len() {
            quick(left, start, splits, watch);
            items = right;
            start += middle;
        } else {
            quick(right, start + middle, splits, watch);
            items = left;
        }
    }
    insertion(items, start, watch);
}

/// Moves items that are smaller than a pivot to the left and larger ones to the right. Returns the
/// length of the left part.
fn partition<T: Ord + Copy>(
    items: &mut [T],
    start: usize,
    watch: &mut impl FnMut(Step<T>),
) -> usize {
    let last = items.len() - 1;
    let mut pivot = median(items, [0, last / 2, last], start, watch);
    let (mut left, mut right) = (0, last);
    loop {
        // Both sides also stop at items that are equal to the pivot. Otherwise, a list with many
        // equal items would give one long part and one short one.
        while less(items, left, pivot, start, watch) {
            left += 1;
        }
        while less(items, pivot, right, start, watch) {
            right -= 1;
        }
        if left >= right {
            return right + 1;
        }
        swap(items, left, right, start, watch);
        if pivot == left {
            pivot = right;
        } else if pivot == right {
            pivot = left;
        }
        left += 1;
        right -= 1;
    }
}

/// The place of the middle one of three items.
fn median<T: Ord>(
    items: &[T],
    [a, b, c]: [usize; 3],
    start: usize,
    watch: &mut impl FnMut(Step<T>),
) -> usize {
    let (low, high) = if less(items, b, a, start, watch) {
        (b, a)
    } else {
        (a, b)
    };
    if less(items, c, low, start, watch) {
        low
    } else if less(items, c, high, start, watch) {
        c
    } else {
        high
    }
}

fn radix(items: &mut [u32], buffer: &mut Vec<u32>, watch: &mut impl FnMut(Step<u32>)) {
    buffer.clear();
    buffer.resize(items.len(), 0);
    // How often each value of each byte appears. One pass over the numbers counts all four.
    let mut counts = [[0_usize; 256]; 4];
    for item in &*items {
        for (count, byte) in counts.iter_mut().zip(item.to_le_bytes()) {
            count[usize::from(byte)] += 1;
        }
    }
    let (mut from, mut to) = (&mut *items, &mut buffer[..]);
    let mut in_buffer = false;
    for (digit, count) in counts.iter().enumerate() {
        if count.contains(&from.len()) {
            continue;
        }
        // Each pile begins where the one before ends.
        let mut next = [0; 256];
        for value in 1..256 {
            next[value] = next[value - 1] + count[value - 1];
        }
        for &item in &*from {
            let place = &mut next[usize::from(item.to_le_bytes()[digit])];
            to[*place] = item;
            watch(Step::Write(*place, item));
            *place += 1;
        }
        std::mem::swap(&mut from, &mut to);
        in_buffer = !in_buffer;
    }
    if in_buffer {
        items.copy_from_slice(buffer);
    }
}

/// Is the item at place `a` smaller than the one at place `b`?
#[inline]
fn less<T: Ord>(
    items: &[T],
    a: usize,
    b: usize,
    start: usize,
    watch: &mut impl FnMut(Step<T>),
) -> bool {
    watch(Step::Compare(start + a, start + b));
    items[a] < items[b]
}

#[inline]
fn swap<T: Copy>(
    items: &mut [T],
    a: usize,
    b: usize,
    start: usize,
    watch: &mut impl FnMut(Step<T>),
) {
    items.swap(a, b);
    watch(Step::Write(start + a, items[a]));
    watch(Step::Write(start + b, items[b]));
}
