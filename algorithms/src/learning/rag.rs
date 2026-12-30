//! Retrieval-augmented generation (RAG): look it up first, then answer.
//!
//! [`Cut`] makes chunks, [`Retriever`] ranks them by words (BM25) and by letters (TF-IDF and
//! cosine), and [`fuse_ranks`] or [`fuse_scores`] merges both rankings. There is no language model
//! here: [`Retriever::prompt`] ends with the text for one, and [`Retriever::quote`] only repeats
//! sentences of the chunks.
//!
//! Lewis et al., *Retrieval-Augmented Generation for Knowledge-Intensive NLP Tasks*, 2020. Cormack,
//! Clarke and Büttcher, *Reciprocal Rank Fusion outperforms Condorcet and individual Rank Learning
//! Methods*, 2009.

use crate::language::bm25::{Hit, Part, Scoring, SearchIndex, best, words};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

/// Words that nearly every sentence has. The search ignores them in a question.
const COMMON: &[&str] = &[
    "a", "an", "and", "any", "are", "as", "at", "be", "been", "but", "by", "can", "could", "did",
    "do", "does", "for", "from", "had", "has", "have", "how", "i", "if", "in", "is", "it", "its",
    "may", "me", "must", "my", "of", "on", "or", "our", "should", "so", "some", "than", "that",
    "the", "their", "them", "then", "there", "they", "this", "to", "was", "we", "were", "what",
    "when", "where", "which", "who", "whom", "whose", "why", "will", "with", "would", "you",
    "your", "yours",
];

/// The least cosine that counts as a find. Below it, texts only share endings like "ing".
pub const LEAST_SIMILARITY: f64 = 0.12;

/// How to cut a document: `size` words in each chunk, of which the next chunk repeats `overlap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    size: usize,
    overlap: usize,
}

/// The overlap is not smaller than the chunk, so that the cut would never move on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadCut;

impl std::fmt::Display for BadCut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the overlap must be smaller than the chunk")
    }
}

impl std::error::Error for BadCut {}

impl Cut {
    /// Chunks of `size` words that share `overlap` words with the next one.
    ///
    /// # Errors
    ///
    /// If `overlap` is not smaller than `size`.
    pub fn new(size: usize, overlap: usize) -> Result<Self, BadCut> {
        if overlap < size {
            Ok(Self { size, overlap })
        } else {
            Err(BadCut)
        }
    }

    /// The words of each chunk in a text with this many words. Only the last chunk may be shorter.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::learning::rag::Cut;
    ///
    /// let cut = Cut::new(4, 1)?;
    /// assert_eq!(cut.ranges(9), [0..4, 3..7, 6..9]);
    /// # Ok::<(), algorithms::learning::rag::BadCut>(())
    /// ```
    #[must_use]
    pub fn ranges(self, words: usize) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        if words == 0 {
            return found;
        }
        let mut start = 0;
        loop {
            let end = words.min(start + self.size);
            found.push(start..end);
            if end == words {
                return found;
            }
            start = end - self.overlap;
        }
    }
}

/// A text to look things up in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The name that a source gets in the prompt.
    pub title: String,
    /// What is written in it.
    pub text: String,
    /// Place of each word in the text, in bytes.
    places: Vec<Range<usize>>,
}

impl Document {
    /// A document with a title.
    #[must_use]
    pub fn new(title: &str, text: &str) -> Self {
        let start = |word: &str| word.as_ptr() as usize - text.as_ptr() as usize;
        Self {
            title: title.to_owned(),
            text: text.to_owned(),
            places: words(text).map(|w| start(w)..start(w) + w.len()).collect(),
        }
    }

    /// Reads several documents from one text, where a line with `#` is the title of the next one.
    #[must_use]
    pub fn split(text: &str) -> Vec<Self> {
        let mut found: Vec<(String, String)> = vec![("Text".to_owned(), String::new())];
        for line in text.lines() {
            if let Some(title) = line.trim_start().strip_prefix('#') {
                let title = title.trim_start_matches('#').trim();
                found.push((title.to_owned(), String::new()));
            } else if let Some((_, body)) = found.last_mut() {
                body.push_str(line);
                body.push('\n');
            }
        }
        let all = found.iter().map(|(title, body)| Self::new(title, body));
        all.filter(|d| !d.places.is_empty()).collect()
    }

    /// Number of words.
    #[must_use]
    pub fn words(&self) -> usize {
        self.places.len()
    }

    /// The text from one word up to another one, with the signs behind the last word.
    #[must_use]
    pub fn passage(&self, range: &Range<usize>) -> &str {
        let Some(first) = self.places.get(range.start) else {
            return "";
        };
        let next = self.places.get(range.end).map(|place| place.start);
        self.text[first.start..next.unwrap_or(self.text.len())].trim_end()
    }

    /// The words of each sentence. A point only ends one with a space behind it, unlike in "10.30".
    #[must_use]
    pub fn sentences(&self) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut start = 0;
        for i in 0..self.places.len() {
            let next = self.places.get(i + 1).map_or(self.text.len(), |p| p.start);
            let gap = &self.text[self.places[i].end..next];
            let sign = gap.find(['.', '!', '?']);
            let ends = sign.is_some_and(|sign| gap[sign..].contains(char::is_whitespace));
            if ends || gap.contains('\n') || i + 1 == self.places.len() {
                found.push(start..i + 1);
                start = i + 1;
            }
        }
        found
    }
}

/// A piece of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Number of the document.
    pub document: usize,
    /// First word and end in the document.
    pub words: Range<usize>,
}

/// The groups of three letters in a word with a space around it: "cats" has " ca", "cat", "ats" and
/// "ts ".
#[must_use]
pub fn triples(word: &str) -> Vec<[char; 3]> {
    let mut letters = vec![' '];
    letters.extend(word.chars().flat_map(char::to_lowercase));
    letters.push(' ');
    letters.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
}

/// Texts as arrows with one number for each group of three letters: count · (1 + ln(texts / texts
/// with the group)), which is a kind of TF-IDF.
#[derive(Debug, Clone, Default)]
pub struct LetterIndex {
    /// Number of each group, which is its place in `rarity`.
    places: HashMap<[char; 3], usize>,
    rarity: Vec<f64>,
    /// The arrow of each text with the length 1, without its zeros.
    arrows: Vec<BTreeMap<usize, f64>>,
}

impl LetterIndex {
    /// Makes an arrow for each text, which is given as its words.
    #[must_use]
    pub fn new(texts: &[Vec<String>]) -> Self {
        let mut index = Self::default();
        let mut with_group = Vec::new();
        for text in texts {
            let mut arrow = BTreeMap::new();
            for group in text.iter().flat_map(|word| triples(word)) {
                let new = index.places.len();
                let place = *index.places.entry(group).or_insert(new);
                *arrow.entry(place).or_insert(0.0) += 1.0;
            }
            with_group.resize(index.places.len(), 0.0);
            arrow.keys().for_each(|&place| with_group[place] += 1.0);
            index.arrows.push(arrow);
        }
        let all = texts.len() as f64;
        index.rarity = with_group.iter().map(|n| 1.0 + (all / n).ln()).collect();
        for arrow in &mut index.arrows {
            for (&place, value) in arrow.iter_mut() {
                *value *= index.rarity[place];
            }
            let length = arrow.values().map(|v| v * v).sum::<f64>().sqrt();
            arrow.values_mut().for_each(|value| *value /= length);
        }
        index
    }

    /// Place and rarity of a group. A group that no text has is as rare as one in a single text.
    fn look_up(&self, group: [char; 3]) -> (Option<usize>, f64) {
        match self.places.get(&group) {
            Some(&place) => (Some(place), self.rarity[place]),
            None => (None, 1.0 + (self.arrows.len().max(1) as f64).ln()),
        }
    }

    /// The part of each word in the cosine between a question and a text. The sum is the cosine.
    ///
    /// # Panics
    ///
    /// If there is no text with this number.
    #[must_use]
    pub fn explain(&self, question: &[String], text: usize) -> Vec<f64> {
        self.parts(question, &self.arrows[text])
    }

    fn parts(&self, question: &[String], arrow: &BTreeMap<usize, f64>) -> Vec<f64> {
        let mut groups: HashMap<[char; 3], f64> = HashMap::new();
        for group in question.iter().flat_map(|word| triples(word)) {
            *groups.entry(group).or_insert(0.0) += self.look_up(group).1;
        }
        // Sorted, because the order of a hash map changes, and with it the last digit of the sum.
        let mut squares: Vec<f64> = groups.values().map(|v| v * v).collect();
        squares.sort_by(f64::total_cmp);
        let length = squares.iter().sum::<f64>().sqrt();
        let part = |word: &String| {
            let share = |group| {
                let (place, rarity) = self.look_up(group);
                rarity * place.and_then(|p| arrow.get(&p)).unwrap_or(&0.0)
            };
            triples(word).into_iter().map(share).sum::<f64>() / length
        };
        question.iter().map(part).collect()
    }

    /// The cosine between a question and each text.
    #[must_use]
    pub fn similarities(&self, question: &[String]) -> Vec<f64> {
        let cosine = |arrow| self.parts(question, arrow).iter().sum();
        self.arrows.iter().map(cosine).collect()
    }
}

/// How to make one ranking out of two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Merge {
    /// See [`fuse_ranks`]. The usual `k` is 60.
    Ranks {
        /// How little the first place counts more than the second one.
        k: f64,
    },
    /// See [`fuse_scores`].
    Scores {
        /// Weight of the search for words from 0 to 1. The search for letters gets the rest.
        words: f64,
    },
}

/// Reciprocal rank fusion: a text gets 1 / (k + its place) from each ranking that has it. `texts` is
/// the number of all texts.
#[must_use]
pub fn fuse_ranks(rankings: &[Vec<Hit>], texts: usize, k: f64) -> Vec<Hit> {
    let mut scores = vec![0.0; texts];
    for ranking in rankings {
        for (place, hit) in (1..).zip(ranking) {
            scores[hit.text as usize] += 1.0 / (k + f64::from(place));
        }
    }
    best(&scores, texts)
}

/// The sum of the scores, after the best score of each ranking was scaled to its weight.
#[must_use]
pub fn fuse_scores(rankings: &[(Vec<Hit>, f64)], texts: usize) -> Vec<Hit> {
    let mut scores = vec![0.0; texts];
    for (ranking, weight) in rankings {
        let highest = ranking.first().map_or(1.0, |hit| hit.score);
        for hit in ranking {
            scores[hit.text as usize] += weight * hit.score / highest;
        }
    }
    best(&scores, texts)
}

/// A sentence that answers a question.
#[derive(Debug, Clone, PartialEq)]
pub struct Quote {
    /// Place of its chunk in the list of sources. The first source is 0 here and `[1]` in the text.
    pub source: usize,
    /// Number of the document.
    pub document: usize,
    /// First word and end in the document.
    pub words: Range<usize>,
    /// Cosine between the sentence and the question.
    pub similarity: f64,
}

/// Documents in chunks, with an index for words and one for letters.
///
/// # Examples
///
/// ```
/// use algorithms::learning::rag::{Cut, Document, Merge, Retriever};
///
/// let notes = Document::split("# Bus\nThe last bus leaves at 18:40.\n# Dogs\nDogs are welcome.");
/// let retriever = Retriever::new(notes, Cut::new(40, 10)?);
/// let question = "When does the last bus leave?";
/// let found = retriever.search(question, Merge::Ranks { k: 60.0 });
/// let sources: Vec<u32> = found.iter().map(|hit| hit.text).take(3).collect();
/// assert!(retriever.prompt(question, &sources).contains("[1] Bus: The last bus leaves at 18:40."));
/// # Ok::<(), algorithms::learning::rag::BadCut>(())
/// ```
#[derive(Debug, Clone)]
pub struct Retriever {
    documents: Vec<Document>,
    chunks: Vec<Chunk>,
    words: SearchIndex,
    letters: LetterIndex,
}

/// The words of a text in lower case, without the common ones and without repetitions.
fn telling_words(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in words(text).map(str::to_lowercase) {
        if !COMMON.contains(&word.as_str()) && !found.contains(&word) {
            found.push(word);
        }
    }
    found
}

/// The words of a text in lower case, without the common ones.
fn content(text: &str) -> Vec<String> {
    let all = words(text).map(str::to_lowercase);
    all.filter(|word| !COMMON.contains(&word.as_str()))
        .collect()
}

impl Retriever {
    /// Cuts the documents and builds both indexes.
    #[must_use]
    pub fn new(documents: Vec<Document>, cut: Cut) -> Self {
        let mut chunks = Vec::new();
        let mut index = SearchIndex::default();
        let mut texts = Vec::new();
        for (number, document) in documents.iter().enumerate() {
            for range in cut.ranges(document.words()) {
                let passage = document.passage(&range);
                index.add(passage);
                texts.push(content(passage));
                chunks.push(Chunk {
                    document: number,
                    words: range,
                });
            }
        }
        Self {
            documents,
            chunks,
            words: index,
            letters: LetterIndex::new(&texts),
        }
    }

    /// The documents, in the order in which they were given.
    #[must_use]
    pub fn documents(&self) -> &[Document] {
        &self.documents
    }

    /// The chunks. Their places in this list are the numbers in all rankings.
    #[must_use]
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    /// The index that knows which chunks have a word.
    #[must_use]
    pub fn index(&self) -> &SearchIndex {
        &self.words
    }

    /// The text of a chunk.
    ///
    /// # Panics
    ///
    /// If there is no chunk with this number.
    #[must_use]
    pub fn passage(&self, chunk: usize) -> &str {
        let Chunk { document, words } = &self.chunks[chunk];
        self.documents[*document].passage(words)
    }

    /// The words of a question that the search uses, without common ones like "the".
    #[must_use]
    pub fn question_words(&self, question: &str) -> Vec<String> {
        telling_words(question)
    }

    /// Ranking by equal words, with BM25.
    #[must_use]
    pub fn by_words(&self, question: &str) -> Vec<Hit> {
        let query = telling_words(question).join(" ");
        self.words
            .search(&query, self.chunks.len(), Scoring::default())
    }

    /// Ranking by equal groups of three letters. Leaves out chunks below [`LEAST_SIMILARITY`].
    #[must_use]
    pub fn by_letters(&self, question: &str) -> Vec<Hit> {
        let query = telling_words(question);
        if query.is_empty() {
            return Vec::new();
        }
        let mut found = best(&self.letters.similarities(&query), self.chunks.len());
        found.retain(|hit| hit.score >= LEAST_SIMILARITY);
        found
    }

    /// One ranking of the chunks out of both searches.
    #[must_use]
    pub fn search(&self, question: &str, merge: Merge) -> Vec<Hit> {
        let (words, letters) = (self.by_words(question), self.by_letters(question));
        match merge {
            Merge::Ranks { k } => fuse_ranks(&[words, letters], self.chunks.len(), k),
            Merge::Scores { words: share } => {
                let share = share.clamp(0.0, 1.0);
                fuse_scores(&[(words, share), (letters, 1.0 - share)], self.chunks.len())
            }
        }
    }

    /// For each word of the question, its part of the points of a chunk in BM25 and in the cosine.
    ///
    /// # Panics
    ///
    /// If there is no chunk with this number.
    #[must_use]
    pub fn explain(&self, question: &str, chunk: usize) -> Vec<(Part, f64)> {
        let query = telling_words(question);
        let joined = query.join(" ");
        let parts = self
            .words
            .explain(&joined, chunk as u32, Scoring::default());
        parts
            .into_iter()
            .zip(self.letters.explain(&query, chunk))
            .collect()
    }

    /// The text for a language model: a rule, the chunks with their numbers, and the question.
    ///
    /// # Panics
    ///
    /// If there is no chunk with one of these numbers.
    #[must_use]
    pub fn prompt(&self, question: &str, chunks: &[u32]) -> String {
        let mut text = String::from(
            "Answer the question only with the sources below. Write the number of the source \
             behind each statement, like [1]. If the sources do not have the answer, say so.\n\n",
        );
        for (number, &chunk) in (1..).zip(chunks) {
            let title = &self.documents[self.chunks[chunk as usize].document].title;
            let passage = self.passage(chunk as usize);
            text.push_str(&format!("[{number}] {title}: {passage}\n"));
        }
        text.push_str(&format!("\nQuestion: {question}\nAnswer:"));
        text
    }

    /// The sentences that are most like the question, the best one first. Only sentences that are
    /// whole in one of the chunks count.
    ///
    /// # Panics
    ///
    /// If there is no chunk with one of these numbers.
    #[must_use]
    pub fn quote(&self, question: &str, chunks: &[u32], limit: usize) -> Vec<Quote> {
        let query = telling_words(question);
        let mut found: Vec<Quote> = Vec::new();
        for (source, &chunk) in chunks.iter().enumerate() {
            let Chunk { document, words } = &self.chunks[chunk as usize];
            for sentence in self.documents[*document].sentences() {
                let whole = words.start <= sentence.start && sentence.end <= words.end;
                let known = |q: &Quote| q.document == *document && q.words == sentence;
                if !whole || found.iter().any(known) {
                    continue;
                }
                let text = self.documents[*document].passage(&sentence);
                found.push(Quote {
                    source,
                    document: *document,
                    similarity: self.similarity(&query, text),
                    words: sentence,
                });
            }
        }
        found.retain(|quote| quote.similarity >= LEAST_SIMILARITY);
        found.sort_by(|a, b| b.similarity.total_cmp(&a.similarity));
        found.truncate(limit);
        found
    }

    /// Cosine between a question and any text, with the rarities of the chunks.
    fn similarity(&self, query: &[String], text: &str) -> f64 {
        let mut arrow = BTreeMap::new();
        for group in content(text).iter().flat_map(|word| triples(word)) {
            // Unknown groups cannot be in a sentence of a chunk, except in one that was cut.
            if let (Some(place), rarity) = self.letters.look_up(group) {
                *arrow.entry(place).or_insert(0.0) += rarity;
            }
        }
        let length = arrow.values().map(|v: &f64| v * v).sum::<f64>().sqrt();
        if query.is_empty() || length == 0.0 {
            return 0.0;
        }
        self.letters.parts(query, &arrow).iter().sum::<f64>() / length
    }

    /// The place of the first chunk with a phrase in a ranking, starting with 1.
    #[must_use]
    pub fn place_of(&self, ranking: &[Hit], phrase: &str) -> Option<usize> {
        let has = |hit: &Hit| self.passage(hit.text as usize).contains(phrase);
        ranking.iter().position(has).map(|place| place + 1)
    }
}
