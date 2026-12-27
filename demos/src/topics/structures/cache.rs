//! Loops in a simulated cache and in real memory.

use super::{unknown, within};
use algorithms::more_statistic::Pcg32;
use algorithms::structures::cache::{self, Cache};
use wasm_bindgen::prelude::*;

/// Bytes of a line, which has 8 numbers.
const LINE: usize = 64;
/// How many numbers an object has. A loop reads one of them.
const FIELDS: usize = 8;
/// Width and height of the blocks of a matrix product.
const BLOCK: usize = 4;
/// The most items that a loop goes through before it stops.
const MOST: usize = 100_000;

/// A loop with everything that it needs.
struct Loop {
    name: String,
    size: usize,
    /// The links of a list, if the loop follows one.
    next: Vec<u32>,
    /// How many rows of a matrix product to compute.
    rows: usize,
}

impl Loop {
    fn new(name: &str, size: u32) -> Result<Self, String> {
        let most = match name {
            "rows" | "columns" => 1024,
            "byColumns" | "byRows" | "inBlocks" => 512,
            "array" | "arrays" | "structs" | "list" => 1 << 20,
            _ => return unknown("loop", name),
        };
        let size = within("the size", size, 1..=most)?;
        let next = if name == "list" {
            cache::random_list(size as u32, &mut Pcg32::new(1))
        } else {
            Vec::new()
        };
        Ok(Self {
            name: name.into(),
            size,
            next,
            // A few rows are enough to see how a large product behaves.
            rows: match name {
                _ if size <= 16 => size,
                "inBlocks" => BLOCK,
                _ => 1,
            },
        })
    }

    /// How many numbers of 8 bytes the loop needs.
    fn memory(&self) -> usize {
        match self.name.as_str() {
            "rows" | "columns" => self.size * self.size,
            "structs" => FIELDS * self.size,
            "list" => 2 * self.size,
            "array" | "arrays" => self.size,
            _ => 3 * self.size * self.size,
        }
    }

    fn run(&self, touch: &mut impl FnMut(usize)) {
        let n = self.size;
        match self.name.as_str() {
            "rows" => cache::rows(n, touch),
            "columns" => cache::columns(n, touch),
            "byColumns" => cache::multiply_by_columns(n, self.rows, touch),
            "byRows" => cache::multiply_by_rows(n, self.rows, touch),
            "inBlocks" => cache::multiply_in_blocks(n, self.rows, BLOCK, touch),
            "structs" => cache::every(FIELDS, n.min(MOST), touch),
            "list" => cache::follow(&self.next, n.min(MOST), touch),
            _ => cache::every(1, n.min(MOST), touch),
        }
    }
}

/// Every step of a loop in an empty cache, as three numbers: the number in memory that it reads, 1
/// for a hit or 0 for a miss, and the place in the cache.
#[wasm_bindgen(js_name = cacheTrace)]
pub fn cache_trace(name: &str, size: u32, sets: u32, ways: u32) -> Result<Vec<u32>, String> {
    let sets = within("the sets", sets, 1..=1024)?;
    let ways = within("the ways", ways, 1..=64)?;
    let mut cache = Cache::new(sets, ways, LINE);
    let mut trace = Vec::new();
    Loop::new(name, size)?.run(&mut |number| {
        let access = cache.read(8 * number);
        trace.extend([number as u32, u32::from(access.hit), access.place as u32]);
    });
    Ok(trace)
}

/// Share of misses in a cache with 32 KB, lines of 64 bytes and 8 ways. A loop with less than 1 MB
/// runs twice, and only the second round counts.
#[wasm_bindgen(js_name = cacheMissRate)]
pub fn cache_miss_rate(name: &str, size: u32) -> Result<f64, String> {
    let run = Loop::new(name, size)?;
    let mut cache = Cache::new(64, 8, LINE);
    let rounds = if 8 * run.memory() < 1 << 20 { 2 } else { 1 };
    for _ in 0..rounds {
        cache.reset_counts();
        run.run(&mut |number| {
            cache.read(8 * number);
        });
    }
    Ok(cache.miss_rate())
}

/// Runs a loop in real memory, so that JavaScript can measure the time.
#[wasm_bindgen]
pub struct LoopTimer {
    run: Loop,
    memory: Vec<u64>,
}

#[wasm_bindgen]
impl LoopTimer {
    /// Makes room for the numbers and fills them.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, size: u32) -> Result<Self, String> {
        let run = Loop::new(name, size)?;
        let memory = (0..run.memory()).map(|i| i as u64 % 7).collect();
        Ok(Self { run, memory })
    }

    /// How many numbers one round reads.
    pub fn reads(&self) -> u32 {
        let mut count = 0;
        self.run.run(&mut |_| count += 1);
        count
    }

    /// Reads all numbers in the order of the loop, as often as asked, and returns their sum.
    pub fn run(&self, times: u32) -> f64 {
        let memory = self.memory.as_slice();
        let mut sum = 0;
        for _ in 0..times {
            self.run.run(&mut |number| sum += memory[number]);
        }
        sum as f64
    }
}
