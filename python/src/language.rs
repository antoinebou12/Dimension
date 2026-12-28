use crate::convert::{grid, invalid, require};
use algorithms::language::bayes::NaiveBayes;
use algorithms::language::bm25::{Scoring, SearchIndex};
use algorithms::language::edit_distance;
use algorithms::language::language_model::{LanguageModel, Memory, Shape, Trainer};
use algorithms::language::sampling::{Sampler, draw};
use algorithms::language::tokenizer::{Letters, Tokenizer};
use algorithms::language::word_vectors::SkipGram;
use algorithms::more_statistic::Pcg32;
use pyo3::prelude::*;
use std::collections::HashMap;

/// Search, words as numbers, and a small language model.
#[pymodule]
pub mod language {
    use super::*;

    /// Finds the texts that fit a few words best (BM25). Texts get the numbers 0, 1, 2 and so on.
    #[pyclass(name = "SearchIndex")]
    #[derive(Default)]
    struct PySearchIndex(SearchIndex);

    #[pymethods]
    impl PySearchIndex {
        #[new]
        #[pyo3(signature = (texts=Vec::new()))]
        fn new(texts: Vec<String>) -> Self {
            let mut index = SearchIndex::default();
            for text in texts {
                index.add(&text);
            }
            Self(index)
        }

        /// Adds a text and returns its number.
        fn add(&mut self, text: &str) -> u32 {
            self.0.add(text)
        }

        fn __len__(&self) -> usize {
            self.0.texts()
        }

        /// The best texts as pairs (number, points), the best one first.
        #[pyo3(signature = (query, limit=10, k1=1.2, b=0.75))]
        fn search(&self, query: &str, limit: usize, k1: f64, b: f64) -> PyResult<Vec<(u32, f64)>> {
            require(k1 >= 0.0, "k1 must be 0 or more")?;
            require((0.0..=1.0).contains(&b), "b must be from 0 to 1")?;
            let hits = self.0.search(query, limit, Scoring::Bm25 { k1, b });
            Ok(hits.iter().map(|hit| (hit.text, hit.score)).collect())
        }
    }

    /// Cuts text into pieces that a language model can read as numbers (byte pair encoding).
    #[pyclass(name = "Tokenizer")]
    struct PyTokenizer(Tokenizer);

    #[pymethods]
    impl PyTokenizer {
        /// Learns the pieces from a text. The first 256 are the single bytes.
        #[new]
        #[pyo3(signature = (text, vocabulary=512))]
        fn new(text: &str, vocabulary: usize) -> Self {
            Self(Tokenizer::train(text.as_bytes(), vocabulary))
        }

        fn __len__(&self) -> usize {
            self.0.vocabulary()
        }

        fn encode(&self, text: &str) -> Vec<u32> {
            self.0.encode(text.as_bytes())
        }

        /// The text of some tokens. Half of a character becomes a question mark (U+FFFD).
        fn decode(&self, tokens: Vec<u32>) -> PyResult<String> {
            let bytes = self.0.decode(&tokens).map_err(invalid)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
    }

    /// How many letters must be replaced, inserted or deleted to turn one word into another.
    #[pyfunction]
    fn edit_distance(a: &str, b: &str) -> usize {
        let [a, b] = [a, b].map(|word| word.chars().collect::<Vec<_>>());
        super::edit_distance::distance(&a, &b)
    }

    /// The words of a list with at most `most` edits, as pairs (word, edits), the closest first.
    #[pyfunction]
    #[pyo3(signature = (word, words, most=2, limit=5))]
    fn suggest(word: &str, words: Vec<String>, most: usize, limit: usize) -> Vec<(String, usize)> {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let found = super::edit_distance::suggestions(word, &words, most, limit);
        let own = |(word, edits): (&str, usize)| (word.to_owned(), edits);
        found.into_iter().map(own).collect()
    }

    /// Sorts texts into classes by their words (naive Bayes).
    #[pyclass(name = "TextClassifier")]
    struct PyTextClassifier {
        bayes: NaiveBayes,
        classes: Vec<String>,
    }

    #[pymethods]
    impl PyTextClassifier {
        #[new]
        fn new(classes: Vec<String>) -> PyResult<Self> {
            require(!classes.is_empty(), "there must be at least one class")?;
            let bayes = NaiveBayes::new(classes.len());
            Ok(Self { bayes, classes })
        }

        /// Counts the words of an example.
        fn learn(&mut self, text: &str, class_name: &str) -> PyResult<()> {
            let place = self.classes.iter().position(|class| class == class_name);
            let class = place.ok_or_else(|| invalid(format!("no class {class_name:?}")))?;
            self.bayes.learn(text, class);
            Ok(())
        }

        /// The probability of each class.
        fn classify(&self, text: &str) -> HashMap<String, f64> {
            let probabilities = self.bayes.probabilities(text);
            self.classes.iter().cloned().zip(probabilities).collect()
        }
    }

    /// Learns an arrow for each word, so that words with the same neighbors point the same way
    /// (skip-gram with negative sampling). A sentence is a list of words.
    #[pyfunction]
    #[pyo3(signature = (sentences, size=32, window=2, rounds=50, rate=0.05, seed=1))]
    fn word_vectors(
        py: Python,
        sentences: Vec<Vec<String>>,
        size: usize,
        window: usize,
        rounds: usize,
        rate: f32,
        seed: u64,
    ) -> PyResult<HashMap<String, Vec<f32>>> {
        require(size > 0, "size must be at least 1")?;
        let mut numbers: HashMap<&str, u32> = HashMap::new();
        let mut counts = Vec::new();
        let mut texts = Vec::with_capacity(sentences.len());
        for sentence in &sentences {
            let mut text = Vec::with_capacity(sentence.len());
            for word in sentence {
                let new = numbers.len() as u32;
                let place = *numbers.entry(word).or_insert(new);
                if place == new {
                    counts.push(0);
                }
                counts[place as usize] += 1;
                text.push(place);
            }
            texts.push(text);
        }
        require(!counts.is_empty(), "there must be at least one word")?;
        let arrows = py.detach(|| {
            let mut model = SkipGram::new(&counts, size, seed);
            for _ in 0..rounds {
                for text in &texts {
                    model.learn(text, window, 5, rate);
                }
            }
            grid(model.vectors(), size)
        });
        let arrow = |(word, place): (&str, u32)| (word.to_owned(), arrows[place as usize].clone());
        Ok(numbers.into_iter().map(arrow).collect())
    }

    /// A small GPT that reads and writes letter by letter.
    #[pyclass(name = "LetterModel")]
    struct PyLetterModel {
        letters: Letters,
        text: Vec<u32>,
        model: LanguageModel,
        trainer: Trainer,
        random: Pcg32,
    }

    #[pymethods]
    impl PyLetterModel {
        /// A new model that will learn from `text`. It looks back at `context` letters.
        #[new]
        #[pyo3(signature = (text, context=64, width=48, heads=4, blocks=2, seed=1))]
        fn new(
            text: &str,
            context: usize,
            width: usize,
            heads: usize,
            blocks: usize,
            seed: u64,
        ) -> PyResult<Self> {
            let sizes = [context, width, heads, blocks];
            require(!sizes.contains(&0), "all sizes must be at least 1")?;
            let even = heads <= width && width.is_multiple_of(2 * heads);
            require(even, "width must be a multiple of 2 * heads")?;
            let letters = Letters::new(text);
            let tokens = letters.encode(text).unwrap_or_default();
            require(
                tokens.len() > context,
                "the text must be longer than the context",
            )?;
            let model = LanguageModel::new(
                Shape {
                    vocabulary: letters.count(),
                    context,
                    width,
                    heads,
                    blocks,
                },
                seed,
            );
            Ok(Self {
                letters,
                text: tokens,
                trainer: Trainer::new(&model),
                model,
                random: Pcg32::new(seed),
            })
        }

        /// Number of weights.
        fn __len__(&self) -> usize {
            self.model.weights().len()
        }

        /// Changes the weights `steps` times, with `batch` pieces of the text for each. Returns the
        /// average loss of each step.
        #[pyo3(signature = (steps, rate=0.003, batch=4))]
        fn train(
            &mut self,
            py: Python,
            steps: usize,
            rate: f32,
            batch: usize,
        ) -> PyResult<Vec<f32>> {
            require(batch > 0, "batch must be at least 1")?;
            let context = self.model.shape().context;
            let starts = (self.text.len() - context) as u32;
            let mut losses = Vec::with_capacity(steps);
            for _ in 0..steps {
                // So that Ctrl+C can stop a long training.
                py.check_signals()?;
                let loss = py.detach(|| {
                    let mut sum = 0.0;
                    for _ in 0..batch {
                        let start = self.random.below(starts) as usize;
                        let piece = &self.text[start..=start + context];
                        sum += self.trainer.read(&self.model, piece);
                    }
                    self.trainer.update(&mut self.model, rate);
                    sum / batch as f32
                });
                losses.push(loss);
            }
            Ok(losses)
        }

        /// Continues a text. A low temperature is careful, a high one is wild. `top_k` = 0 keeps
        /// all letters in the draw.
        #[pyo3(signature = (start, length=200, temperature=0.8, top_k=0, top_p=1.0, seed=1))]
        fn write(
            &self,
            start: &str,
            length: usize,
            temperature: f32,
            top_k: usize,
            top_p: f32,
            seed: u64,
        ) -> PyResult<String> {
            require(!start.is_empty(), "the start needs at least one letter")?;
            let tokens = self.letters.encode(start);
            let tokens =
                tokens.ok_or_else(|| invalid("the start has letters that are not in the text"))?;
            let sampler = Sampler {
                temperature,
                top_k,
                top_p,
            };
            let mut memory = Memory::new(self.model.shape());
            let mut random = Pcg32::new(seed);
            for &token in &tokens[..tokens.len() - 1] {
                self.model.read(&[token], &mut memory);
            }
            let mut last = tokens[tokens.len() - 1];
            let mut written = Vec::with_capacity(length);
            for _ in 0..length {
                let scores = self.model.read(&[last], &mut memory);
                last = draw(&sampler.probabilities(scores), random.unit_f32()) as u32;
                written.push(last);
            }
            Ok(self.letters.decode(&written))
        }
    }
}
