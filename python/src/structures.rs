use crate::convert::{invalid, require};
use algorithms::structures::b_plus_tree::BPlusTree;
use algorithms::structures::bloom_filter::BloomFilter;
use algorithms::structures::compression::{self, huffman, lz77, run_length};
use algorithms::structures::{hashing, morton, sorting, string_search};
use pyo3::prelude::*;

/// Data structures, and the algorithms that work on them.
#[pymodule]
pub mod structures {
    use super::*;

    /// The Morton code of a place in 2D: one number, so that neighbors stay close in memory.
    #[pyfunction]
    fn morton_encode(x: u32, y: u32) -> u64 {
        morton::encode_2d(x, y)
    }

    /// The place (x, y) that has this Morton code.
    #[pyfunction]
    fn morton_decode(code: u64) -> (u32, u32) {
        morton::decode_2d(code)
    }

    /// The position of a cell along the Hilbert curve through a square of 2 ** bits cells per side.
    #[pyfunction]
    fn hilbert_encode(x: u32, y: u32, bits: u32) -> PyResult<u64> {
        require(bits <= 32, "bits must be at most 32")?;
        require(
            u64::from(x | y) >> bits == 0,
            "the cell is outside of the square",
        )?;
        Ok(morton::hilbert_encode(x, y, bits))
    }

    /// The cell (x, y) at a position of the Hilbert curve.
    #[pyfunction]
    fn hilbert_decode(position: u64, bits: u32) -> PyResult<(u32, u32)> {
        require(bits <= 32, "bits must be at most 32")?;
        Ok(morton::hilbert_decode(position, bits))
    }

    /// Writes repeated bytes as a number and one byte.
    #[pyfunction]
    fn run_length_encode(data: &[u8]) -> Vec<u8> {
        run_length::encode(data)
    }

    /// The bytes before `run_length_encode`.
    #[pyfunction]
    fn run_length_decode(data: &[u8]) -> PyResult<Vec<u8>> {
        run_length::decode(data).map_err(invalid)
    }

    /// Gives frequent bytes short codes.
    #[pyfunction]
    fn huffman_encode(data: &[u8]) -> Vec<u8> {
        huffman::encode(data)
    }

    /// The bytes before `huffman_encode`.
    #[pyfunction]
    fn huffman_decode(data: &[u8]) -> PyResult<Vec<u8>> {
        huffman::decode(data).map_err(invalid)
    }

    /// Writes text that came before as a distance and a length.
    #[pyfunction]
    fn lz77_encode(data: &[u8]) -> Vec<u8> {
        lz77::encode(data)
    }

    /// The bytes before `lz77_encode`.
    #[pyfunction]
    fn lz77_decode(data: &[u8]) -> PyResult<Vec<u8>> {
        lz77::decode(data).map_err(invalid)
    }

    /// Bits per byte that a code for single bytes needs at least (Shannon).
    #[pyfunction]
    fn entropy(data: &[u8]) -> f64 {
        compression::entropy(&compression::count_bytes(data))
    }

    /// Where a word starts in a text, or None (Horspool). Both are bytes.
    #[pyfunction]
    fn find(text: &[u8], word: &[u8]) -> Option<usize> {
        string_search::horspool(text, word)
    }

    /// Sorts whole numbers from 0 to 2 ** 32 - 1 without comparing them.
    #[pyfunction]
    fn radix_sort(mut items: Vec<u32>) -> Vec<u32> {
        sorting::radix_sort(&mut items, &mut Vec::new());
        items
    }

    /// The FNV-1a hash of some bytes. Fast and simple, but not safe against attackers.
    #[pyfunction]
    fn fnv1a(data: &[u8]) -> u64 {
        hashing::fnv1a(data)
    }

    /// Remembers which words it has seen, in a few bits per word. It never forgets a word, but it
    /// sometimes says yes to a new one.
    #[pyclass(name = "BloomFilter")]
    struct PyBloomFilter(BloomFilter);

    #[pymethods]
    impl PyBloomFilter {
        /// Makes room for some words. `rate` is the part of new words that may get a wrong yes.
        #[new]
        #[pyo3(signature = (words, rate=0.01))]
        fn new(words: usize, rate: f64) -> PyResult<Self> {
            let valid = rate > 0.0 && rate < 1.0;
            require(valid, "rate must be between 0 and 1")?;
            Ok(Self(BloomFilter::for_items(words, rate)))
        }

        fn add(&mut self, word: &[u8]) {
            self.0.insert(word);
        }

        fn __contains__(&self, word: &[u8]) -> bool {
            self.0.contains(word)
        }

        /// The size of the filter in bits.
        #[getter]
        fn bits(&self) -> usize {
            self.0.bits()
        }
    }

    /// A sorted index like that of a database: whole numbers from 0 to 2 ** 32 - 1 as keys and
    /// values, stored in pages.
    #[pyclass(name = "BPlusTree")]
    struct PyBPlusTree(BPlusTree);

    #[pymethods]
    impl PyBPlusTree {
        #[new]
        #[pyo3(signature = (page_size=4096))]
        fn new(page_size: usize) -> PyResult<Self> {
            let valid = (40..=65536).contains(&page_size);
            require(valid, "page_size must be from 40 to 65536 bytes")?;
            Ok(Self(BPlusTree::new(page_size)))
        }

        fn __len__(&self) -> usize {
            self.0.len()
        }

        fn __setitem__(&mut self, key: u32, value: u32) {
            self.0.insert(key, value);
        }

        /// The value of a key, or None.
        fn get(&self, key: u32) -> Option<u32> {
            self.0.get(key)
        }

        /// Takes a key out and returns its value, or None.
        fn remove(&mut self, key: u32) -> Option<u32> {
            self.0.remove(key)
        }

        /// All pairs (key, value) from the first key to the last one, both included, in order.
        fn range(&self, first: u32, last: u32) -> Vec<(u32, u32)> {
            self.0.range(first..=last).collect()
        }

        /// How many pages a search reads.
        #[getter]
        fn height(&self) -> usize {
            self.0.height()
        }
    }
}
