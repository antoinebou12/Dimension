//! Word vectors, which learn from sentences that follow simple rules.

use algorithms::language::word_vectors::{
    SkipGram, compare, cosine, count_neighbors, make_unit, nearest, positive_mutual_information,
    project, widest_view,
};
use algorithms::more_statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// Groups of words that can take each other's place in a sentence.
const GROUPS: [&[&str]; 8] = [
    &["cat", "dog", "horse", "cow"],
    &["girl", "boy", "woman", "man"],
    &["bread", "fish", "soup", "apples"],
    &["red", "green", "blue", "yellow"],
    &["house", "boat", "door", "chair"],
    &["garden", "forest", "village", "field"],
    &[
        "eats", "likes", "paints", "builds", "sleeps", "runs", "waits",
    ],
    &["the", "in"],
];
const WINDOW: usize = 2;
const NEGATIVES: usize = 5;

/// Number of a word: its group and its place in the group.
fn number(word: &str) -> u32 {
    let mut all = GROUPS.iter().flat_map(|group| group.iter());
    all.position(|w| *w == word).expect("a word of the groups") as u32
}

/// One sentence of a random kind, with random words from the right groups.
fn sentence(random: &mut Pcg32) -> Vec<u32> {
    // One word from each of the first six groups.
    let [animal, person, food, color, thing, place] = [0, 1, 2, 3, 4, 5].map(|group| {
        let words: &[&str] = GROUPS[group];
        words[random.below(words.len() as u32) as usize]
    });
    let mut either = |a, b| if random.below(2) == 0 { a } else { b };
    let (eater, eats) = (either(animal, person), either("eats", "likes"));
    let (makes, moves) = (either("paints", "builds"), either("sleeps", "runs"));
    let words = match random.below(4) {
        0 => vec!["the", eater, eats, food],
        1 => vec!["the", person, makes, "the", color, thing],
        2 => vec!["the", animal, moves, "in", "the", place],
        _ => vec!["the", person, "waits", "in", "the", place],
    };
    words.into_iter().map(number).collect()
}

/// Skip-gram on made-up sentences, with the view that a picture needs.
#[wasm_bindgen]
pub struct WordArrows {
    sentences: Vec<Vec<u32>>,
    next: usize,
    model: SkipGram,
    axes: Vec<f32>,
}

#[wasm_bindgen]
impl WordArrows {
    /// Writes `count` sentences and starts with random arrows of `size` numbers.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, size: usize, seed: u32) -> Result<Self, String> {
        if !(1..=100_000).contains(&count) || !(2..=64).contains(&size) {
            return Err("this needs 1 to 100000 sentences and 2 to 64 numbers".into());
        }
        let mut random = Pcg32::new(seed.into());
        let sentences: Vec<_> = (0..count).map(|_| sentence(&mut random)).collect();
        let mut counts = vec![0; word_count()];
        for &word in sentences.iter().flatten() {
            counts[word as usize] += 1;
        }
        let mut axes: Vec<f32> = (0..2 * size).map(|_| random.unit_f32() - 0.5).collect();
        let model = SkipGram::new(&counts, size, u64::from(seed) + 1);
        widest_view(&directions(&model), size, &mut axes, 30);
        Ok(Self {
            sentences,
            next: 0,
            model,
            axes,
        })
    }

    /// Learns from the next `count` sentences, again from the first one after the last one. Returns
    /// the average loss of a pair.
    pub fn learn(&mut self, count: usize, rate: f32) -> f32 {
        let (mut loss, mut pairs) = (0.0, 0);
        for _ in 0..count {
            let sentence = &self.sentences[self.next];
            let result = self.model.learn(sentence, WINDOW, NEGATIVES, rate);
            loss += result.0;
            pairs += result.1;
            self.next = (self.next + 1) % self.sentences.len();
        }
        widest_view(
            &directions(&self.model),
            self.model.size(),
            &mut self.axes,
            2,
        );
        loss / pairs.max(1) as f32
    }

    /// One of the sentences.
    pub fn sentence(&self, number: usize) -> String {
        let sentence = &self.sentences[number % self.sentences.len()];
        let names = word_names();
        let words: Vec<_> = sentence.iter().map(|&w| &*names[w as usize]).collect();
        words.join(" ")
    }

    /// Place of the arrow of each word in the flat view, x and y. The arrows are 1 long before the
    /// view makes them flat, because only their direction counts.
    pub fn places(&self) -> Vec<f32> {
        project(&directions(&self.model), self.model.size(), &self.axes)
    }

    /// The numbers in the arrow of a word.
    pub fn arrow(&self, word: usize) -> Result<Vec<f32>, String> {
        let size = self.model.size();
        let arrow = self.model.vectors().chunks_exact(size).nth(word);
        let arrow = arrow.map(<[f32]>::to_vec);
        arrow.ok_or_else(|| format!("there is no word {word}"))
    }

    /// The words that point in the most similar direction: number and cosine for each.
    pub fn nearest(&self, word: usize, limit: usize) -> Result<Vec<f32>, String> {
        self.arrow(word)?;
        let found = nearest(self.model.vectors(), self.model.size(), word, limit);
        Ok(found.iter().flat_map(|&(w, c)| [w as f32, c]).collect())
    }

    /// How often each word (row) has each other one (column) at most two places away.
    #[wasm_bindgen(js_name = neighborCounts)]
    pub fn neighbor_counts(&self) -> Vec<f32> {
        let sentences: Vec<&[u32]> = self.sentences.iter().map(Vec::as_slice).collect();
        count_neighbors(&sentences, word_count(), WINDOW)
    }

    /// The same counts, compared with chance.
    #[wasm_bindgen(js_name = mutualInformation)]
    pub fn mutual_information(&self) -> Vec<f32> {
        positive_mutual_information(&self.neighbor_counts(), word_count())
    }
}

/// The arrows of all words, made 1 long.
fn directions(model: &SkipGram) -> Vec<f32> {
    let mut vectors = model.vectors().to_vec();
    vectors.chunks_exact_mut(model.size()).for_each(make_unit);
    vectors
}

fn word_count() -> usize {
    GROUPS.iter().map(|group| group.len()).sum()
}

/// All words of the made-up sentences.
#[wasm_bindgen(js_name = arrowWords)]
pub fn word_names() -> Vec<String> {
    let all = GROUPS.iter().flat_map(|group| group.iter());
    all.map(ToString::to_string).collect()
}

/// The group of each word, from 0 to 7.
#[wasm_bindgen(js_name = arrowGroups)]
pub fn word_groups() -> Vec<usize> {
    let groups = GROUPS.iter().enumerate();
    groups.flat_map(|(i, group)| vec![i; group.len()]).collect()
}

/// Learns from one pair. `arrows` has the arrow of the word in the middle, the arrow of its real
/// neighbor and then the arrows of random words, with two numbers each. Returns all arrows after
/// the step, and then the loss of each comparison before it.
#[wasm_bindgen(js_name = pullArrows)]
pub fn pull_arrows(arrows: &[f32], rate: f32) -> Result<Vec<f32>, String> {
    if arrows.len() < 4 || !arrows.len().is_multiple_of(2) {
        return Err("this needs at least two arrows with two numbers each".into());
    }
    let mut result = arrows.to_vec();
    let mut change = [0.0; 2];
    let (center, others) = result.split_at_mut(2);
    let mut losses = Vec::new();
    for (i, other) in others.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        losses.push(compare(center, other, i == 0, rate, &mut change));
    }
    center[0] += change[0];
    center[1] += change[1];
    result.extend(losses);
    Ok(result)
}

/// Cosine of the angle between two arrows.
#[wasm_bindgen(js_name = arrowCosine)]
pub fn arrow_cosine(a: &[f32], b: &[f32]) -> f32 {
    cosine(a, b)
}
