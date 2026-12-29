use algorithms::language::bm25::Hit;
use algorithms::learning::rag::*;
use std::collections::HashMap;

const HUT: &str = "# Beds
A bed costs 28 euros. Children under twelve pay half. Bring your own sleeping bag.
# Way up
The path starts at the chapel. The last bus leaves at 18:40, and on Sundays at 17:10. Dogs are welcome.
# Power
The power comes from the sun. If the lights go out, check the red switch.";

const RANKS: Merge = Merge::Ranks { k: 60.0 };

fn retriever(text: &str, size: usize, overlap: usize) -> Retriever {
    Retriever::new(Document::split(text), Cut::new(size, overlap).unwrap())
}

/// The first sentence of the answer.
fn answer(retriever: &Retriever, question: &str) -> Option<String> {
    let found = retriever.search(question, RANKS);
    let sources: Vec<u32> = found.iter().map(|hit| hit.text).take(3).collect();
    let quote = retriever.quote(question, &sources, 1).pop()?;
    let text = retriever.documents()[quote.document].passage(&quote.words);
    let source = sources[quote.source] as usize;
    assert!(retriever.passage(source).contains(text), "wrong source");
    Some(text.to_owned())
}

#[test]
fn chunks_cover_every_word_and_share_the_overlap() {
    for words in 0..40 {
        for (size, overlap) in (1..10).flat_map(|size| (0..size).map(move |o| (size, o))) {
            let ranges = Cut::new(size, overlap).unwrap().ranges(words);
            assert_eq!(ranges.first().map_or(0, |r| r.start), 0);
            assert_eq!(ranges.last().map_or(0, |r| r.end), words);
            for pair in ranges.windows(2) {
                assert_eq!(pair[0].len(), size, "only the last one may be short");
                assert_eq!(pair[0].end - pair[1].start, overlap);
            }
        }
    }
    assert_eq!(Cut::new(5, 5), Err(BadCut));
}

/// Calculated by hand for the rankings A B C and C A. The size of the scores must not matter.
#[test]
fn fusion_of_ranks_follows_the_formula() {
    let hit = |text, score| Hit { text, score };
    let first = vec![hit(0, 900.0), hit(1, 0.2), hit(2, 0.1)];
    let merged = fuse_ranks(&[first, vec![hit(2, 0.9), hit(0, 0.8)]], 4, 60.0);
    let expected = [
        (0, 1.0 / 61.0 + 1.0 / 62.0),
        (2, 1.0 / 63.0 + 1.0 / 61.0),
        (1, 1.0 / 62.0),
    ];
    assert_eq!(merged.len(), 3, "a text in no ranking is not found");
    for (hit, (text, score)) in merged.iter().zip(expected) {
        assert_eq!(hit.text, text);
        assert!((hit.score - score).abs() < 1e-15);
    }
}

/// The cosine from its definition.
fn slow_cosine(texts: &[Vec<String>], question: &[String], text: &[String]) -> f64 {
    let count = |words: &[String]| {
        let mut found: HashMap<[char; 3], f64> = HashMap::new();
        for group in words.iter().flat_map(|w| triples(w)) {
            *found.entry(group).or_default() += 1.0;
        }
        found
    };
    let rarity = |group: &[char; 3]| {
        let with = texts
            .iter()
            .filter(|t| count(t).contains_key(group))
            .count();
        1.0 + (texts.len() as f64 / with.max(1) as f64).ln()
    };
    let (q, t) = (count(question), count(text));
    let length = |all: &HashMap<[char; 3], f64>| {
        let squares = all.iter().map(|(g, n)| (n * rarity(g)).powi(2));
        squares.sum::<f64>().sqrt()
    };
    let shared = q
        .iter()
        .filter_map(|(g, n)| Some(n * t.get(g)? * rarity(g).powi(2)));
    shared.sum::<f64>() / (length(&q) * length(&t))
}

#[test]
fn the_letter_index_gives_the_cosine_of_the_definition() {
    let words = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let texts = [
        "red dogs bark",
        "a dog and a cat",
        "cats sleep",
        "red red wine",
    ]
    .map(words);
    let index = LetterIndex::new(&texts);
    for question in ["dog", "cats and dogs", "winery zebra", "red red wine"].map(words) {
        for (text, cosine) in texts.iter().zip(index.similarities(&question)) {
            assert!((cosine - slow_cosine(&texts, &question, text)).abs() < 1e-12);
        }
    }
}

#[test]
fn letters_find_other_forms_of_a_word_and_all_parts_add_up() {
    let hut = retriever(HUT, 12, 4);
    let question = "Can I bring a dog?";
    assert_eq!(hut.question_words(question), ["bring", "dog"]);
    let has_dogs = |hit: &Hit| hut.passage(hit.text as usize).contains("Dogs");
    let (words, letters) = (hut.by_words(question), hut.by_letters(question));
    assert!(!words.iter().any(has_dogs) && letters.iter().any(has_dogs));

    let parts = |hit: &Hit| hut.explain(question, hit.text as usize);
    for hit in &words {
        let sum: f64 = parts(hit).iter().map(|(p, _)| p.rarity * p.weight).sum();
        assert!((sum - hit.score).abs() < 1e-12);
    }
    for hit in &letters {
        let sum: f64 = parts(hit).iter().map(|(_, cosine)| cosine).sum();
        assert!((sum - hit.score).abs() < 1e-12);
    }
}

#[test]
fn the_answer_is_a_sentence_of_a_source_or_nothing() {
    let hut = retriever(HUT, 40, 10);
    let ask = |question| answer(&hut, question);
    let bus = "The last bus leaves at 18:40, and on Sundays at 17:10.";
    assert_eq!(ask("When does the last bus leave?").as_deref(), Some(bus));
    let switch = "If the lights go out, check the red switch.";
    assert_eq!(ask("The lights are out!").as_deref(), Some(switch));
    for question in ["Who won the football match?", "Is this the one?", ""] {
        assert_eq!(ask(question), None, "{question}");
    }
    let prompt = hut.prompt("What does a bed cost?", &[1, 0]);
    assert!(prompt.contains("\n[1] Way up: The path") && prompt.contains("\n[2] Beds: A bed"));
    assert!(prompt.ends_with("Question: What does a bed cost?\nAnswer:"));
}

/// The first cut is in the middle of the answer.
#[test]
fn the_overlap_saves_a_sentence_that_is_cut_in_two() {
    let text = "# T\nThis text is short. The key hangs behind the door. That was all.";
    let ask = |overlap| answer(&retriever(text, 8, overlap), "Where does the key hang?");
    assert_eq!(ask(0), None);
    assert_eq!(ask(5).as_deref(), Some("The key hangs behind the door."));
}
