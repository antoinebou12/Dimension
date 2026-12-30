//! Retrieval-augmented generation: from documents and a question to a prompt.

use algorithms::language::bm25::Hit;
use algorithms::learning::rag::{Cut, Document, Merge, Retriever, triples};
use wasm_bindgen::prelude::*;

/// Number and score of each chunk, one pair after the other.
fn pairs(ranking: &[Hit]) -> Vec<f64> {
    let hits = ranking.iter();
    hits.flat_map(|hit| [f64::from(hit.text), hit.score])
        .collect()
}

/// Documents, cut into chunks and ready for questions.
#[wasm_bindgen]
pub struct RagTool {
    retriever: Retriever,
}

#[wasm_bindgen]
impl RagTool {
    /// Reads documents from a text where each title is a line with `#`. A chunk has `size` words,
    /// and shares `overlap` of them with the next one.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, size: usize, overlap: usize) -> Result<Self, String> {
        let cut = Cut::new(size, overlap).map_err(|e| e.to_string())?;
        Ok(Self {
            retriever: Retriever::new(Document::split(text), cut),
        })
    }

    /// Title and text of each document, one after the other.
    pub fn documents(&self) -> Vec<String> {
        let documents = self.retriever.documents().iter();
        documents
            .flat_map(|d| [d.title.clone(), d.text.clone()])
            .collect()
    }

    /// Three numbers for each chunk: its document, its first word there, and the word behind it.
    pub fn chunks(&self) -> Vec<u32> {
        let chunks = self.retriever.chunks().iter();
        chunks
            .flat_map(|c| [c.document, c.words.start, c.words.end])
            .map(|v| v as u32)
            .collect()
    }

    fn check(&self, chunk: u32) -> Result<usize, String> {
        let known = (chunk as usize) < self.retriever.chunks().len();
        known
            .then_some(chunk as usize)
            .ok_or_else(|| format!("there is no chunk {chunk}"))
    }

    /// The text of a chunk.
    pub fn passage(&self, chunk: u32) -> Result<String, String> {
        Ok(self.retriever.passage(self.check(chunk)?).to_owned())
    }

    /// The words of a question that the search uses.
    #[wasm_bindgen(js_name = questionWords)]
    pub fn question_words(&self, question: &str) -> Vec<String> {
        self.retriever.question_words(question)
    }

    /// The numbers of the chunks that have a word.
    pub fn list(&self, word: &str) -> Vec<u32> {
        let list = self.retriever.index().list(word);
        list.iter().map(|posting| posting.text).collect()
    }

    /// The ranking by `words`, by `letters`, or the merged one by `ranks` or `scores`. The setting
    /// is k for ranks, and the weight of the words from 0 to 1 for scores.
    pub fn ranking(&self, question: &str, kind: &str, setting: f64) -> Result<Vec<f64>, String> {
        self.hits(question, kind, setting).map(|hits| pairs(&hits))
    }

    fn hits(&self, question: &str, kind: &str, setting: f64) -> Result<Vec<Hit>, String> {
        match kind {
            "words" => Ok(self.retriever.by_words(question)),
            "letters" => Ok(self.retriever.by_letters(question)),
            "ranks" if setting >= 0.0 => {
                Ok(self.retriever.search(question, Merge::Ranks { k: setting }))
            }
            "scores" if (0.0..=1.0).contains(&setting) => Ok(self
                .retriever
                .search(question, Merge::Scores { words: setting })),
            _ => Err(format!("there is no ranking {kind} with {setting}")),
        }
    }

    /// Four numbers for each word of the question: how often the chunk has it, its rarity and its
    /// weight in BM25, and its share of the cosine.
    pub fn explain(&self, question: &str, chunk: u32) -> Result<Vec<f64>, String> {
        let parts = self.retriever.explain(question, self.check(chunk)?);
        let numbers = |(part, share): &(algorithms::language::bm25::Part, f64)| {
            [f64::from(part.count), part.rarity, part.weight, *share]
        };
        Ok(parts.iter().flat_map(numbers).collect())
    }

    /// The text that a language model gets.
    pub fn prompt(&self, question: &str, chunks: &[u32]) -> Result<String, String> {
        for &chunk in chunks {
            self.check(chunk)?;
        }
        Ok(self.retriever.prompt(question, chunks))
    }

    /// Five numbers for each sentence of the answer: its source in the list of chunks, its document,
    /// its first word, the word behind it, and its similarity.
    pub fn quotes(&self, question: &str, chunks: &[u32], limit: usize) -> Result<Vec<f64>, String> {
        for &chunk in chunks {
            self.check(chunk)?;
        }
        let quotes = self.retriever.quote(question, chunks, limit);
        let numbers = quotes.iter().flat_map(|quote| {
            [
                quote.source as f64,
                quote.document as f64,
                quote.words.start as f64,
                quote.words.end as f64,
                quote.similarity,
            ]
        });
        Ok(numbers.collect())
    }

    /// The place of the first chunk with a phrase in a ranking, or 0 if none has it.
    #[wasm_bindgen(js_name = placeOf)]
    pub fn place_of(
        &self,
        question: &str,
        phrase: &str,
        kind: &str,
        setting: f64,
    ) -> Result<usize, String> {
        let hits = self.hits(question, kind, setting)?;
        Ok(self.retriever.place_of(&hits, phrase).unwrap_or(0))
    }
}

/// The groups of three letters in a word.
#[wasm_bindgen(js_name = lettersOf)]
pub fn letters_of(word: &str) -> Vec<String> {
    triples(word)
        .iter()
        .map(|group| group.iter().collect())
        .collect()
}
