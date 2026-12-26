//! A search tree that stays balanced: the AVL tree.
//!
//! In a search tree, everything on the left of a node is smaller and everything on the right is
//! larger, so a search takes one step per level. An AVL tree also makes sure that the two sides of
//! every node differ by at most one level. If a new or a removed key breaks this rule, it turns a
//! few nodes around, which is called a rotation. So a tree of n keys never has more than about
//! 1.44 · log₂ n levels, and every operation is fast, no matter in which order the keys come.
//!
//! Adelson-Velsky and Landis, *An algorithm for the organization of information*, 1962.

use std::cmp::Ordering;
use std::ops::{Bound, RangeBounds};

/// The index of a node that does not exist.
const NONE: u32 = u32::MAX;
const LEFT: usize = 0;
const RIGHT: usize = 1;

#[derive(Debug, Clone)]
struct Node<K, V> {
    key: K,
    /// Empty only if the node is not in use.
    value: Option<V>,
    /// The left and the right child. Nodes that are not in use keep the next free one on the left.
    children: [u32; 2],
    /// Number of levels from here down to the lowest leaf.
    height: u32,
}

/// A map with sorted keys.
///
/// All nodes are in one `Vec` and point to each other with indices of 4 bytes. That saves an
/// allocation per node, and the nodes stay close together in memory.
///
/// # Examples
///
/// ```
/// use algorithms::structures::search_tree::SearchTree;
///
/// let mut ages = SearchTree::new();
/// for (name, age) in [("Mia", 31), ("Ada", 36), ("Leo", 28)] {
///     ages.insert(name, age);
/// }
/// assert_eq!(ages.get(&"Ada"), Some(&36));
/// assert_eq!(ages.remove(&"Mia"), Some(31));
///
/// // Everyone from B to M, in the order of the alphabet.
/// let names: Vec<_> = ages.range("B".."N").map(|(name, _)| *name).collect();
/// assert_eq!(names, ["Leo"]);
/// ```
#[derive(Debug, Clone)]
pub struct SearchTree<K, V> {
    nodes: Vec<Node<K, V>>,
    root: u32,
    free: u32,
    len: usize,
    balanced: bool,
    /// The way from the root to the node at work: each node, and the side that the way takes there.
    path: Vec<(u32, usize)>,
}

impl<K, V> Default for SearchTree<K, V> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            root: NONE,
            free: NONE,
            len: 0,
            balanced: true,
            path: Vec::new(),
        }
    }
}

impl<K, V> SearchTree<K, V> {
    /// How much memory a key needs together with its value and its links.
    pub const NODE_BYTES: usize = size_of::<Node<K, V>>();

    /// An empty tree that stays balanced.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty tree that never rotates, to compare. With sorted keys, it becomes one long line.
    #[must_use]
    pub fn unbalanced() -> Self {
        Self {
            balanced: false,
            ..Self::default()
        }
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

    /// Number of levels. A search looks at one node per level.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height_of(self.root)
    }

    /// The node at the top. With [`key`](Self::key) and [`children`](Self::children), a program can
    /// walk through the tree, for example to draw it.
    #[must_use]
    pub fn root(&self) -> Option<u32> {
        (self.root != NONE).then_some(self.root)
    }

    /// The key of a node.
    #[must_use]
    pub fn key(&self, node: u32) -> &K {
        &self.nodes[node as usize].key
    }

    /// The nodes on the left and on the right below a node.
    #[must_use]
    pub fn children(&self, node: u32) -> [Option<u32>; 2] {
        self.nodes[node as usize]
            .children
            .map(|child| (child != NONE).then_some(child))
    }

    /// Number of levels from a node down to the lowest leaf below it. 1 for a leaf.
    fn height_of(&self, node: u32) -> u32 {
        match self.nodes.get(node as usize) {
            Some(node) => node.height,
            None => 0,
        }
    }

    fn child(&self, node: u32, side: usize) -> u32 {
        self.nodes[node as usize].children[side]
    }
}

impl<K: Ord, V> SearchTree<K, V> {
    /// The value of a key.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        let node = self.visited(key).last()?;
        let node = &self.nodes[node as usize];
        if node.key == *key {
            node.value.as_ref()
        } else {
            None
        }
    }

    /// The nodes that a search looks at, from the root down. If the tree has the key, it is in the
    /// last one.
    pub fn visited(&self, key: &K) -> impl Iterator<Item = u32> {
        let mut next = self.root;
        std::iter::from_fn(move || {
            let index = next;
            let node = self.nodes.get(index as usize)?;
            next = match key.cmp(&node.key) {
                Ordering::Less => node.children[LEFT],
                Ordering::Greater => node.children[RIGHT],
                Ordering::Equal => NONE,
            };
            Some(index)
        })
    }

    /// The keys in a range with their values, sorted. `range(..)` gives all of them.
    pub fn range(&self, range: impl RangeBounds<K>) -> impl Iterator<Item = (&K, &V)> {
        let too_small = |key: &K| match range.start_bound() {
            Bound::Included(start) => key < start,
            Bound::Excluded(start) => key <= start,
            Bound::Unbounded => false,
        };
        // Nodes whose left side is done. The next key is always in the last one.
        let mut waiting = Vec::new();
        let mut next = self.root;
        while let Some(node) = self.nodes.get(next as usize) {
            if too_small(&node.key) {
                next = node.children[RIGHT];
            } else {
                waiting.push(next);
                next = node.children[LEFT];
            }
        }
        std::iter::from_fn(move || {
            let node = &self.nodes[waiting.pop()? as usize];
            if !range.contains(&node.key) {
                waiting.clear();
                return None;
            }
            let mut below = node.children[RIGHT];
            while below != NONE {
                waiting.push(below);
                below = self.child(below, LEFT);
            }
            Some((&node.key, node.value.as_ref()?))
        })
    }

    /// Adds a key, or changes its value and returns the old one.
    ///
    /// # Panics
    ///
    /// If there are already 2³² − 1 keys.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.insert_watched(key, value, &mut |_, _| {})
    }

    /// Like [`insert`](Self::insert), and calls `watch` before each rotation, with the tree and the
    /// node that goes down.
    ///
    /// # Panics
    ///
    /// If there are already 2³² − 1 keys.
    pub fn insert_watched(
        &mut self,
        key: K,
        value: V,
        watch: &mut impl FnMut(&Self, u32),
    ) -> Option<V> {
        if let Some(node) = self.find(&key) {
            return self.nodes[node as usize].value.replace(value);
        }
        let new = self.store(key, value);
        self.hang(new);
        self.len += 1;
        self.repair(watch);
        None
    }

    /// Removes a key and returns its value.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.remove_watched(key, &mut |_, _| {})
    }

    /// Like [`remove`](Self::remove), and calls `watch` before each rotation, with the tree and the
    /// node that goes down.
    pub fn remove_watched(&mut self, key: &K, watch: &mut impl FnMut(&Self, u32)) -> Option<V> {
        let node = self.find(key)?;
        let [left, right] = self.nodes[node as usize].children;
        if left == NONE || right == NONE {
            // The only child moves up. If there is none, the place becomes empty.
            self.hang(if left == NONE { right } else { left });
        } else {
            // The next larger key takes the place of the node. It is the leftmost one on the right
            // side, so it has no left child and is easy to take out.
            let place = self.path.len();
            self.path.push((node, RIGHT));
            let mut next = right;
            while self.child(next, LEFT) != NONE {
                self.path.push((next, LEFT));
                next = self.child(next, LEFT);
            }
            self.hang(self.child(next, RIGHT));
            self.nodes[next as usize].children = self.nodes[node as usize].children;
            self.nodes[next as usize].height = self.nodes[node as usize].height;
            self.path[place].0 = next;
            self.link(place, next);
        }
        self.len -= 1;
        self.repair(watch);
        let unused = &mut self.nodes[node as usize];
        unused.children[LEFT] = self.free;
        self.free = node;
        unused.value.take()
    }

    /// Looks for a key and writes the way there into `path`.
    fn find(&mut self, key: &K) -> Option<u32> {
        self.path.clear();
        let mut at = self.root;
        while let Some(node) = self.nodes.get(at as usize) {
            let side = match key.cmp(&node.key) {
                Ordering::Less => LEFT,
                Ordering::Greater => RIGHT,
                Ordering::Equal => return Some(at),
            };
            self.path.push((at, side));
            at = node.children[side];
        }
        None
    }

    /// Puts a key into a free node, or into a new one.
    fn store(&mut self, key: K, value: V) -> u32 {
        let node = Node {
            key,
            value: Some(value),
            children: [NONE; 2],
            height: 1,
        };
        if self.free == NONE {
            self.nodes.push(node);
            let new = u32::try_from(self.nodes.len() - 1).unwrap_or(NONE);
            assert!(new != NONE, "the tree is full");
            new
        } else {
            let new = self.free;
            self.free = self.child(new, LEFT);
            self.nodes[new as usize] = node;
            new
        }
    }

    /// Makes `node` the lower end of the path.
    fn hang(&mut self, node: u32) {
        self.link(self.path.len(), node);
    }

    /// Makes `node` the child of the path's node at `level - 1`, or the root if `level` is 0.
    fn link(&mut self, level: usize, node: u32) {
        match level.checked_sub(1) {
            Some(above) => {
                let (parent, side) = self.path[above];
                self.nodes[parent as usize].children[side] = node;
            }
            None => self.root = node,
        }
    }

    /// Goes back up the path, updates the heights, and rotates where one side became too high.
    fn repair(&mut self, watch: &mut impl FnMut(&Self, u32)) {
        while let Some((node, _)) = self.path.pop() {
            let before = self.nodes[node as usize].height;
            self.measure(node);
            let mut top = node;
            if self.balanced {
                for side in [LEFT, RIGHT] {
                    if self.lean(node, side) > 1 {
                        top = self.balance(node, side, watch);
                    }
                }
            }
            if self.nodes[top as usize].height == before {
                return; // Nothing changes for the nodes above.
            }
        }
    }

    /// Lowers the side that is two levels higher than the other one. Returns the new top.
    fn balance(&mut self, node: u32, high: usize, watch: &mut impl FnMut(&Self, u32)) -> u32 {
        let child = self.child(node, high);
        if self.lean(child, 1 - high) > 0 {
            // The high part is in the middle, and one rotation would only move it to the other
            // side. So turn the child first.
            watch(self, child);
            let top = self.rotate(child, 1 - high);
            self.nodes[node as usize].children[high] = top;
        }
        watch(self, node);
        let top = self.rotate(node, high);
        self.hang(top);
        top
    }

    /// Moves the child on one side up and the node down to the other side. Returns the child.
    ///
    /// The keys keep their order: what was between the two is still between them.
    ///
    /// ```text
    ///     node             child
    ///     /  \             /  \
    ///  child  c    ->     a   node
    ///  /  \                   /  \
    /// a    b                 b    c
    /// ```
    fn rotate(&mut self, node: u32, up: usize) -> u32 {
        let child = self.child(node, up);
        self.nodes[node as usize].children[up] = self.child(child, 1 - up);
        self.nodes[child as usize].children[1 - up] = node;
        self.measure(node);
        self.measure(child);
        child
    }

    /// Sets the height of a node from its children.
    fn measure(&mut self, node: u32) {
        let [left, right] = self.nodes[node as usize]
            .children
            .map(|child| self.height_of(child));
        self.nodes[node as usize].height = 1 + left.max(right);
    }

    /// How many levels one side of a node is higher than the other side.
    fn lean(&self, node: u32, side: usize) -> i64 {
        let heights = self.nodes[node as usize]
            .children
            .map(|child| i64::from(self.height_of(child)));
        heights[side] - heights[1 - side]
    }
}
