use algorithms::language::bm25::*;
use algorithms::more_statistic::Pcg32;

/// Texts of random words from `a` to `h`, where the early letters are more frequent.
fn random_texts(random: &mut Pcg32, count: usize) -> Vec<String> {
    (0..count)
        .map(|_| {
            let length = random.below(30);
            let word = |_| char::from(b'a' + random.below(8).min(random.below(8)) as u8);
            (0..length).map(word).flat_map(|c| [c, ' ']).collect()
        })
        .collect()
}

/// The formula of Lucene, straight from the definition, without an index.
fn slow_score(texts: &[String], text: &str, query: &str, k1: f64, b: f64) -> f64 {
    let count = |text: &str, word: &str| text.split_whitespace().filter(|w| *w == word).count();
    let length = |text: &str| text.split_whitespace().count() as f64;
    let n = texts.len() as f64;
    let average = texts.iter().map(|t| length(t)).sum::<f64>() / n;
    let score = |word: &str| {
        let with_word = texts.iter().filter(|t| count(t, word) > 0).count() as f64;
        let f = count(text, word) as f64;
        let idf = (1.0 + (n - with_word + 0.5) / (with_word + 0.5)).ln();
        idf * f * (k1 + 1.0) / (f + k1 * (1.0 - b + b * length(text) / average))
    };
    query.split_whitespace().map(score).sum()
}

#[test]
fn words_are_split_in_every_alphabet() {
    let found = |text| words(text).collect::<Vec<_>>();
    assert_eq!(
        found("Привет, мир! ¿Qué tal?"),
        ["Привет", "мир", "Qué", "tal"]
    );
    assert_eq!(found("don't x2→y3 \u{1f600}"), ["don", "t", "x2", "y3"]);
    assert!(found(" ... \n").is_empty() && found("").is_empty());
}

#[test]
fn the_index_gives_the_same_scores_as_the_formula() {
    let mut random = Pcg32::new(1);
    for round in 0..20 {
        let count = 1 + random.below(60) as usize;
        let texts = random_texts(&mut random, count);
        let mut index = SearchIndex::default();
        texts.iter().for_each(|text| {
            index.add(text);
        });
        let (k1, b) = (random.unit() * 2.0, random.unit());
        let scoring = Scoring::Bm25 { k1, b };
        for query in ["a", "h b", "c g a c", "x", ""] {
            // Everything above zero, sorted in the simple way.
            let mut expected: Vec<(u32, f64)> = (0..)
                .zip(&texts)
                .map(|(i, text)| (i, slow_score(&texts, text, query, k1, b)))
                .filter(|(_, score)| *score > 0.0)
                .collect();
            expected.sort_by(|a, b| b.1.total_cmp(&a.1));
            let limit = [1, 5, 1000][round % 3];
            let hits = index.search(query, limit, scoring);
            assert_eq!(hits.len(), expected.len().min(limit));
            for (hit, (_, score)) in hits.iter().zip(&expected) {
                assert!((hit.score - score).abs() < 1e-9);
                let own = slow_score(&texts, &texts[hit.text as usize], query, k1, b);
                assert!((hit.score - own).abs() < 1e-9);
                let parts = index.explain(query, hit.text, scoring);
                let sum: f64 = parts.iter().map(|p| p.rarity * p.weight).sum();
                assert!((hit.score - sum).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn equal_scores_keep_the_order_of_the_texts() {
    let scores = [1.0, 3.0, 0.0, 3.0, 2.0, 3.0];
    let numbers = |limit| {
        best(&scores, limit)
            .iter()
            .map(|h| h.text)
            .collect::<Vec<_>>()
    };
    assert_eq!(numbers(2), [1, 3]);
    assert_eq!(numbers(10), [1, 3, 5, 4, 0]);
    assert!(numbers(0).is_empty());
}

#[test]
fn the_settings_do_what_they_promise() {
    let weight = |k1, b, count, length| Scoring::Bm25 { k1, b }.weight(count, length, 10.0);
    // k1 = 0: a word is there or not. b = 0: the length does not matter.
    assert_eq!(weight(0.0, 0.75, 1, 50), weight(0.0, 0.75, 9, 5));
    assert_eq!(weight(1.2, 0.0, 3, 5), weight(1.2, 0.0, 3, 500));
    assert!(weight(1.2, 0.75, 1_000_000, 10) < 2.2);
    // A word in every text still counts a little for BM25, and nothing for TF-IDF.
    assert!(Scoring::default().rarity(100, 100) > 0.0);
    assert_eq!(Scoring::TfIdf.rarity(100, 100), 0.0);
    // One text of a million: ln(1 + 999999.5 / 1.5).
    let rare = Scoring::default().rarity(1_000_000, 1);
    assert!((rare - 13.410_045).abs() < 1e-5, "{rare}");
}

/// The page about search allows k1 from 0 to 3 and b from 0 to 1.
#[test]
fn every_setting_of_the_page_gives_a_usable_score() {
    let mut index = SearchIndex::default();
    for text in ["", "a", "a a a a a a a a a a", "b c d e f g h i j k l m"] {
        index.add(text);
    }
    for k1 in [0.0, 0.05, 3.0] {
        for b in [0.0, 1.0] {
            let hits = index.search("a b", 9, Scoring::Bm25 { k1, b });
            assert_eq!(hits.len(), 3, "k1 = {k1}, b = {b}");
            for hit in hits {
                assert!(hit.score > 0.0 && hit.score < 20.0, "{}", hit.score);
            }
        }
    }
}

#[test]
fn an_empty_index_finds_nothing() {
    let mut index = SearchIndex::default();
    assert!(index.search("a", 10, Scoring::default()).is_empty());
    index.add("");
    assert!(index.search("a", 10, Scoring::default()).is_empty());
    index.add("Ärger ÄRGER ärger");
    assert_eq!(index.list("ärger"), [Posting { text: 1, count: 3 }]);
    assert_eq!(index.search("äRGER", 10, Scoring::default())[0].text, 1);
}
