//! A balanced search tree and a plain one, as pictures.

use super::{unknown, within};
use algorithms::more_statistic::Pcg32;
use algorithms::structures::search_tree::SearchTree;
use wasm_bindgen::prelude::*;

/// The most keys, because a plain tree can be as high as this.
const MOST: u32 = 1000;

/// A tree of numbers that draws itself.
///
/// A picture is a list of numbers: the key that is about to go down in a rotation plus 1, or 0. Then
/// the number of nodes, and for each node from left to right: its key, its level from 0, the place
/// of its parent in this list plus 1, or 0 for the root, and the number of levels from here down.
#[wasm_bindgen]
pub struct KeyTree {
    tree: Tree,
}

type Tree = SearchTree<u32, ()>;

fn draw(tree: &Tree, turning: Option<u32>, out: &mut Vec<u32>) {
    /// Adds a node and all below it to the list. Returns its place.
    fn walk(tree: &Tree, node: u32, level: u32, nodes: &mut Vec<[u32; 4]>) -> usize {
        let [left, right] = tree.children(node);
        let left = left.map(|child| walk(tree, child, level + 1, nodes));
        let place = nodes.len();
        nodes.push([*tree.key(node), level, 0, 1]);
        let right = right.map(|child| walk(tree, child, level + 1, nodes));
        for child in [left, right].into_iter().flatten() {
            nodes[child][2] = place as u32 + 1;
            nodes[place][3] = nodes[place][3].max(1 + nodes[child][3]);
        }
        place
    }
    let mut nodes = Vec::new();
    if let Some(root) = tree.root() {
        walk(tree, root, 0, &mut nodes);
    }
    out.push(turning.map_or(0, |node| tree.key(node) + 1));
    out.push(nodes.len() as u32);
    out.extend(nodes.into_iter().flatten());
}

#[wasm_bindgen]
impl KeyTree {
    /// An empty tree that stays balanced, or one that does not care.
    #[wasm_bindgen(constructor)]
    pub fn new(balanced: bool) -> Self {
        let tree = if balanced {
            SearchTree::new()
        } else {
            SearchTree::unbalanced()
        };
        Self { tree }
    }

    /// Adds a number and returns one picture before each rotation, and one of the result.
    pub fn insert(&mut self, key: u32) -> Result<Vec<u32>, String> {
        within("the number", key, 0..=9999)?;
        within("the size of the tree", self.tree.len() as u32, 0..=MOST)?;
        let mut pictures = Vec::new();
        let mut watch = |tree: &Tree, node| draw(tree, Some(node), &mut pictures);
        self.tree.insert_watched(key, (), &mut watch);
        draw(&self.tree, None, &mut pictures);
        Ok(pictures)
    }

    /// Adds the first `count` of the numbers below `most` in `sorted` or `random` order, and returns
    /// a picture of the result.
    pub fn fill(&mut self, order: &str, most: u32, count: u32) -> Result<Vec<u32>, String> {
        within("the size of the tree", count, 0..=MOST)?;
        for key in keys(order, most)?.into_iter().take(count as usize) {
            self.tree.insert(key, ());
        }
        let mut picture = Vec::new();
        draw(&self.tree, None, &mut picture);
        Ok(picture)
    }

    /// Removes a number and returns pictures like `insert`.
    pub fn remove(&mut self, key: u32) -> Vec<u32> {
        let mut pictures = Vec::new();
        let mut watch = |tree: &Tree, node| draw(tree, Some(node), &mut pictures);
        self.tree.remove_watched(&key, &mut watch);
        draw(&self.tree, None, &mut pictures);
        pictures
    }

    /// The keys that a search looks at, from the top down.
    pub fn visited(&self, key: u32) -> Vec<u32> {
        let nodes = self.tree.visited(&key);
        nodes.map(|node| *self.tree.key(node)).collect()
    }

    /// Number of levels.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.tree.height()
    }

    /// Number of keys.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.tree.len()
    }
}

/// The numbers below `most` in `sorted` or `random` order.
fn keys(order: &str, most: u32) -> Result<Vec<u32>, String> {
    let mut keys: Vec<u32> = (0..within("the number of keys", most, 1..=5000)? as u32).collect();
    match order {
        "sorted" => {}
        "random" => Pcg32::new(1).shuffle(&mut keys),
        _ => return unknown("order", order),
    }
    Ok(keys)
}

/// Heights of a balanced and of a plain tree while keys come in `sorted` or `random` order. Three
/// numbers for each measurement: the number of keys and the two heights.
#[wasm_bindgen(js_name = treeHeights)]
pub fn tree_heights(order: &str, most: u32, step: u32) -> Result<Vec<u32>, String> {
    let step = within("the step", step, 1..=5000)?;
    let (mut balanced, mut plain) = (SearchTree::new(), SearchTree::unbalanced());
    let mut heights = Vec::new();
    for keys in keys(order, most)?.chunks(step) {
        for &key in keys {
            balanced.insert(key, ());
            plain.insert(key, ());
        }
        heights.extend([balanced.len() as u32, balanced.height(), plain.height()]);
    }
    Ok(heights)
}
