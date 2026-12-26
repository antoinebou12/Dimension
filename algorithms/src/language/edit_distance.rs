//! Edit distance: how many letters must change to turn one word into another?
//!
//! An edit replaces, inserts or deletes one letter. The table of all distances between the starts
//! of both words has a simple rule: each cell is one step away from its neighbors on the left,
//! above and diagonally. So `n` × `m` steps find the best way, although there are very many ways.
//!
//! Levenshtein, *Binary codes capable of correcting deletions, insertions, and reversals*, 1966.
//! Wagner and Fischer, *The String-to-String Correction Problem*, 1974.

/// Smallest number of edits from `a` to `b`. Keeps one row of the table, not all of it.
///
/// Works for letters as well as for whole words, because it only compares.
///
/// # Examples
///
/// ```
/// use algorithms::language::edit_distance::distance;
///
/// let letters = |word: &str| word.chars().collect::<Vec<_>>();
/// assert_eq!(distance(&letters("kitten"), &letters("sitting")), 3);
/// assert_eq!(distance(&["so", "we", "go"], &["we", "go", "up"]), 2);
/// ```
#[must_use]
pub fn distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    // From nothing to the first `j` letters of `b` takes `j` insertions.
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        // The cell above on the left, which the new row would overwrite.
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = cell(diagonal, above, row[j], x == y);
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The rule of the table: a letter that fits is free, and everything else costs one edit.
#[inline]
fn cell(diagonal: usize, above: usize, left: usize, same: bool) -> usize {
    let replaced = diagonal + usize::from(!same);
    replaced.min(above + 1).min(left + 1)
}

/// The whole table, row by row. It has `a.len() + 1` rows and `b.len() + 1` columns, and the cell
/// in row `i` and column `j` is the distance between the first `i` letters of `a` and the first `j`
/// letters of `b`.
#[must_use]
pub fn table<T: PartialEq>(a: &[T], b: &[T]) -> Vec<usize> {
    let width = b.len() + 1;
    let mut cells: Vec<usize> = (0..=b.len()).collect();
    cells.reserve(a.len() * width);
    for (i, x) in a.iter().enumerate() {
        cells.push(i + 1);
        for y in b {
            let left = cells.len() - 1;
            let above = left + 1 - width;
            cells.push(cell(cells[above - 1], cells[above], cells[left], x == y));
        }
    }
    cells
}

/// One step on the way from `a` to `b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Both words have the same letter here.
    Keep,
    /// Another letter takes the place of the letter of `a`.
    Replace,
    /// `b` has one more letter here.
    Insert,
    /// `a` has one more letter here.
    Delete,
}

/// The edits from `a` to `b`, from the first letter to the last.
///
/// Walks back through the [`table`] from its last cell and asks each time where the number came
/// from. There can be several ways with the same number of edits, and this returns one of them.
///
/// # Examples
///
/// ```
/// use algorithms::language::edit_distance::{edits, Edit::*};
///
/// let letters = |word: &str| word.chars().collect::<Vec<_>>();
/// let way = edits(&letters("cart"), &letters("cats"));
/// assert_eq!(way, [Keep, Keep, Delete, Keep, Insert]);
/// ```
#[must_use]
pub fn edits<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Edit> {
    let table = table(a, b);
    let width = b.len() + 1;
    let (mut i, mut j) = (a.len(), b.len());
    let mut way = Vec::with_capacity(a.len().max(b.len()));
    while i > 0 || j > 0 {
        let here = table[i * width + j];
        let same = i > 0 && j > 0 && a[i - 1] == b[j - 1];
        let edit = if same && here == table[(i - 1) * width + j - 1] {
            Edit::Keep
        } else if i > 0 && here == table[(i - 1) * width + j] + 1 {
            Edit::Delete
        } else if j > 0 && here == table[i * width + j - 1] + 1 {
            Edit::Insert
        } else {
            Edit::Replace
        };
        i -= usize::from(edit != Edit::Insert);
        j -= usize::from(edit != Edit::Delete);
        way.push(edit);
    }
    way.reverse();
    way
}

/// The words of a list that are closest to `word`, with their distances. Words that are more than
/// `most` edits away are left out, and words with the same distance stay in the order of the list.
///
/// So put common words first, and the result is a list of suggestions for a typing mistake.
///
/// # Examples
///
/// ```
/// use algorithms::language::edit_distance::suggestions;
///
/// let words = ["the", "house", "there", "tree"];
/// assert_eq!(suggestions("thre", &words, 1, 3), [("the", 1), ("there", 1)]);
/// ```
#[must_use]
pub fn suggestions<'a>(
    word: &str,
    list: &[&'a str],
    most: usize,
    limit: usize,
) -> Vec<(&'a str, usize)> {
    let word: Vec<char> = word.chars().collect();
    let mut candidate = Vec::new();
    let mut found = Vec::new();
    for &other in list {
        candidate.clear();
        candidate.extend(other.chars());
        // Each missing letter is an insertion, so a very different length cannot be close.
        if word.len().abs_diff(candidate.len()) <= most {
            let edits = distance(&word, &candidate);
            if edits <= most {
                found.push((other, edits));
            }
        }
    }
    found.sort_by_key(|&(_, edits)| edits);
    found.truncate(limit);
    found
}
