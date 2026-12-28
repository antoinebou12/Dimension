//! Hash tables, Bloom filters, and how well a hash mixes the bits.

use super::{unknown, within};
use algorithms::more_statistic::Pcg32;
use algorithms::structures::bloom_filter::BloomFilter;
use algorithms::structures::hash_table::{HashTable, Probing, Step};
use algorithms::structures::hashing;
use wasm_bindgen::prelude::*;

fn mix(key: &u32) -> u64 {
    hashing::mix(u64::from(*key))
}

fn probing(robin_hood: bool) -> Probing {
    if robin_hood {
        Probing::RobinHood
    } else {
        Probing::Linear
    }
}

/// A table of numbers that shows its slots.
#[wasm_bindgen]
pub struct SlotTable {
    table: HashTable<u32, ()>,
}

#[wasm_bindgen]
impl SlotTable {
    /// An empty table. The number of slots must be a power of two.
    #[wasm_bindgen(constructor)]
    pub fn new(slots: u32, robin_hood: bool) -> Result<Self, String> {
        let slots = within("the slots", slots, 8..=1024)?;
        let table = HashTable::with_slots(slots, mix, probing(robin_hood));
        Ok(Self { table })
    }

    /// Adds a number and returns three numbers for each slot on the way: the slot, the number that
    /// looks for a place, and what it does there: 0 goes on, 1 takes the slot, 2 stays.
    pub fn insert(&mut self, key: u32) -> Result<Vec<u32>, String> {
        if 8 * (self.table.len() + 1) > 7 * self.table.slots() {
            return Err("the table is full".into());
        }
        let mut steps = Vec::new();
        self.table.insert_watched(key, (), &mut |slot, key, step| {
            let step = match step {
                Step::Next => 0,
                Step::Swap => 1,
                Step::Stay => 2,
            };
            steps.extend([slot as u32, *key, step]);
        });
        Ok(steps)
    }

    /// Removes a number. Returns whether it was there.
    pub fn remove(&mut self, key: u32) -> bool {
        self.table.remove(&key).is_some()
    }

    /// The slots that a search looks at.
    pub fn visited(&self, key: u32) -> Vec<u32> {
        self.table.visited(&key).map(|slot| slot as u32).collect()
    }

    /// Two numbers for each slot: the key in it plus 1, or 0, and its distance from home.
    pub fn slots(&self) -> Vec<u32> {
        let show = |slot| match self.table.slot(slot) {
            Some((key, away)) => [key + 1, away as u32],
            None => [0, 0],
        };
        (0..self.table.slots()).flat_map(show).collect()
    }

    /// Number of keys.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.table.len()
    }
}

/// Fills a table with 4096 slots up to a percentage. Returns the average and the largest distance
/// from home, and how many slots a search looks at on average for a key that is not there.
#[wasm_bindgen(js_name = probeLengths)]
pub fn probe_lengths(robin_hood: bool, percent: u32) -> Result<Vec<f64>, String> {
    const SLOTS: usize = 4096;
    let count = SLOTS * within("the percentage", percent, 1..=87)? / 100;
    let mut random = Pcg32::new(1);
    let mut table = HashTable::with_slots(SLOTS, mix, probing(robin_hood));
    while table.len() < count {
        table.insert(random.next_u32(), ());
    }
    let away = (0..SLOTS).filter_map(|slot| Some(table.slot(slot)?.1 as f64));
    let sum: f64 = away.clone().sum();
    let missing = (0..2000).map(|_| table.visited(&random.next_u32()).count() as f64);
    Ok(vec![
        sum / count as f64,
        away.fold(0.0, f64::max),
        missing.sum::<f64>() / 2000.0,
    ])
}

/// A small Bloom filter for words.
#[wasm_bindgen]
pub struct WordFilter {
    filter: BloomFilter,
}

#[wasm_bindgen]
impl WordFilter {
    /// An empty filter.
    #[wasm_bindgen(constructor)]
    pub fn new(bits: u32, hashes: u32) -> Result<Self, String> {
        let bits = within("the bits", bits, 1..=1 << 20)?;
        let hashes = within("the hashes", hashes, 1..=32)? as u32;
        let filter = BloomFilter::new(bits, hashes);
        Ok(Self { filter })
    }

    /// Adds a word.
    pub fn insert(&mut self, word: &str) {
        self.filter.insert(word.as_bytes());
    }

    /// Whether the word is maybe in the set.
    pub fn contains(&self, word: &str) -> bool {
        self.filter.contains(word.as_bytes())
    }

    /// The bits that belong to a word.
    pub fn places(&self, word: &str) -> Vec<u32> {
        let places = self.filter.places(word.as_bytes());
        places.map(|place| place as u32).collect()
    }

    /// All bits, as 0 and 1.
    pub fn bits(&self) -> Vec<u8> {
        let bit = |place| u8::from(self.filter.bit(place));
        (0..self.filter.bits()).map(bit).collect()
    }

    /// Share of false alarms: measured with 20 000 words that are not in the filter, and from the
    /// formula for a filter with this number of words.
    pub fn alarms(&self, words: u32) -> Vec<f64> {
        let asked = 20_000;
        let alarms = (0..asked).filter(|i| self.contains(&format!("other {i}")));
        vec![
            alarms.count() as f64 / f64::from(asked),
            self.filter.false_alarms(words as usize),
        ]
    }
}

/// The result of `alarms` for a filter with so many words.
#[wasm_bindgen(js_name = bloomFalseAlarms)]
pub fn bloom_false_alarms(bits: u32, hashes: u32, words: u32) -> Result<Vec<f64>, String> {
    within("the words", words, 0..=100_000)?;
    let mut filter = WordFilter::new(bits, hashes)?;
    for i in 0..words {
        filter.insert(&format!("word {i}"));
    }
    Ok(filter.alarms(words))
}

/// The hashes `multiply` (only one multiplication), `fnv` and `mix`.
fn hash(name: &str) -> Result<fn(u64) -> u64, String> {
    Ok(match name {
        "multiply" => |x| x.wrapping_mul(0x9e37_79b9_7f4a_7c15),
        "fnv" => |x| hashing::fnv1a(&x.to_le_bytes()),
        "mix" => hashing::mix,
        _ => return unknown("hash", name),
    })
}

/// The 64 bits of the hash of a number, from the lowest to the highest.
#[wasm_bindgen(js_name = hashBits)]
pub fn hash_bits(name: &str, number: u32) -> Result<Vec<u8>, String> {
    let hash = hash(name)?(number.into());
    Ok((0..64).map(|bit| (hash >> bit) as u8 & 1).collect())
}

/// For each of the 64 bits of the input, how often each of the 64 bits of the output changes with
/// it.
#[wasm_bindgen(js_name = hashAvalanche)]
pub fn hash_avalanche(name: &str, samples: u32) -> Result<Vec<f32>, String> {
    let samples = within("the samples", samples, 1..=10_000)? as u32;
    Ok(hashing::avalanche(hash(name)?, samples, &mut Pcg32::new(1)))
}
