//! Searching for a word, step by step.

use super::{unknown, within};
use algorithms::more_statistic::Pcg32;
use algorithms::structures::string_search::{self, Method, Step};
use wasm_bindgen::prelude::*;

fn method(name: &str) -> Result<Method, String> {
    Ok(match name {
        "naive" => Method::Naive,
        "kmp" => Method::KnuthMorrisPratt,
        "horspool" => Method::Horspool,
        "rabinKarp" => Method::RabinKarp,
        _ => return unknown("algorithm", name),
    })
}

/// All steps of a search. The first number is the place of the word plus 1, or 0. Then three numbers
/// for each step: `0, start, 0` moves the word, and `1, a, b` compares place a of the text with
/// place b of the word.
#[wasm_bindgen(js_name = searchSteps)]
pub fn search_steps(name: &str, text: &[u8], word: &[u8]) -> Result<Vec<u32>, String> {
    within("the length", text.len() as u32, 0..=10_000)?;
    let mut steps = vec![0];
    let place = string_search::search_watched(method(name)?, text, word, &mut |step| {
        steps.extend(match step {
            Step::Slide(start) => [0, start as u32, 0],
            Step::Compare { text, word } => [1, text as u32, word as u32],
        });
    });
    steps[0] = place.map_or(0, |place| place as u32 + 1);
    Ok(steps)
}

/// The table of Knuth, Morris and Pratt.
#[wasm_bindgen(js_name = searchBorders)]
pub fn search_borders(word: &[u8]) -> Vec<u32> {
    let borders = string_search::borders(word);
    borders.into_iter().map(|length| length as u32).collect()
}

/// The table of Horspool, with one number for each byte.
#[wasm_bindgen(js_name = searchSkips)]
pub fn search_skips(word: &[u8]) -> Vec<u32> {
    let skips = string_search::skips(word);
    skips.into_iter().map(|skip| skip as u32).collect()
}

/// Compared letters per letter of the text, when a word of this length is the last thing in the text.
///
/// The text has 20 000 random letters out of `letters` different ones, and the word is random too.
/// Returns an average over 20 words.
#[wasm_bindgen(js_name = searchCost)]
pub fn search_cost(name: &str, letters: u32, word_length: u32) -> Result<f64, String> {
    let method = method(name)?;
    let letters = within("the letters", letters, 1..=256)? as u32;
    let length = within("the length of the word", word_length, 1..=1000)?;
    let mut random = Pcg32::new(1);
    let mut piece = |length| -> Vec<u8> {
        let letter = |_| random.below(letters) as u8;
        (0..length).map(letter).collect()
    };
    let (mut compared, mut read) = (0, 0);
    for _ in 0..20 {
        let word = piece(length);
        let text = [piece(20_000), word.clone()].concat();
        let place = string_search::search_watched(method, &text, &word, &mut |step| {
            compared += u32::from(matches!(step, Step::Compare { .. }));
        });
        read += place.map_or(text.len(), |place| place + length);
    }
    Ok(f64::from(compared) / read as f64)
}
