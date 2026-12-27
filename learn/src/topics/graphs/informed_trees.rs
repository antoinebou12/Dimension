//! Bindings of `algorithms::graphs::informed_trees`.

use algorithms::graphs::informed_trees::{Obstacle, Rule, Tree};
use wasm_bindgen::prelude::*;

/// A tree that grows in a room.
#[wasm_bindgen]
pub struct InformedTree {
    tree: Tree,
}

#[wasm_bindgen]
impl InformedTree {
    /// `ends` are the start and the goal. Each obstacle has five numbers: 0, center, radius and 0
    /// for a disc, and 1 and two opposite corners for a block. `rule` is `random`, `better`,
    /// `ellipse` or `tight`, and each one adds a trick to the one before.
    #[wasm_bindgen(constructor)]
    pub fn new(
        size: &[f64],
        ends: &[f64],
        obstacles: &[f64],
        reach: f64,
        rule: &str,
        seed: u32,
    ) -> Result<Self, String> {
        let tricks = match rule {
            "random" => 0,
            "better" => 1,
            "ellipse" => 2,
            "tight" => 3,
            _ => return Err(format!("no rule is called {rule}")),
        };
        let numbers = size.iter().chain(ends).chain(obstacles).chain([&reach]);
        if numbers.clone().any(|x| !x.is_finite()) || reach <= 0.0 {
            return Err("all sizes must be numbers".to_string());
        }
        let (&[width, height], &[a, b, c, d]) = (size, ends) else {
            return Err("a room needs a width, a height, a start and a goal".to_string());
        };
        let inside = |x: f64, y: f64| (0.0..=width).contains(&x) && (0.0..=height).contains(&y);
        if !inside(a, b) || !inside(c, d) {
            return Err("start and goal must be in the room".to_string());
        }
        let (rows, _) = obstacles.as_chunks::<5>();
        let obstacles = rows.iter().map(|&[kind, a, b, c, d]| {
            if kind == 0.0 {
                Obstacle::Disc {
                    center: [a, b],
                    radius: c,
                }
            } else {
                Obstacle::Block {
                    min: [a.min(c), b.min(d)],
                    max: [a.max(c), b.max(d)],
                }
            }
        });
        let rule = Rule {
            reach,
            improve: tricks > 0,
            informed: tricks > 1,
            pull: tricks > 2,
        };
        let obstacles = obstacles.collect();
        Ok(Self {
            tree: Tree::new(
                [width, height],
                obstacles,
                [a, b],
                [c, d],
                rule,
                seed.into(),
            ),
        })
    }

    /// Tries so many random points.
    pub fn grow(&mut self, tries: usize) {
        self.tree.grow(tries);
    }

    #[wasm_bindgen(getter)]
    pub fn tries(&self) -> usize {
        self.tree.tries()
    }

    /// Length of the best way, or infinity.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> f64 {
        self.tree.length()
    }

    /// All points of the tree as pairs. The first one is the start, and the second one the goal.
    pub fn points(&self) -> Vec<f64> {
        self.tree.points().as_flattened().to_vec()
    }

    /// The number of the point before each point, or −1.
    pub fn parents(&self) -> Vec<i32> {
        let parents = self.tree.parents().iter();
        parents.map(|p| p.map_or(-1, |p| p as i32)).collect()
    }

    pub fn way(&self) -> Vec<f64> {
        self.tree.way().as_flattened().to_vec()
    }

    /// Center, half of the length and of the width, and angle, or nothing without a way.
    pub fn ellipse(&self) -> Vec<f64> {
        self.tree.ellipse().map_or(Vec::new(), |e| {
            vec![e.center[0], e.center[1], e.half[0], e.half[1], e.angle]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_grows_around_a_block() {
        let ends = [1.0, 5.0, 9.0, 5.0];
        let block = [1.0, 4.0, 0.0, 6.0, 8.0];
        let mut lengths = ["better", "ellipse", "tight"].map(|rule| {
            let mut tree = InformedTree::new(&[10.0; 2], &ends, &block, 1.0, rule, 1).unwrap();
            tree.grow(1500);
            assert_eq!(tree.points().len(), 2 * tree.parents().len());
            assert_eq!(tree.ellipse().len(), 5);
            tree.length()
        });
        let best = 2.0 * 3f64.hypot(3.0) + 2.0;
        lengths.sort_by(f64::total_cmp);
        assert!(
            lengths[0] >= best && lengths[2] < 1.05 * best,
            "{lengths:?}"
        );
    }

    #[test]
    fn wrong_input_is_an_error() {
        let new = |size: &[f64], ends: &[f64], reach, rule| {
            InformedTree::new(size, ends, &[], reach, rule, 1).is_err()
        };
        assert!(new(&[9.0], &[1.0; 4], 1.0, "better"));
        assert!(new(&[9.0; 2], &[1.0, 1.0, 10.0, 1.0], 1.0, "better"));
        assert!(new(&[9.0; 2], &[1.0; 4], 0.0, "better"));
        assert!(new(&[9.0; 2], &[1.0; 4], 1.0, "best"));
    }
}
