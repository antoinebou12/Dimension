//! Bindings of `algorithms::optimization::conjugate_gradient` for the page about it.

use algorithms::optimization::conjugate_gradient::{
    ConjugateGradient, Step, compare_linear_solvers, leftover, promise, steepest_step,
};
use algorithms::statistic::Pcg32;
use algorithms::statistic::distributions::normal;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Two searches in the bowl `½ x · A x − b · x` with two unknowns. `table` is `A`, row by row.
/// Returns the places of the walk straight downhill, or of conjugate gradient, as x and y.
#[wasm_bindgen(js_name = bowlSearch)]
pub fn bowl_search(
    table: &[f64],
    goal: &[f64],
    start: &[f64],
    conjugate: bool,
    steps: u32,
) -> Result<Vec<f64>, String> {
    let (&[a, b, c, d], &[_, _], &[x, y]) = (table, goal, start) else {
        return Err("a bowl with two unknowns is needed".into());
    };
    let map = |x: &[f64], out: &mut [f64]| {
        out[0] = a * x[0] + b * x[1];
        out[1] = c * x[0] + d * x[1];
    };
    let mut places = vec![x, y];
    let mut search = ConjugateGradient::new(map, goal, vec![x, y]);
    let mut downhill = [x, y];
    for _ in 0..steps.min(10_000) {
        if conjugate {
            search.step(map).map_err(|e| e.to_string())?;
            places.extend(search.place());
        } else {
            steepest_step(map, goal, &mut downhill).map_err(|e| e.to_string())?;
            places.extend(downhill);
        }
    }
    Ok(places)
}

/// Both searches in a bowl with many unknowns, which is only stretched along its axes.
#[wasm_bindgen]
pub struct CurvatureLab {
    curvatures: Vec<f64>,
    /// The bottom of the bowl. The searches start at 0.
    bottom: Vec<f64>,
    goal: Vec<f64>,
    search: ConjugateGradient,
    steps: Vec<Step>,
    downhill: Vec<f64>,
}

fn stretch(curvatures: &[f64]) -> impl Fn(&[f64], &mut [f64]) + Copy {
    move |x, out| {
        for ((out, x), curvature) in out.iter_mut().zip(x).zip(curvatures) {
            *out = curvature * x;
        }
    }
}

#[wasm_bindgen]
impl CurvatureLab {
    /// One unknown for each curvature.
    #[wasm_bindgen(constructor)]
    pub fn new(curvatures: Vec<f64>, seed: u32) -> Result<Self, String> {
        if curvatures.is_empty() || curvatures.iter().any(|c| !c.is_finite() || *c <= 0.0) {
            return Err("each curvature must be above 0".into());
        }
        let mut random = Pcg32::new(seed.into());
        let bottom: Vec<f64> = curvatures
            .iter()
            .map(|_| normal(&mut random, 0.0, 1.0))
            .collect();
        let goal: Vec<f64> = bottom.iter().zip(&curvatures).map(|(x, c)| x * c).collect();
        let start = vec![0.0; curvatures.len()];
        Ok(Self {
            search: ConjugateGradient::new(stretch(&curvatures), &goal, start.clone()),
            curvatures,
            bottom,
            goal,
            steps: Vec::new(),
            downhill: start,
        })
    }

    /// One step of both searches.
    pub fn step(&mut self) -> Result<(), String> {
        let map = stretch(&self.curvatures);
        self.steps
            .push(self.search.step(map).map_err(|e| e.to_string())?);
        steepest_step(map, &self.goal, &mut self.downhill).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The height above the bottom that is left, as a share of the first one: with conjugate
    /// gradient, straight downhill, and at most with conjugate gradient.
    pub fn heights(&self) -> Vec<f64> {
        let height = |place: &[f64]| -> f64 {
            let parts = place.iter().zip(&self.bottom).zip(&self.curvatures);
            parts.map(|((x, b), c)| c * (x - b) * (x - b)).sum()
        };
        let first = height(&vec![0.0; self.bottom.len()]);
        let least = self
            .curvatures
            .iter()
            .copied()
            .fold(f64::INFINITY, f64::min);
        let most = self.curvatures.iter().copied().fold(0.0, f64::max);
        vec![
            height(self.search.place()) / first,
            height(&self.downhill) / first,
            promise(most / least, self.steps.len() as i32),
        ]
    }

    /// What is left of the error along directions with these curvatures.
    pub fn leftovers(&self, curvatures: &[f64]) -> Vec<f64> {
        curvatures
            .iter()
            .map(|c| leftover(&self.steps, *c))
            .collect()
    }
}

/// Compares Steepest Descent, CG, Jacobi PCG, and Conjugate Residual and returns JSON.
#[wasm_bindgen(js_name = linearSolversCompareJson)]
#[must_use]
pub fn linear_solvers_compare_json(kind: &str, size: usize, max_iters: usize) -> String {
    let report = compare_linear_solvers(kind, size, max_iters);
    let mut out = String::with_capacity(4096);
    let _ = write!(
        out,
        "{{\"kind\":\"{}\",\"size\":{},\"traces\":[",
        report.kind, report.size
    );
    for (ti, t) in report.traces.iter().enumerate() {
        if ti > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"name\":\"{}\",\"diverged\":{},\"iters\":{},\"residuals\":[",
            t.name, t.diverged, t.iters
        );
        for (i, r) in t.residuals.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{r:.4e}");
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_unknowns_need_two_steps() {
        let (table, goal) = ([4.0, 1.0, 1.0, 3.0], [1.0, 2.0]);
        let search = |conjugate| bowl_search(&table, &goal, &[2.0, 1.0], conjugate, 2).unwrap();
        let places = search(true);
        assert_eq!(places.len(), 6);
        assert!((places[4] - 1.0 / 11.0).abs() < 1e-12);
        assert!((places[5] - 7.0 / 11.0).abs() < 1e-12);
        let places = search(false);
        assert!((places[4] - 1.0 / 11.0).abs() > 1e-3);
        assert!(bowl_search(&table, &goal, &[0.0], true, 1).is_err());
        assert!(bowl_search(&[1.0, 0.0, 0.0, -1.0], &goal, &[0.0, 0.0], true, 9).is_err());
    }

    #[test]
    fn three_groups_need_three_steps() {
        let curvatures = [1.0, 1.0, 5.0, 5.0, 9.0, 9.0, 9.0].to_vec();
        let mut lab = CurvatureLab::new(curvatures, 1).unwrap();
        for _ in 0..3 {
            let [own, downhill, most] = lab.heights()[..] else {
                panic!("three heights")
            };
            assert!(own <= downhill && own <= most * (1.0 + 1e-9));
            lab.step().unwrap();
        }
        assert!(lab.heights()[0] < 1e-20);
        assert!(
            lab.leftovers(&[1.0, 5.0, 9.0])
                .iter()
                .all(|x| x.abs() < 1e-10)
        );
        assert!(CurvatureLab::new(vec![1.0, 0.0], 1).is_err());
    }
}
