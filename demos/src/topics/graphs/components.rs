//! Bindings of `algorithms::graphs::components`.

use algorithms::graphs::components::{Step, order, plan, strong_watched};
use wasm_bindgen::prelude::*;

/// Walks through a graph with one-way links. Each step starts with its kind: 0 with a new place and
/// the one before it plus 1 (or 0), 1 with both ends of a link to a place that is already known,
/// and 2 with the size of a complete group and its members.
#[wasm_bindgen(js_name = strongSteps)]
pub fn strong_steps(places: usize, links: &[u32]) -> Result<Vec<u32>, String> {
    let graph = super::one_way(places, links)?;
    let mut steps = Vec::new();
    strong_watched(&graph, |step| match step {
        Step::Enter { place, from } => steps.extend([0, place, from.map_or(0, |from| from + 1)]),
        Step::Known { from, to } => steps.extend([1, from, to]),
        Step::Group(members) => {
            steps.extend([2, members.len()]);
            steps.extend(members);
        }
    });
    Ok(super::small(steps))
}

/// Plans tasks. Returns the earliest start of each one, then how long each one can wait, and then
/// the end of everything. If tasks wait for each other in a circle, there is no plan, and the list
/// is empty.
#[wasm_bindgen(js_name = taskPlan)]
pub fn task_plan(links: &[u32], durations: &[f64]) -> Result<Vec<f64>, String> {
    let graph = super::one_way(durations.len(), links)?;
    if !durations.iter().all(|d| d.is_finite() && *d >= 0.0) {
        return Err("a task cannot take less than no time".to_string());
    }
    Ok(plan(&graph, durations).map_or(Vec::new(), |plan| {
        let end = [plan.end];
        plan.start
            .into_iter()
            .chain(plan.slack)
            .chain(end)
            .collect()
    }))
}

/// The tasks of a circle in which each one waits for the one before it, or nothing if there is none.
#[wasm_bindgen(js_name = taskCircle)]
pub fn task_circle(places: usize, links: &[u32]) -> Result<Vec<u32>, String> {
    let circle = order(&super::one_way(places, links)?).err();
    Ok(super::small(circle.unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_tell_about_each_group() {
        let steps = strong_steps(3, &[0, 1, 1, 0, 1, 2]).unwrap();
        assert_eq!(
            steps,
            [0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 2, 2, 2, 1, 2, 2, 2, 0, 1]
        );
    }

    #[test]
    fn a_plan_or_a_circle() {
        assert_eq!(
            task_plan(&[0, 1], &[2.0, 3.0]).unwrap(),
            [0.0, 2.0, 0.0, 0.0, 5.0]
        );
        assert!(task_circle(2, &[0, 1]).unwrap().is_empty());
        let circle = [0, 1, 1, 2, 2, 1];
        assert!(task_plan(&circle, &[1.0; 3]).unwrap().is_empty());
        let mut found = task_circle(3, &circle).unwrap();
        found.sort_unstable();
        assert_eq!(found, [1, 2]);
        assert!(task_plan(&[0, 5], &[1.0]).is_err() && task_plan(&[], &[-1.0]).is_err());
        assert!(strong_steps(2, &[0]).is_err());
    }
}
