//! The index of a database: a B+ tree that lives in pages of bytes.
//!
//! A disk reads whole blocks of bytes, called pages, and each read takes long compared to a step of
//! the program. So a node of this tree fills a page and has hundreds of keys and children, and even
//! a million keys need only three levels. All values are in the pages at the bottom, the leaves,
//! and each leaf knows the next one. So a search for a range reads one leaf after the other.
//!
//! All leaves always have the same depth. If a page is too full, it splits and gives one key to the
//! page above. If the page at the top splits, the tree gets a new top, so it grows upwards.
//!
//! Bayer and McCreight, *Organization and Maintenance of Large Ordered Indices*, 1970. The variant
//! with all values in the leaves is described by Comer, *The Ubiquitous B-Tree*, 1979.

use std::ops::RangeInclusive;

/// The number of a page that does not exist.
const NONE: u32 = u32::MAX;
/// Bytes in front of the keys.
const HEADER: usize = 8;
/// Bytes of one key with its value: 4 for each.
const ENTRY: usize = 8;

const LEAF: u8 = 0;
const INNER: u8 = 1;

/// The bytes of one page.
///
/// | Bytes | What they are |
/// |---|---|
/// | 0 | 0 for a leaf, 1 for a page with children |
/// | 1 | not in use |
/// | 2 and 3 | number of keys |
/// | 4 to 7 | leaf: number of the next leaf. Otherwise: number of the first child |
/// | from 8 | keys, 4 bytes each, sorted |
/// | from the middle | one value or child for each key, 4 bytes each |
///
/// All numbers have the lowest byte first. The child after a key has all keys that are equal to it
/// or larger, up to the next key.
#[derive(Debug, Clone, Copy)]
pub struct Page<'a>(&'a [u8]);

impl<'a> Page<'a> {
    /// The page as it would be on a disk.
    #[must_use]
    pub fn bytes(self) -> &'a [u8] {
        self.0
    }

    /// Whether the page has values, and not children.
    #[must_use]
    pub fn is_leaf(self) -> bool {
        self.0[0] == LEAF
    }

    /// Number of keys.
    #[must_use]
    pub fn len(self) -> usize {
        usize::from(u16::from_le_bytes([self.0[2], self.0[3]]))
    }

    /// Whether the page has no key.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// A key, counted from 0.
    #[must_use]
    pub fn key(self, i: usize) -> u32 {
        self.number(HEADER + 4 * i)
    }

    /// The value that belongs to a key. In a page with children, it is the child after the key.
    #[must_use]
    pub fn value(self, i: usize) -> u32 {
        self.number(values_start(self.0.len()) + 4 * i)
    }

    /// The first child, or the next leaf.
    fn link(self) -> u32 {
        self.number(4)
    }

    /// The leaf with the next larger keys.
    #[must_use]
    pub fn next_leaf(self) -> Option<u32> {
        (self.is_leaf() && self.link() != NONE).then_some(self.link())
    }

    /// The pages below, one more than there are keys. A leaf has none.
    pub fn children(self) -> impl Iterator<Item = u32> {
        let count = if self.is_leaf() { 0 } else { self.len() + 1 };
        (0..count).map(move |i| self.child(i))
    }

    fn child(self, i: usize) -> u32 {
        match i.checked_sub(1) {
            Some(before) => self.value(before),
            None => self.link(),
        }
    }

    /// The place of a key, or the place where it belongs (binary search).
    fn find(self, key: u32) -> Result<usize, usize> {
        let (mut from, mut to) = (0, self.len());
        while from < to {
            let middle = (from + to) / 2;
            if self.key(middle) < key {
                from = middle + 1;
            } else {
                to = middle;
            }
        }
        if from < self.len() && self.key(from) == key {
            Ok(from)
        } else {
            Err(from)
        }
    }

    /// Which child has a key.
    fn way(self, key: u32) -> usize {
        match self.find(key) {
            Ok(i) => i + 1,
            Err(i) => i,
        }
    }

    fn number(self, at: usize) -> u32 {
        u32::from_le_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]])
    }
}

/// Where the values begin in a page.
const fn values_start(page_size: usize) -> usize {
    HEADER + 4 * ((page_size - HEADER) / ENTRY)
}

/// A map from keys to values, for example from a customer number to the place of the row on the
/// disk. All pages are in one `Vec` of bytes, so you could write it to a file as it is.
///
/// # Examples
///
/// ```
/// use algorithms::structures::b_plus_tree::BPlusTree;
///
/// let mut index = BPlusTree::new(4096);
/// for customer in 0..100_000 {
///     index.insert(customer, 7 * customer);
/// }
/// assert_eq!(index.get(1234), Some(8638));
/// assert_eq!(index.height(), 2); // Every search reads two pages.
///
/// let rows: Vec<_> = index.range(500..=502).collect();
/// assert_eq!(rows, [(500, 3500), (501, 3507), (502, 3514)]);
/// ```
#[derive(Debug, Clone)]
pub struct BPlusTree {
    bytes: Vec<u8>,
    page_size: usize,
    /// The most keys of a page. There is room for one more, so that a key can go in before the page
    /// splits.
    capacity: usize,
    root: u32,
    height: usize,
    len: usize,
    /// Pages that are not in use.
    free: Vec<u32>,
}

impl BPlusTree {
    /// An empty tree with pages of so many bytes. 4096 is common for databases.
    ///
    /// # Panics
    ///
    /// If the page is too small for 3 keys (40 bytes), or too large to count them with 16 bits.
    #[must_use]
    pub fn new(page_size: usize) -> Self {
        let room = page_size.saturating_sub(HEADER) / ENTRY;
        assert!(
            (4..=usize::from(u16::MAX)).contains(&room),
            "no pages of {page_size} bytes"
        );
        let mut tree = Self {
            bytes: Vec::new(),
            page_size,
            capacity: room - 1,
            root: 0,
            height: 1,
            len: 0,
            free: Vec::new(),
        };
        tree.root = tree.allocate(LEAF, NONE);
        tree
    }

    /// Number of keys.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no keys.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The most keys that a page can have.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Number of levels, which is also the number of pages that each search reads.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Number of pages in use.
    #[must_use]
    pub fn pages(&self) -> usize {
        self.bytes.len() / self.page_size - self.free.len()
    }

    /// The number of the page at the top.
    #[must_use]
    pub fn root(&self) -> u32 {
        self.root
    }

    /// The page with a number.
    #[must_use]
    pub fn page(&self, number: u32) -> Page<'_> {
        let start = number as usize * self.page_size;
        Page(&self.bytes[start..start + self.page_size])
    }

    /// The pages that a search for a key reads, from the root to the leaf.
    #[must_use]
    pub fn path(&self, key: u32) -> Vec<u32> {
        let mut path = vec![self.root];
        let mut page = self.page(self.root);
        while !page.is_leaf() {
            let next = page.child(page.way(key));
            path.push(next);
            page = self.page(next);
        }
        path
    }

    /// The number of the leaf where a key is, if it is there.
    fn leaf(&self, key: u32) -> u32 {
        let mut number = self.root;
        loop {
            let page = self.page(number);
            if page.is_leaf() {
                return number;
            }
            number = page.child(page.way(key));
        }
    }

    /// The value of a key.
    #[must_use]
    pub fn get(&self, key: u32) -> Option<u32> {
        let leaf = self.page(self.leaf(key));
        leaf.find(key).ok().map(|i| leaf.value(i))
    }

    /// All keys in a range with their values, sorted.
    #[must_use]
    pub fn range(&self, keys: RangeInclusive<u32>) -> Range<'_> {
        let leaf = self.leaf(*keys.start());
        let (Ok(i) | Err(i)) = self.page(leaf).find(*keys.start());
        Range {
            tree: self,
            leaf: Some(leaf),
            i,
            last: *keys.end(),
        }
    }

    /// Adds a key, or changes its value and returns the old one.
    ///
    /// # Panics
    ///
    /// If there are already 2³² − 1 pages.
    pub fn insert(&mut self, key: u32, value: u32) -> Option<u32> {
        let old = self.insert_below(self.root, key, value);
        if self.page(self.root).len() > self.capacity {
            // The page at the top becomes the first child of a new one, which then splits it.
            self.root = self.allocate(INNER, self.root);
            self.height += 1;
            self.split(self.root, 0);
        }
        old
    }

    fn insert_below(&mut self, number: u32, key: u32, value: u32) -> Option<u32> {
        let page = self.page(number);
        if page.is_leaf() {
            return match page.find(key) {
                Ok(i) => {
                    let old = page.value(i);
                    self.set_value(number, i, value);
                    Some(old)
                }
                Err(i) => {
                    self.put(number, i, key, value);
                    self.len += 1;
                    None
                }
            };
        }
        let way = page.way(key);
        let child = page.child(way);
        let old = self.insert_below(child, key, value);
        if self.page(child).len() > self.capacity {
            self.split(number, way);
        }
        old
    }

    /// Moves the upper half of a child into a new page on its right.
    fn split(&mut self, parent: u32, way: usize) {
        let left = self.page(parent).child(way);
        let page = self.page(left);
        let half = page.len() / 2;
        let (key, value) = (page.key(half), page.value(half));
        let right = if page.is_leaf() {
            // The new leaf has its first key itself, and the parent gets a copy of it.
            let next = page.link();
            let right = self.allocate(LEAF, next);
            self.set_link(left, right);
            self.move_tail(left, half, right);
            right
        } else {
            // The key in the middle moves up, and the child after it is the first one on the right.
            let right = self.allocate(INNER, value);
            self.move_tail(left, half + 1, right);
            self.set_len(left, half);
            right
        };
        self.put(parent, way, key, right);
    }

    /// Removes a key and returns its value.
    pub fn remove(&mut self, key: u32) -> Option<u32> {
        let old = self.remove_below(self.root, key)?;
        self.len -= 1;
        let top = self.page(self.root);
        if !top.is_leaf() && top.is_empty() {
            // Only one child is left, and it becomes the new top.
            let child = top.link();
            self.free.push(self.root);
            self.root = child;
            self.height -= 1;
        }
        Some(old)
    }

    fn remove_below(&mut self, number: u32, key: u32) -> Option<u32> {
        let page = self.page(number);
        if page.is_leaf() {
            let i = page.find(key).ok()?;
            return Some(self.take(number, i).1);
        }
        let way = page.way(key);
        let child = page.child(way);
        let old = self.remove_below(child, key)?;
        if self.page(child).len() < self.capacity / 2 {
            self.refill(number, way);
        }
        Some(old)
    }

    /// Helps a child that is less than half full: it gets a key from its neighbor, or both become
    /// one page.
    fn refill(&mut self, parent: u32, way: usize) {
        // The neighbors, and the key between them in the parent.
        let between = way.saturating_sub(1);
        let page = self.page(parent);
        let (left, right) = (page.child(between), page.child(between + 1));
        let separator = page.key(between);
        let leaves = self.page(left).is_leaf();
        let [left_len, right_len] = [left, right].map(|p| self.page(p).len());
        let few = self.capacity / 2;

        if left_len > few {
            let (key, value) = self.take(left, left_len - 1);
            if leaves {
                self.put(right, 0, key, value);
            } else {
                // The keys turn around the parent: one goes up and one comes down.
                let first = self.page(right).link();
                self.put(right, 0, separator, first);
                self.set_link(right, value);
            }
            self.set_key(parent, between, key);
        } else if right_len > few {
            let (key, value) = self.take(right, 0);
            if leaves {
                self.put(left, left_len, key, value);
                let first = self.page(right).key(0);
                self.set_key(parent, between, first);
            } else {
                let first = self.page(right).link();
                self.put(left, left_len, separator, first);
                self.set_link(right, value);
                self.set_key(parent, between, key);
            }
        } else {
            let link = self.page(right).link();
            if leaves {
                self.set_link(left, link);
            } else {
                self.put(left, left_len, separator, link);
            }
            self.move_tail(right, 0, left);
            self.take(parent, between);
            self.free.push(right);
        }
    }

    // What follows changes the bytes of the pages.

    /// A new page without keys.
    fn allocate(&mut self, kind: u8, link: u32) -> u32 {
        let number = self.free.pop().unwrap_or_else(|| {
            let number = u32::try_from(self.bytes.len() / self.page_size).unwrap_or(NONE);
            assert!(number != NONE, "the tree is full");
            self.bytes.resize(self.bytes.len() + self.page_size, 0);
            number
        });
        self.bytes_of(number)[0] = kind;
        self.set_len(number, 0);
        self.set_link(number, link);
        number
    }

    fn bytes_of(&mut self, number: u32) -> &mut [u8] {
        let start = number as usize * self.page_size;
        &mut self.bytes[start..start + self.page_size]
    }

    fn set_number(&mut self, page: u32, at: usize, number: u32) {
        self.bytes_of(page)[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }

    fn set_len(&mut self, page: u32, len: usize) {
        self.bytes_of(page)[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    }

    fn set_link(&mut self, page: u32, link: u32) {
        self.set_number(page, 4, link);
    }

    fn set_key(&mut self, page: u32, i: usize, key: u32) {
        self.set_number(page, HEADER + 4 * i, key);
    }

    fn set_value(&mut self, page: u32, i: usize, value: u32) {
        self.set_number(page, values_start(self.page_size) + 4 * i, value);
    }

    /// Makes room at a place and puts a key with its value there.
    fn put(&mut self, page: u32, i: usize, key: u32, value: u32) {
        let len = self.page(page).len();
        for start in [HEADER, values_start(self.page_size)] {
            self.bytes_of(page)
                .copy_within(start + 4 * i..start + 4 * len, start + 4 * (i + 1));
        }
        self.set_key(page, i, key);
        self.set_value(page, i, value);
        self.set_len(page, len + 1);
    }

    /// Takes a key and its value out and closes the gap.
    fn take(&mut self, page: u32, i: usize) -> (u32, u32) {
        let old = (self.page(page).key(i), self.page(page).value(i));
        let len = self.page(page).len();
        for start in [HEADER, values_start(self.page_size)] {
            self.bytes_of(page)
                .copy_within(start + 4 * (i + 1)..start + 4 * len, start + 4 * i);
        }
        self.set_len(page, len - 1);
        old
    }

    /// Moves all keys from a place on to the end of another page.
    fn move_tail(&mut self, from: u32, i: usize, to: u32) {
        let (from_len, to_len) = (self.page(from).len(), self.page(to).len());
        for start in [HEADER, values_start(self.page_size)] {
            let source = from as usize * self.page_size + start;
            let target = to as usize * self.page_size + start;
            self.bytes
                .copy_within(source + 4 * i..source + 4 * from_len, target + 4 * to_len);
        }
        self.set_len(to, to_len + from_len - i);
        self.set_len(from, i);
    }
}

/// Iterator over the keys in a range, from [`BPlusTree::range`]. It follows the links between the
/// leaves.
#[derive(Debug, Clone)]
pub struct Range<'a> {
    tree: &'a BPlusTree,
    leaf: Option<u32>,
    i: usize,
    last: u32,
}

impl Range<'_> {
    /// The leaf that it reads at the moment.
    #[must_use]
    pub fn leaf(&self) -> Option<u32> {
        self.leaf
    }
}

impl Iterator for Range<'_> {
    type Item = (u32, u32);

    fn next(&mut self) -> Option<(u32, u32)> {
        loop {
            let page = self.tree.page(self.leaf?);
            if self.i < page.len() {
                let (key, value) = (page.key(self.i), page.value(self.i));
                self.i += 1;
                return (key <= self.last).then_some((key, value));
            }
            self.leaf = page.next_leaf();
            self.i = 0;
        }
    }
}
