//! Byte pair encoding: cuts text into pieces, which a language model reads as numbers.
//!
//! The training starts with single bytes. It joins the most frequent pair of neighbors into a new
//! token, again and again, so common words end up as one token and rare words as a few pieces. Any
//! text works, because every byte is a token of its own.
//!
//! Gage, *A New Algorithm for Data Compression*, 1994. Sennrich, Haddow and Birch, *Neural Machine
//! Translation of Rare Words with Subword Units*, 2016. Tokenizers of large models first cut the
//! text at spaces and signs, so that no token reaches from one word into the next. This one does
//! not.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::error::Error;
use std::fmt;
use std::ops::Range;

/// Two tokens next to each other.
pub type Pair = (u32, u32);

/// A tokenizer that has learned which pairs to join.
///
/// Tokens 0 to 255 are the bytes, and token 256 + `i` is the result of merge number `i`.
///
/// # Examples
///
/// ```
/// use algorithms::language::tokenizer::Tokenizer;
///
/// let tokenizer = Tokenizer::train(b"low lower lowest low low", 260);
/// let tokens = tokenizer.encode("slow 🐢".as_bytes());
/// assert_eq!(tokenizer.decode(&tokens).unwrap(), "slow 🐢".as_bytes());
/// assert_eq!(tokenizer.piece(tokens[1]), Some(&b"low"[..]));
/// ```
#[derive(Debug, Clone)]
pub struct Tokenizer {
    /// The new token for each pair that can be joined. Smaller numbers were learned earlier.
    merges: HashMap<Pair, u32>,
    /// The bytes of all tokens, one after the other.
    bytes: Vec<u8>,
    /// Where the bytes of each token end.
    ends: Vec<usize>,
}

impl Default for Tokenizer {
    /// Knows only the 256 bytes.
    fn default() -> Self {
        Self {
            merges: HashMap::new(),
            bytes: (0..=255).collect(),
            ends: (1..=256).collect(),
        }
    }
}

/// A token that the tokenizer does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownToken(pub u32);

impl fmt::Display for UnknownToken {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "there is no token {}", self.0)
    }
}

impl Error for UnknownToken {}

impl Tokenizer {
    /// Learns from a text until there are `vocabulary` tokens, or until no pair repeats.
    #[must_use]
    pub fn train(text: &[u8], vocabulary: usize) -> Self {
        let mut training = Training::new(text);
        while training.tokenizer.vocabulary() < vocabulary && training.step().is_some() {}
        training.tokenizer
    }

    /// Number of tokens.
    #[must_use]
    pub fn vocabulary(&self) -> usize {
        self.ends.len()
    }

    /// The bytes of a token. They can be a part of a character.
    #[must_use]
    pub fn piece(&self, token: u32) -> Option<&[u8]> {
        Some(&self.bytes[self.place(token)?])
    }

    /// Where the bytes of a token are.
    fn place(&self, token: u32) -> Option<Range<usize>> {
        let token = token as usize;
        let end = *self.ends.get(token)?;
        let start = token.checked_sub(1).map_or(0, |before| self.ends[before]);
        Some(start..end)
    }

    /// Adds a token for a pair and returns its number.
    fn join(&mut self, pair: Pair) -> u32 {
        let token = self.vocabulary() as u32;
        for half in [pair.0, pair.1] {
            let place = self.place(half).expect("both halves exist");
            self.bytes.extend_from_within(place);
        }
        self.ends.push(self.bytes.len());
        self.merges.insert(pair, token);
        token
    }

    /// Cuts a text into tokens: joins pairs in the order in which they were learned.
    ///
    /// Looking through the whole text for each merge would take text × merges steps. Instead, a heap
    /// says which pair is next, and a linked list says what is left and right of it. That takes
    /// about n·log(n) steps for `n` bytes.
    #[must_use]
    pub fn encode(&self, text: &[u8]) -> Vec<u32> {
        const NONE: usize = usize::MAX;
        const GONE: u32 = u32::MAX;
        let mut tokens: Vec<u32> = text.iter().map(|&byte| u32::from(byte)).collect();
        let mut left: Vec<usize> = (0..text.len()).map(|i| i.wrapping_sub(1)).collect();
        let mut right: Vec<usize> = (1..=text.len()).collect();
        if let Some(last) = right.last_mut() {
            *last = NONE;
        }

        // The earliest merge comes first, and the leftmost place if there are several.
        let mut heap = BinaryHeap::new();
        let pairs = text.windows(2).enumerate();
        heap.extend(pairs.filter_map(|(i, pair)| {
            let pair = (u32::from(pair[0]), u32::from(pair[1]));
            Some(Reverse((*self.merges.get(&pair)?, i)))
        }));

        while let Some(Reverse((token, i))) = heap.pop() {
            let next = right[i];
            // Another merge may have taken one of the two since they were put on the heap.
            if next == NONE || self.merges.get(&(tokens[i], tokens[next])) != Some(&token) {
                continue;
            }
            tokens[i] = token;
            tokens[next] = GONE;
            right[i] = right[next];
            if right[i] != NONE {
                left[right[i]] = i;
            }
            for (a, b) in [(left[i], i), (i, right[i])] {
                if a != NONE
                    && b != NONE
                    && let Some(&next_token) = self.merges.get(&(tokens[a], tokens[b]))
                {
                    heap.push(Reverse((next_token, a)));
                }
            }
        }
        tokens.retain(|&token| token != GONE);
        tokens
    }

    /// Puts the pieces together again. This always gives back what went into
    /// [`encode`](Self::encode), byte by byte.
    ///
    /// # Errors
    ///
    /// If a token is not in the vocabulary.
    pub fn decode(&self, tokens: &[u32]) -> Result<Vec<u8>, UnknownToken> {
        let mut text = Vec::with_capacity(4 * tokens.len());
        for &token in tokens {
            text.extend(self.piece(token).ok_or(UnknownToken(token))?);
        }
        Ok(text)
    }
}

/// One step of the training.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Merge {
    /// The two tokens that were joined.
    pub pair: Pair,
    /// How often they were neighbors. In a row like `aaa`, the pair `aa` counts twice, although
    /// only one of them can be joined.
    pub count: u32,
    /// The new token.
    pub token: u32,
}

/// Training that you can watch: [`step`](Self::step) joins one pair in the whole text.
///
/// # Examples
///
/// ```
/// use algorithms::language::tokenizer::Training;
///
/// let mut training = Training::new(b"aaabdaaabac");
/// let first = training.step().unwrap();
/// assert_eq!(first.pair, (b'a'.into(), b'a'.into()));
/// assert_eq!(training.tokens().len(), 9);
/// ```
#[derive(Debug, Clone)]
pub struct Training {
    tokens: Vec<u32>,
    /// How often each pair of neighbors is in the text.
    counts: HashMap<Pair, u32>,
    tokenizer: Tokenizer,
}

impl Training {
    /// Starts with the bytes of a text.
    #[must_use]
    pub fn new(text: &[u8]) -> Self {
        let tokens: Vec<u32> = text.iter().map(|&byte| u32::from(byte)).collect();
        let mut counts = HashMap::new();
        for pair in tokens.windows(2) {
            *counts.entry((pair[0], pair[1])).or_default() += 1;
        }
        Self {
            tokens,
            counts,
            tokenizer: Tokenizer::default(),
        }
    }

    /// The text as tokens.
    #[must_use]
    pub fn tokens(&self) -> &[u32] {
        &self.tokens
    }

    /// What the training has learned so far.
    #[must_use]
    pub fn tokenizer(&self) -> &Tokenizer {
        &self.tokenizer
    }

    /// The most frequent pairs with their counts. Among equal counts, the pair with the lower
    /// numbers comes first.
    #[must_use]
    pub fn best_pairs(&self, limit: usize) -> Vec<(Pair, u32)> {
        let mut pairs: Vec<_> = self.counts.iter().map(|(&p, &c)| (p, c)).collect();
        pairs.sort_unstable_by_key(|&(pair, count)| (Reverse(count), pair));
        pairs.truncate(limit);
        pairs
    }

    /// Joins the most frequent pair everywhere. Returns `None` if no pair is there twice.
    ///
    /// This goes through the text once. Only the counts next to a new token change, so they do not
    /// have to be counted again.
    pub fn step(&mut self) -> Option<Merge> {
        let best = self
            .counts
            .iter()
            .map(|(&pair, &count)| (count, Reverse(pair)));
        let (count, Reverse(pair)) = best.max().filter(|(count, _)| *count > 1)?;
        let token = self.tokenizer.join(pair);

        let (tokens, counts) = (&mut self.tokens, &mut self.counts);
        // Everything before `write` is done, and everything from `read` on is still to do.
        let (mut read, mut write) = (0, 0);
        while read < tokens.len() {
            if read + 1 < tokens.len() && (tokens[read], tokens[read + 1]) == pair {
                remove(pair, counts);
                if write > 0 {
                    remove((tokens[write - 1], pair.0), counts);
                    *counts.entry((tokens[write - 1], token)).or_default() += 1;
                }
                if let Some(&after) = tokens.get(read + 2) {
                    remove((pair.1, after), counts);
                    *counts.entry((token, after)).or_default() += 1;
                }
                tokens[write] = token;
                read += 2;
            } else {
                tokens[write] = tokens[read];
                read += 1;
            }
            write += 1;
        }
        tokens.truncate(write);
        Some(Merge { pair, count, token })
    }
}

/// Counts one pair less.
fn remove(pair: Pair, counts: &mut HashMap<Pair, u32>) {
    let count = counts.get_mut(&pair).expect("the pair was counted");
    *count -= 1;
    if *count == 0 {
        counts.remove(&pair);
    }
}

/// The simplest tokenizer: one number for each different character of a text.
///
/// # Examples
///
/// ```
/// use algorithms::language::tokenizer::Letters;
///
/// let letters = Letters::new("hello");
/// assert_eq!(letters.count(), 4);
/// assert_eq!(letters.encode("hole"), Some(vec![1, 3, 2, 0]));
/// assert_eq!(letters.decode(&[1, 0]), "he");
/// assert_eq!(letters.encode("hi"), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letters {
    /// Sorted, so that the number of a character can be found quickly.
    letters: Vec<char>,
}

impl Letters {
    /// Collects the characters of a text.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut letters: Vec<char> = text.chars().collect();
        letters.sort_unstable();
        letters.dedup();
        Self { letters }
    }

    /// Number of different characters.
    #[must_use]
    pub fn count(&self) -> usize {
        self.letters.len()
    }

    /// The number of each character, or `None` if one was not in the first text.
    #[must_use]
    pub fn encode(&self, text: &str) -> Option<Vec<u32>> {
        let number = |c| Some(self.letters.binary_search(&c).ok()? as u32);
        text.chars().map(number).collect()
    }

    /// The characters with these numbers. Unknown numbers are left out.
    #[must_use]
    pub fn decode(&self, tokens: &[u32]) -> String {
        let letter = |&token: &u32| self.letters.get(token as usize);
        tokens.iter().filter_map(letter).collect()
    }
}
