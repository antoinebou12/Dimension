//! Recommendations from a table of ratings.

use algorithms::learning::recommender::{Guess, Method, Ratings};
use wasm_bindgen::prelude::*;

fn method(name: &str) -> Result<Method, String> {
    match name {
        "people" => Ok(Method::People),
        "things" => Ok(Method::Things),
        "tags" => Ok(Method::Tags),
        _ => Err(format!("there is no method {name}")),
    }
}

/// A table with a row for each person. An empty cell is 0.
#[wasm_bindgen]
pub struct Recommender {
    ratings: Ratings,
}

#[wasm_bindgen]
impl Recommender {
    /// A table from its rows, with the tags of each thing.
    #[wasm_bindgen(constructor)]
    pub fn new(things: usize, stars: &[f64], tags: Vec<f64>) -> Result<Self, String> {
        let cells = stars.iter().map(|&s| (s > 0.0).then_some(s)).collect();
        let ratings = Ratings::new(things, cells, tags).map_err(|e| e.to_string())?;
        Ok(Self { ratings })
    }

    fn check(&self, person: usize, thing: usize) -> Result<(), String> {
        if person < self.ratings.people() && thing < self.ratings.things() {
            Ok(())
        } else {
            Err(format!("there is no cell {person}, {thing}"))
        }
    }

    /// Changes a cell. 0 empties it.
    pub fn set(&mut self, person: usize, thing: usize, stars: f64) -> Result<(), String> {
        self.check(person, thing)?;
        let stars = (stars > 0.0).then_some(stars);
        self.ratings.set(person, thing, stars);
        Ok(())
    }

    /// The guess for a cell: its stars, the average of the person, and then three numbers for each
    /// neighbor: its index, its similarity, and its stars above the average.
    pub fn guess(
        &self,
        person: usize,
        thing: usize,
        name: &str,
        count: usize,
    ) -> Result<Vec<f64>, String> {
        self.check(person, thing)?;
        let guess = self.ratings.guess(person, thing, method(name)?, count);
        Ok(flat(&guess))
    }

    /// The best guesses for the empty cells of a person: number of the thing and stars.
    pub fn recommend(&self, person: usize, name: &str, count: usize) -> Result<Vec<f64>, String> {
        self.check(person, 0)?;
        let found = self.ratings.recommend(person, method(name)?, count);
        let pairs = found.iter();
        Ok(pairs
            .flat_map(|(thing, guess)| [*thing as f64, guess.stars])
            .collect())
    }

    /// Similarity of a person to all others, or of a thing to all others.
    pub fn alike(&self, index: usize, name: &str) -> Result<Vec<f64>, String> {
        let r = &self.ratings;
        let method = method(name)?;
        let all = match method {
            Method::People => r.people(),
            Method::Things | Method::Tags => r.things(),
        };
        if index >= all {
            return Err(format!("there is no number {index}"));
        }
        let alike = |other| match method {
            Method::People => r.alike_people(index, other),
            Method::Things => r.alike_things(index, other),
            Method::Tags => r.alike_tags(index, other),
        };
        Ok((0..all).map(alike).collect())
    }

    /// How many stars the guesses are wrong on average, if each filled cell is hidden once. The name
    /// `average` is for the simplest guess, the average that the others gave to the thing.
    pub fn error(&self, name: &str, count: usize) -> Result<f64, String> {
        Ok(match name {
            "average" => self.ratings.error_of_average(),
            _ => self.ratings.error(method(name)?, count),
        })
    }
}

fn flat(guess: &Guess) -> Vec<f64> {
    let mut numbers = vec![guess.stars, guess.average];
    for n in &guess.neighbors {
        numbers.extend([n.index as f64, n.similarity, n.above_average]);
    }
    numbers
}
