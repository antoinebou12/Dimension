//! Bindings of `algorithms::optimization::pgs` for the page about projected Gauss-Seidel.

use algorithms::optimization::pgs::{Bounded, stack};
use wasm_bindgen::prelude::*;

/// A bowl with walls, or a stack of boxes, and one search in it.
#[wasm_bindgen]
pub struct BoundedLab {
    bowl: Bounded,
    place: Vec<f64>,
}

#[wasm_bindgen]
impl BoundedLab {
    /// The bowl `½ x · A x − b · x` with a limit on both sides of each unknown.
    #[wasm_bindgen(constructor)]
    pub fn new(
        table: Vec<f64>,
        goal: Vec<f64>,
        low: Vec<f64>,
        high: Vec<f64>,
    ) -> Result<Self, String> {
        let bowl = Bounded::new(table, goal, low, high).map_err(|e| e.to_string())?;
        let place = vec![0.0; bowl.size()];
        Ok(Self { bowl, place })
    }

    /// The forces between boxes in a stack. Each box can also be pulled up.
    pub fn stack(masses: &[f64], lifts: &[f64]) -> Result<Self, String> {
        let bowl = stack(masses, lifts).map_err(|e| e.to_string())?;
        let place = vec![0.0; bowl.size()];
        Ok(Self { bowl, place })
    }

    #[wasm_bindgen(js_name = setPlace)]
    pub fn set_place(&mut self, place: &[f64]) {
        if place.len() == self.place.len() {
            self.place.copy_from_slice(place);
        }
    }

    pub fn place(&self) -> Vec<f64> {
        self.place.clone()
    }

    /// Moves one unknown to its best value.
    pub fn relax(&mut self, unknown: usize, overshoot: f64) {
        if unknown < self.place.len() {
            self.bowl.relax(&mut self.place, unknown, overshoot);
        }
    }

    /// One pass over all unknowns, from the first or from the last one.
    pub fn sweep(&mut self, backwards: bool, overshoot: f64) {
        let all = 0..self.bowl.size();
        if backwards {
            self.bowl.sweep(&mut self.place, all.rev(), overshoot);
        } else {
            self.bowl.sweep(&mut self.place, all, overshoot);
        }
    }

    /// Moves all unknowns at the same time.
    #[wasm_bindgen(js_name = moveAll)]
    pub fn move_all(&mut self) {
        self.bowl.move_all(&mut self.place);
    }

    /// The furthest that an unknown still wants to move.
    pub fn error(&self) -> f64 {
        self.bowl.error(&self.place)
    }

    /// The solution, from as many sweeps as it needs. The search stays where it is.
    pub fn solution(&self) -> Vec<f64> {
        let mut place = self.place.clone();
        self.bowl.solve(&mut place, 1e-12, 200_000);
        place
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_ends_at_the_solution() {
        let table = vec![2.0, 1.0, 1.0, 2.0];
        let free = vec![f64::INFINITY; 2];
        let mut lab = BoundedLab::new(table, vec![1.0, -4.0], vec![0.0; 2], free).unwrap();
        assert_eq!(lab.solution(), [0.5, 0.0]);
        assert_eq!(lab.place(), [0.0, 0.0]);
        lab.set_place(&[3.0, 3.0]);
        lab.relax(9, 1.0);
        lab.relax(1, 1.0);
        assert_eq!(lab.place(), [3.0, 0.0]);
        lab.sweep(true, 1.0);
        assert_eq!(lab.error(), 0.0);
        assert!(BoundedLab::new(vec![1.0], vec![], vec![], vec![]).is_err());
    }

    #[test]
    fn the_ground_carries_the_whole_stack() {
        let mut lab = BoundedLab::stack(&[1.0, 2.0, 3.0], &[0.0; 3]).unwrap();
        let solution = lab.solution();
        for (force, expected) in solution.iter().zip([6.0, 5.0, 3.0]) {
            assert!((force - expected).abs() < 1e-9);
        }
        lab.move_all();
        assert!(lab.error() > 0.1);
        assert!(BoundedLab::stack(&[1.0], &[]).is_err());
    }
}
