//! A B+ tree with small pages to look at, and a large one to compare with a binary tree.

use super::within;
use algorithms::more_statistic::Pcg32;
use algorithms::structures::b_plus_tree::{BPlusTree, Page};
use algorithms::structures::search_tree::SearchTree;
use wasm_bindgen::prelude::*;

/// A tree with a few keys per page.
#[wasm_bindgen]
pub struct PagedIndex {
    tree: BPlusTree,
}

fn keys(page: Page<'_>) -> impl Iterator<Item = u32> {
    (0..page.len()).map(move |i| page.key(i))
}

#[wasm_bindgen]
impl PagedIndex {
    /// An empty tree with room for 3 to 500 keys per page.
    #[wasm_bindgen(constructor)]
    pub fn new(keys_per_page: u32) -> Result<Self, String> {
        let keys = within("the keys per page", keys_per_page, 3..=500)?;
        let tree = BPlusTree::new(8 + 8 * (keys + 1));
        Ok(Self { tree })
    }

    /// Adds a key with a value.
    pub fn insert(&mut self, key: u32, value: u32) {
        self.tree.insert(key, value);
    }

    /// Removes a key. Returns whether it was there.
    pub fn remove(&mut self, key: u32) -> bool {
        self.tree.remove(key).is_some()
    }

    /// All pages, level by level from the top and from left to right. For each page: its number, its
    /// level, the number of keys and of children, the keys, and the numbers of the children.
    pub fn pages(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut level = vec![self.tree.root()];
        for depth in 0..self.tree.height() as u32 {
            let mut below = Vec::new();
            for number in level {
                let page = self.tree.page(number);
                let children: Vec<u32> = page.children().collect();
                out.extend([number, depth, page.len() as u32, children.len() as u32]);
                out.extend(keys(page));
                out.extend(&children);
                below.extend(children);
            }
            level = below;
        }
        out
    }

    /// The pages that a search reads.
    pub fn path(&self, key: u32) -> Vec<u32> {
        self.tree.path(key)
    }

    /// The leaves that a search for a range reads after the path to the first one.
    pub fn scan(&self, from: u32, to: u32) -> Vec<u32> {
        let mut range = self.tree.range(from..=to);
        let mut leaves: Vec<u32> = range.leaf().into_iter().collect();
        while range.next().is_some() {
            leaves.extend(range.leaf());
        }
        leaves.extend(range.leaf());
        leaves.dedup();
        leaves
    }

    /// Number of levels.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> usize {
        self.tree.height()
    }

    /// Number of keys.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.tree.len()
    }
}

/// The same random keys in a B+ tree with pages of 4096 bytes and in a balanced binary tree.
#[wasm_bindgen]
pub struct IndexRace {
    index: BPlusTree,
    binary: SearchTree<u32, u32>,
    keys: Vec<u32>,
    random: Pcg32,
}

const PAGE: usize = 4096;

#[wasm_bindgen]
impl IndexRace {
    /// Both trees are empty at first.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> Self {
        Self {
            index: BPlusTree::new(PAGE),
            binary: SearchTree::new(),
            keys: Vec::new(),
            random: Pcg32::new(seed.into()),
        }
    }

    /// Adds random keys to both trees.
    pub fn grow(&mut self, count: u32) -> Result<(), String> {
        within("the count", count, 0..=100_000)?;
        within("the size", self.keys.len() as u32, 0..=4_000_000)?;
        for _ in 0..count {
            let key = self.random.next_u32();
            let row = self.keys.len() as u32;
            if self.index.insert(key, row).is_none() {
                self.binary.insert(key, row);
                self.keys.push(key);
            }
        }
        Ok(())
    }

    /// Looks for some of the keys, and returns averages per search: pages of the B+ tree, nodes of
    /// the binary tree, and different pages of memory in which these nodes are.
    pub fn search(&mut self, count: u32) -> Result<Vec<f64>, String> {
        within("the count", count, 1..=100_000)?;
        let most = u32::try_from(self.keys.len()).unwrap_or(u32::MAX);
        within("the size", most, 1..=u32::MAX)?;
        let nodes_per_page = (PAGE / SearchTree::<u32, u32>::NODE_BYTES) as u32;
        let mut sums = [0; 3];
        for _ in 0..count {
            let key = self.keys[self.random.below(most) as usize];
            sums[0] += self.index.path(key).len();
            let mut pages: Vec<u32> = self.binary.visited(&key).collect();
            sums[1] += pages.len();
            pages.iter_mut().for_each(|node| *node /= nodes_per_page);
            pages.sort_unstable();
            pages.dedup();
            sums[2] += pages.len();
        }
        Ok(sums.map(|sum| sum as f64 / f64::from(count)).to_vec())
    }

    /// The bytes of a page on the way to one of the keys: level 0 is the root.
    pub fn page(&self, level: u32) -> Result<Vec<u8>, String> {
        let first = self.keys.first().copied().unwrap_or(0);
        let path = self.index.path(first);
        let level = within("the level", level, 0..=path.len() as u32 - 1)?;
        Ok(self.index.page(path[level]).bytes().to_vec())
    }

    /// Number of keys.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.keys.len()
    }

    /// Number of pages of the B+ tree.
    #[wasm_bindgen(getter)]
    pub fn pages(&self) -> usize {
        self.index.pages()
    }

    /// Number of levels of the B+ tree.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> usize {
        self.index.height()
    }

    /// The most keys that a page can have.
    #[wasm_bindgen(getter)]
    pub fn capacity(&self) -> usize {
        self.index.capacity()
    }
}
