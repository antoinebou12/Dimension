//! Recommendations: guess how many stars a person would give, from the stars of others.
//!
//! A guess for an empty cell takes filled cells of similar people, of things with similar ratings, or
//! of things with similar tags. It uses how far the stars are from the average of each person, since
//! some people give five stars to nearly everything.
//!
//! Resnick et al., *GroupLens: an open architecture for collaborative filtering of netnews*, 1994,
//! compared people. Sarwar et al., *Item-based collaborative filtering recommendation algorithms*,
//! 2001, compared things, with the adjusted cosine that is used here.

/// A table of ratings with a row for each person, and tags for the things.
#[derive(Debug, Clone, PartialEq)]
pub struct Ratings {
    things: usize,
    /// Row by row. `None` is an empty cell.
    stars: Vec<Option<f64>>,
    /// Row by row for each thing, with one number for each tag.
    tags: Vec<f64>,
}

/// The table or the list of tags does not have the right number of values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongSize;

impl std::fmt::Display for WrongSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the table needs full rows, and all things need the same number of tags")
    }
}

impl std::error::Error for WrongSize {}

/// Where the similar cells come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Other people who rated the same thing.
    People,
    /// Other things that the same person rated, compared by the ratings of everyone.
    Things,
    /// Other things that the same person rated, compared by their tags.
    Tags,
}

/// A filled cell that takes part in a guess.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Neighbor {
    /// Number of the other person, or of the other thing.
    pub index: usize,
    /// How alike both are, above 0 and up to 1.
    pub similarity: f64,
    /// Stars in the cell, minus the average of the person who gave them.
    pub above_average: f64,
}

/// A guess with everything that it is made of.
#[derive(Debug, Clone, PartialEq)]
pub struct Guess {
    /// The guessed number of stars, from 1 to 5.
    pub stars: f64,
    /// Average of all stars that the person gave.
    pub average: f64,
    /// The cells that were used, the most similar one first. Without any, the guess is the average.
    pub neighbors: Vec<Neighbor>,
}

/// Similarities from few common ratings are mostly luck, so `n` of them count n / (n + this).
const DOUBT: f64 = 2.0;

impl Ratings {
    /// A table with one row of `things` cells for each person, and tags for each thing.
    ///
    /// # Errors
    ///
    /// If the last row is not full, or if the tags cannot be shared equally by all things.
    pub fn new(things: usize, stars: Vec<Option<f64>>, tags: Vec<f64>) -> Result<Self, WrongSize> {
        let full = |list: usize| things > 0 && list.is_multiple_of(things);
        if full(stars.len()) && full(tags.len()) {
            Ok(Self {
                things,
                stars,
                tags,
            })
        } else {
            Err(WrongSize)
        }
    }

    /// Number of rows.
    #[must_use]
    pub fn people(&self) -> usize {
        self.stars.len() / self.things
    }

    /// Number of columns.
    #[must_use]
    pub fn things(&self) -> usize {
        self.things
    }

    /// The stars in a cell.
    ///
    /// # Panics
    ///
    /// If the cell is outside of the table.
    #[must_use]
    pub fn get(&self, person: usize, thing: usize) -> Option<f64> {
        assert!(thing < self.things, "there is no thing {thing}");
        self.stars[person * self.things + thing]
    }

    /// Fills or empties a cell.
    ///
    /// # Panics
    ///
    /// If the cell is outside of the table.
    pub fn set(&mut self, person: usize, thing: usize, stars: Option<f64>) {
        assert!(thing < self.things, "there is no thing {thing}");
        self.stars[person * self.things + thing] = stars;
    }

    /// Average of the stars that a person gave, or 3 if there are none.
    #[must_use]
    pub fn average(&self, person: usize) -> f64 {
        mean((0..self.things).filter_map(|thing| self.get(person, thing))).unwrap_or(3.0)
    }

    /// Stars of a cell minus the average of the person.
    fn above_average(&self, person: usize, thing: usize) -> Option<f64> {
        Some(self.get(person, thing)? - self.average(person))
    }

    /// How alike two people rate, from −1 to 1. It is the cosine between their rows, in stars above
    /// the average of each, over the things that both have rated.
    #[must_use]
    pub fn alike_people(&self, a: usize, b: usize) -> f64 {
        let pair = |thing| Some((self.above_average(a, thing)?, self.above_average(b, thing)?));
        careful_cosine((0..self.things).filter_map(pair))
    }

    /// How alike two things are rated, from −1 to 1, over the people who rated both.
    #[must_use]
    pub fn alike_things(&self, a: usize, b: usize) -> f64 {
        let pair = |who| Some((self.above_average(who, a)?, self.above_average(who, b)?));
        careful_cosine((0..self.people()).filter_map(pair))
    }

    /// Cosine between the tags of two things, from 0 to 1 if no tag is negative.
    #[must_use]
    pub fn alike_tags(&self, a: usize, b: usize) -> f64 {
        let size = self.tags.len() / self.things;
        let row = |thing: usize| &self.tags[thing * size..][..size];
        cosine(row(a).iter().copied().zip(row(b).iter().copied())).0
    }

    /// Guesses the stars of a cell from the `count` most similar cells. The own value of the cell is
    /// never used, so this also tests how good the guesses are.
    ///
    /// The guess is average + Σ similarity · (stars above the average) / Σ similarity. Neighbors that
    /// are not alike at all, with a similarity of 0 or below, are left out.
    ///
    /// # Panics
    ///
    /// If the cell is outside of the table.
    #[must_use]
    pub fn guess(&self, person: usize, thing: usize, method: Method, count: usize) -> Guess {
        if self.get(person, thing).is_some() {
            let mut without = self.clone();
            without.set(person, thing, None);
            return without.guess(person, thing, method, count);
        }
        let others = match method {
            Method::People => self.people(),
            Method::Things | Method::Tags => self.things,
        };
        let neighbor = |index: usize| {
            let (above_average, similarity) = match method {
                Method::People => (
                    self.above_average(index, thing)?,
                    self.alike_people(person, index),
                ),
                Method::Things => (
                    self.above_average(person, index)?,
                    self.alike_things(thing, index),
                ),
                Method::Tags => (
                    self.above_average(person, index)?,
                    self.alike_tags(thing, index),
                ),
            };
            Some(Neighbor {
                index,
                similarity,
                above_average,
            })
        };
        let mut neighbors: Vec<_> = (0..others)
            .filter_map(neighbor)
            .filter(|n| n.similarity > 0.0)
            .collect();
        neighbors.sort_by(|a, b| b.similarity.total_cmp(&a.similarity));
        neighbors.truncate(count);
        let weights: f64 = neighbors.iter().map(|n| n.similarity).sum();
        let pull = neighbors.iter().map(|n| n.similarity * n.above_average);
        let pull: f64 = pull.sum();
        let average = self.average(person);
        let stars = if weights > 0.0 {
            average + pull / weights
        } else {
            average
        };
        Guess {
            stars: stars.clamp(1.0, 5.0),
            average,
            neighbors,
        }
    }

    /// Guesses for all empty cells of a person, the best one first: number of the thing and guess.
    ///
    /// # Panics
    ///
    /// If there is no such person.
    #[must_use]
    pub fn recommend(&self, person: usize, method: Method, count: usize) -> Vec<(usize, Guess)> {
        let empty = (0..self.things).filter(|&thing| self.get(person, thing).is_none());
        let mut found: Vec<_> = empty
            .map(|thing| (thing, self.guess(person, thing, method, count)))
            .collect();
        found.sort_by(|a, b| b.1.stars.total_cmp(&a.1.stars));
        found
    }

    /// How many stars the guesses are wrong on average. Each filled cell is hidden once and guessed
    /// from all others.
    #[must_use]
    pub fn error(&self, method: Method, count: usize) -> f64 {
        self.average_error(|person, thing| self.guess(person, thing, method, count).stars)
    }

    /// The same error for the simplest guess: the average that the others gave to the thing.
    #[must_use]
    pub fn error_of_average(&self) -> f64 {
        self.average_error(|person, thing| {
            let others = (0..self.people()).filter(|&other| other != person);
            mean(others.filter_map(|other| self.get(other, thing))).unwrap_or(3.0)
        })
    }

    fn average_error(&self, guess: impl Fn(usize, usize) -> f64) -> f64 {
        let cells = (0..self.stars.len()).map(|cell| (cell / self.things, cell % self.things));
        let wrong = |(person, thing)| Some((self.get(person, thing)? - guess(person, thing)).abs());
        mean(cells.filter_map(wrong)).unwrap_or(0.0)
    }
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), v| (sum + v, count + 1.0));
    (count > 0.0).then_some(sum / count)
}

/// Cosine between two lists of numbers, and their length. Without any direction it is 0.
fn cosine(pairs: impl Iterator<Item = (f64, f64)>) -> (f64, usize) {
    let (mut dot, mut a, mut b, mut count) = (0.0, 0.0, 0.0, 0);
    for (x, y) in pairs {
        dot += x * y;
        a += x * x;
        b += y * y;
        count += 1;
    }
    let lengths = f64::sqrt(a * b);
    (if lengths > 1e-12 { dot / lengths } else { 0.0 }, count)
}

/// The cosine, made smaller if it comes from few pairs.
fn careful_cosine(pairs: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (value, count) = cosine(pairs);
    value * count as f64 / (count as f64 + DOUBT)
}
