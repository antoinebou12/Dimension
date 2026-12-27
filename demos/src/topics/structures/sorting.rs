//! Sorting: the steps of each algorithm, and its speed.

use super::{unknown, within};
use algorithms::more_statistic::Pcg32;
use algorithms::structures::sorting::{self, Method, Step};
use wasm_bindgen::prelude::*;

/// A list to sort: `random`, `sorted`, `reversed` or `few` different numbers. All are below 2¹⁶.
#[wasm_bindgen(js_name = sortInput)]
pub fn sort_input(order: &str, count: u32, seed: u32) -> Result<Vec<u32>, String> {
    let count = within("the count", count, 1..=1 << 20)? as u32;
    let mut random = Pcg32::new(seed.into());
    let ramp = |i: u32| ((u64::from(i) + 1) * 65_535 / u64::from(count)) as u32;
    let mut list: Vec<u32> = (0..count).map(ramp).collect();
    match order {
        "sorted" => {}
        "reversed" => list.reverse(),
        "random" => random.shuffle(&mut list),
        "few" => list.fill_with(|| 13_107 * (1 + random.below(5))),
        _ => return unknown("order", order),
    }
    Ok(list)
}

fn method(name: &str) -> Result<Method, String> {
    Ok(match name {
        "insertion" => Method::Insertion,
        "heap" => Method::Heap,
        "merge" => Method::Merge,
        "quick" => Method::Quick,
        "radix" => Method::Radix,
        _ => return unknown("algorithm", name),
    })
}

/// Every step of an algorithm, as three numbers: `0, a, b` compares two places, and `1, a, item`
/// puts an item at a place.
#[wasm_bindgen(js_name = sortSteps)]
pub fn sort_steps(name: &str, list: &[u32]) -> Result<Vec<u32>, String> {
    within("the count", list.len() as u32, 0..=1000)?;
    let mut steps = Vec::new();
    let mut items = list.to_vec();
    sorting::sort_watched(method(name)?, &mut items, &mut |step| {
        steps.extend(match step {
            Step::Compare(a, b) => [0, a as u32, b as u32],
            Step::Write(place, item) => [1, place as u32, item],
        });
    });
    Ok(steps)
}

/// Sorts the same list again and again, so that JavaScript can measure the time.
#[wasm_bindgen]
pub struct SortTimer {
    list: Vec<u32>,
    items: Vec<u32>,
    buffer: Vec<u32>,
}

#[wasm_bindgen]
impl SortTimer {
    /// Takes the list, for example from `sortInput`.
    #[wasm_bindgen(constructor)]
    pub fn new(list: Vec<u32>) -> Self {
        Self {
            items: list.clone(),
            list,
            buffer: Vec::new(),
        }
    }

    /// Sorts the list `times` times. `standard` is the one from the standard library of Rust.
    pub fn run(&mut self, name: &str, times: u32) -> Result<(), String> {
        for _ in 0..times {
            self.items.copy_from_slice(&self.list);
            match name {
                "insertion" => sorting::insertion_sort(&mut self.items),
                "heap" => sorting::heapsort(&mut self.items),
                "merge" => sorting::merge_sort(&mut self.items, &mut self.buffer),
                "quick" => sorting::quicksort(&mut self.items),
                "radix" => sorting::radix_sort(&mut self.items, &mut self.buffer),
                "standard" => self.items.sort_unstable(),
                _ => return unknown("algorithm", name),
            }
        }
        Ok(())
    }
}
