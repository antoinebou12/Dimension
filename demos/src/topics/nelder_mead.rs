//! Bindings of `algorithms::optimization::nelder_mead` for the page about Nelder and Mead.

use super::newton::landscape;
use algorithms::optimization::landscape::Landscape;
use algorithms::optimization::nelder_mead::{Move, NelderMead, Plan, Step, around, plan};
use wasm_bindgen::prelude::*;

/// A walk of a triangle in a landscape.
#[wasm_bindgen]
pub struct TriangleWalk {
    landscape: Landscape,
    /// Each step, and how often the search had asked for a height before it.
    steps: Vec<(Step<2>, usize)>,
    /// The triangle at the end, and how often the search asked in total.
    end: ([f64; 9], usize),
}

/// The corners of a triangle around a place: the place itself, and one to the right and one above it.
#[wasm_bindgen(js_name = triangleAround)]
pub fn triangle_around(x: f64, y: f64, distance: f64) -> Vec<f64> {
    around([x, y], distance).into_flattened()
}

/// What to do after the highest corner was mirrored, from the height there and the heights of all
/// corners: 0 to go further, 1 to take it, 2 to go half of the way, and 3 to try a place inside.
#[wasm_bindgen(js_name = trianglePlan)]
pub fn triangle_plan(mirrored: f64, lowest: f64, second: f64, highest: f64) -> u8 {
    match plan(mirrored, [lowest, second, highest]) {
        Plan::Further => 0,
        Plan::Take => 1,
        Plan::HalfWay => 2,
        Plan::Inside => 3,
    }
}

#[wasm_bindgen]
impl TriangleWalk {
    /// Starts with three corners, given as x and y. The walk ends after `most` steps, or if the
    /// triangle is smaller than `size`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, corners: &[f64], most: usize, size: f64) -> Result<Self, String> {
        let landscape = landscape(name, 1.0)?;
        let (places, rest) = corners.as_chunks::<2>();
        if places.len() != 3 || !rest.is_empty() || !corners.iter().all(|v| v.is_finite()) {
            return Err("a triangle has three corners with two numbers each".into());
        }
        let mut search = NelderMead::new(|p| landscape.at(p).value, places.to_vec());
        let mut steps = Vec::new();
        while steps.len() < most.min(2000) && search.size() > size {
            let asked = search.evaluations();
            steps.push((search.step(), asked));
        }
        let mut end = [0.0; 9];
        for (numbers, corner) in end.as_chunks_mut::<3>().0.iter_mut().zip(search.corners()) {
            *numbers = [corner.place[0], corner.place[1], corner.height];
        }
        Ok(Self {
            landscape,
            steps,
            end: (end, search.evaluations()),
        })
    }

    /// Triangles, one more than there are steps. Each one has x, y and height of its corners, the
    /// lowest first, then the distance of the lowest corner to the closest valley, and how often the
    /// search has asked for a height so far.
    pub fn triangles(&self) -> Vec<f64> {
        let before = self.steps.iter().map(|(step, asked)| {
            let corner = |i: usize| {
                let corner = step.before[i];
                [corner.place[0], corner.place[1], corner.height]
            };
            let [a, b, c] = [corner(0), corner(1), corner(2)];
            (
                [a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]],
                *asked,
            )
        });
        before
            .chain([self.end])
            .flat_map(|(corners, asked)| {
                let far = self.landscape.distance([corners[0], corners[1]]);
                corners.into_iter().chain([far, asked as f64])
            })
            .collect()
    }

    /// For each step: the middle of both lower corners, the mirrored place with its height, the
    /// second place with its height or no numbers, and the change: 0 mirrored, 1 stretched, 2 half
    /// of the way, 3 inside, and 4 all corners.
    pub fn moves(&self) -> Vec<f64> {
        let numbers = self.steps.iter().flat_map(|(step, _)| {
            let second = step
                .second
                .map_or([f64::NAN; 3], |c| [c.place[0], c.place[1], c.height]);
            let change = match step.change {
                Move::Reflect => 0.0,
                Move::Expand => 1.0,
                Move::ContractOutside => 2.0,
                Move::ContractInside => 3.0,
                Move::Shrink => 4.0,
            };
            [
                step.middle[0],
                step.middle[1],
                step.mirrored.place[0],
                step.mirrored.place[1],
                step.mirrored.height,
                second[0],
                second[1],
                second[2],
                change,
            ]
        });
        numbers.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_start_of_the_page_arrives() {
        for name in ["banana", "rosenbrock", "four", "hills", "pass"] {
            for x in [-1.8, 0.0, 1.3] {
                for y in [-0.3, 0.0, 2.2] {
                    let corners = triangle_around(x, y, 0.6);
                    let walk = TriangleWalk::new(name, &corners, 500, 1e-6).unwrap();
                    let triangles = walk.triangles();
                    assert_eq!(triangles.len() / 11, walk.moves().len() / 9 + 1);
                    assert!(triangles[triangles.len() - 2] < 1e-4, "{name} {x} {y}");
                    assert!(triangles.iter().all(|v| v.is_finite()));
                }
            }
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        let corners = triangle_around(0.0, 0.0, 1.0);
        assert!(TriangleWalk::new("moon", &corners, 10, 1e-6).is_err());
        assert!(TriangleWalk::new("hills", &corners[..5], 10, 1e-6).is_err());
        assert!(TriangleWalk::new("hills", &[f64::NAN; 6], 10, 1e-6).is_err());
        assert_eq!(
            [0.5, 1.5, 2.5, 3.5].map(|h| triangle_plan(h, 1.0, 2.0, 3.0)),
            [0, 1, 2, 3]
        );
    }
}
