//! Four ways to find a word in a long text.
//!
//! The simple way tries every place and compares letter by letter. That is fine for most texts, but
//! in the worst case it compares the whole word at every place. The other ways look at the word
//! first and learn from it:
//!
//! | Function | Idea | Comparisons for n letters and a word of m |
//! |---|---|---|
//! | [`naive`] | try every place | up to n · m |
//! | [`knuth_morris_pratt`] | never look at a letter of the text again after a match | up to 2 · n |
//! | [`horspool`] | start at the end of the word, and skip places that cannot fit | often n / m, up to n · m |
//! | [`rabin_karp`] | compare one number for each place instead of letters | about m, up to n · m |
//!
//! All of them return the first place, and find an empty word at place 0. They work on bytes, not on
//! letters. This is also right for UTF-8, where the bytes of one letter never look like the start
//! of another one. The places are then counted in bytes, as in `str::find`.

/// One of the four ways, for [`search_watched`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// [`naive`]
    Naive,
    /// [`knuth_morris_pratt`]
    KnuthMorrisPratt,
    /// [`horspool`]
    Horspool,
    /// [`rabin_karp`]
    RabinKarp,
}

impl Method {
    /// All four.
    pub const ALL: [Self; 4] = [
        Self::Naive,
        Self::KnuthMorrisPratt,
        Self::Horspool,
        Self::RabinKarp,
    ];
}

/// One thing that a search does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// It compares a byte of the text with a byte of the word.
    Compare {
        /// Place in the text.
        text: usize,
        /// Place in the word.
        word: usize,
    },
    /// It moves the word so that it starts at this place of the text.
    Slide(usize),
}

/// Finds a word by trying every place.
#[must_use]
pub fn naive(text: &[u8], word: &[u8]) -> Option<usize> {
    try_all(text, word, &mut |_| {})
}

/// Finds a word without ever going back in the text.
///
/// After some letters fit and the next one does not, the word can only fit again where the end of
/// the letters so far is also a beginning of the word. A small table knows these places, see
/// [`borders`]. Knuth, Morris and Pratt, *Fast Pattern Matching in Strings*, 1977.
///
/// # Examples
///
/// ```
/// use algorithms::structures::string_search::knuth_morris_pratt;
///
/// assert_eq!(knuth_morris_pratt(b"ABABABC", b"ABABC"), Some(2));
/// assert_eq!(knuth_morris_pratt(b"ABABABC", b"BB"), None);
/// ```
#[must_use]
pub fn knuth_morris_pratt(text: &[u8], word: &[u8]) -> Option<usize> {
    use_borders(text, word, &mut |_| {})
}

/// Finds a word by looking at its last letter first.
///
/// The letter of the text at that place tells how far the word can move: to the next such letter
/// in the word, or past it if there is none. See [`skips`]. So a long word needs fewer steps than a
/// short one. Horspool, *Practical Fast Searching in Strings*, 1980, which is a simple form of the
/// algorithm of Boyer and Moore, 1977.
#[must_use]
pub fn horspool(text: &[u8], word: &[u8]) -> Option<usize> {
    use_skips(text, word, &mut |_| {})
}

/// Finds a word by comparing hashes.
///
/// The hash of the next piece of text comes from the one before: take the first letter out and put
/// a new one in. Only if the hashes are equal, it compares the letters. Karp and Rabin, *Efficient
/// Randomized Pattern-Matching Algorithms*, 1987.
#[must_use]
pub fn rabin_karp(text: &[u8], word: &[u8]) -> Option<usize> {
    use_hashes(text, word, &mut |_| {})
}

/// Searches like the functions above, and tells `watch` about every step, to count or to draw them.
pub fn search_watched(
    method: Method,
    text: &[u8],
    word: &[u8],
    watch: &mut impl FnMut(Step),
) -> Option<usize> {
    match method {
        Method::Naive => try_all(text, word, watch),
        Method::KnuthMorrisPratt => use_borders(text, word, watch),
        Method::Horspool => use_skips(text, word, watch),
        Method::RabinKarp => use_hashes(text, word, watch),
    }
}

fn try_all(text: &[u8], word: &[u8], watch: &mut impl FnMut(Step)) -> Option<usize> {
    for start in 0..(text.len() + 1).checked_sub(word.len())? {
        watch(Step::Slide(start));
        if (0..word.len()).all(|i| fits(text, word, start, i, watch)) {
            return Some(start);
        }
    }
    None
}

/// Is letter `i` of the word the same as the letter of the text at that place?
fn fits(text: &[u8], word: &[u8], start: usize, i: usize, watch: &mut impl FnMut(Step)) -> bool {
    watch(Step::Compare {
        text: start + i,
        word: i,
    });
    text[start + i] == word[i]
}

/// For each beginning of the word, the length of its longest border: a piece that is at its start
/// and also at its end, but is not all of it.
///
/// # Examples
///
/// ```
/// use algorithms::structures::string_search::borders;
///
/// // ABAB starts and ends with AB.
/// assert_eq!(borders(b"ABABC"), [0, 0, 1, 2, 0]);
/// ```
#[must_use]
pub fn borders(word: &[u8]) -> Vec<usize> {
    let mut borders = vec![0; word.len()];
    let mut length = 0;
    for i in 1..word.len() {
        // The border of the next beginning is one of the borders before it, plus one letter.
        while length > 0 && word[i] != word[length] {
            length = borders[length - 1];
        }
        if word[i] == word[length] {
            length += 1;
        }
        borders[i] = length;
    }
    borders
}

fn use_borders(text: &[u8], word: &[u8], watch: &mut impl FnMut(Step)) -> Option<usize> {
    if word.is_empty() {
        return Some(0);
    }
    let borders = borders(word);
    let (mut at, mut matched) = (0, 0);
    watch(Step::Slide(0));
    while at < text.len() {
        if fits(text, word, at - matched, matched, watch) {
            at += 1;
            matched += 1;
            if matched == word.len() {
                return Some(at - matched);
            }
        } else if matched > 0 {
            // The letters before this place are known. Keep those that are a beginning of the word.
            matched = borders[matched - 1];
            watch(Step::Slide(at - matched));
        } else {
            at += 1;
            watch(Step::Slide(at));
        }
    }
    None
}

/// How far the word can move for each letter of the text under the last letter of the word.
///
/// # Examples
///
/// ```
/// use algorithms::structures::string_search::skips;
///
/// let skips = skips(b"river");
/// // From the last letter back to the i are 3 steps. An x is not in the word.
/// assert_eq!([b'i', b'x'].map(|letter| skips[usize::from(letter)]), [3, 5]);
/// ```
#[must_use]
pub fn skips(word: &[u8]) -> [usize; 256] {
    let mut skips = [word.len(); 256];
    for (i, &letter) in word.iter().enumerate().take(word.len().saturating_sub(1)) {
        skips[usize::from(letter)] = word.len() - 1 - i;
    }
    skips
}

fn use_skips(text: &[u8], word: &[u8], watch: &mut impl FnMut(Step)) -> Option<usize> {
    if word.is_empty() {
        return Some(0);
    }
    let skips = skips(word);
    let mut start = 0;
    while start + word.len() <= text.len() {
        watch(Step::Slide(start));
        if (0..word.len())
            .rev()
            .all(|i| fits(text, word, start, i, watch))
        {
            return Some(start);
        }
        start += skips[usize::from(text[start + word.len() - 1])];
    }
    None
}

fn use_hashes(text: &[u8], word: &[u8], watch: &mut impl FnMut(Step)) -> Option<usize> {
    // The letters are the digits of one large number, of which the lowest 64 bits are kept.
    const BASE: u64 = 0x0000_0100_0000_01b3;
    let add = |hash: u64, &letter: &u8| hash.wrapping_mul(BASE).wrapping_add(letter.into());

    let wanted = word.iter().fold(0, add);
    let mut hash = text.get(..word.len())?.iter().fold(0, add);
    // What the first letter of a piece is worth after all others have come in.
    let first = word
        .iter()
        .fold(1, |worth: u64, _| worth.wrapping_mul(BASE));
    for start in 0..=text.len() - word.len() {
        watch(Step::Slide(start));
        if hash == wanted && (0..word.len()).all(|i| fits(text, word, start, i, watch)) {
            return Some(start);
        }
        if let Some(letter) = text.get(start + word.len()) {
            let gone = first.wrapping_mul(text[start].into());
            hash = add(hash, letter).wrapping_sub(gone);
        }
    }
    None
}
