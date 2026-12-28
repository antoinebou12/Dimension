use algorithms::more_statistic::Pcg32;
use algorithms::structures::string_search::*;

type Search = fn(&[u8], &[u8]) -> Option<usize>;
const ALL: [Search; 4] = [naive, knuth_morris_pratt, horspool, rabin_karp];

/// The place, and how many letters were compared. Also checks that the steps make sense.
fn count(method: Method, text: &[u8], word: &[u8]) -> (Option<usize>, usize) {
    let mut compared = 0;
    let mut start = 0;
    let place = search_watched(method, text, word, &mut |step| match step {
        Step::Slide(to) => {
            assert!(to >= start && to <= text.len());
            start = to;
        }
        Step::Compare { text, word } => {
            assert_eq!(text, start + word, "{method:?}");
            compared += 1;
        }
    });
    if place.is_some() && !word.is_empty() {
        assert_eq!(place, Some(start));
    }
    (place, compared)
}

#[test]
fn all_of_them_find_the_first_place() {
    let mut random = Pcg32::new(1);
    let mut found = 0;
    for _ in 0..4000 {
        let letters = 1 + random.below(3);
        let mut piece = |longest| -> String {
            let length = random.below(longest);
            let letter = |_| char::from(b'a' + random.below(letters) as u8);
            (0..length).map(letter).collect()
        };
        let (text, word) = (piece(40), piece(8));
        let expected = text.find(&word);
        found += usize::from(expected.is_some());
        for search in ALL {
            let place = search(text.as_bytes(), word.as_bytes());
            assert_eq!(place, expected, "{word} in {text}");
        }
        for method in Method::ALL {
            let (place, compared) = count(method, text.as_bytes(), word.as_bytes());
            assert_eq!(place, expected);
            if method == Method::KnuthMorrisPratt {
                assert!(compared <= 2 * text.len());
            }
        }
    }
    assert!((1000..3500).contains(&found), "{found}");
}

#[test]
fn the_edges_work_too() {
    for search in ALL {
        assert_eq!(search(b"", b""), Some(0));
        assert_eq!(search(b"abc", b""), Some(0));
        assert_eq!(search(b"", b"a"), None);
        assert_eq!(search(b"ab", b"abc"), None);
        assert_eq!(search(b"abc", b"abc"), Some(0));
        assert_eq!(search(&[0, 255, 255, 0], &[255, 0]), Some(2));
        let text = "Der Käse schmeckt süß.";
        assert_eq!(search(text.as_bytes(), "süß".as_bytes()), text.find("süß"));
    }
}

#[test]
fn the_number_of_comparisons_follows_the_theory() {
    // Every place fits up to the last letter of the word.
    let (n, m) = (1000, 10);
    let text = vec![b'a'; n];
    let word = [vec![b'a'; m - 1], vec![b'b']].concat();
    assert_eq!(count(Method::Naive, &text, &word), (None, (n - m + 1) * m));
    let (_, compared) = count(Method::KnuthMorrisPratt, &text, &word);
    assert!(compared < 2 * n, "{compared}");
    // Looking at the last letter first is enough here, but not if the first one is different.
    assert_eq!(count(Method::Horspool, &text, &word), (None, n - m + 1));
    let word = [vec![b'b'], vec![b'a'; m - 1]].concat();
    assert_eq!(
        count(Method::Horspool, &text, &word),
        (None, (n - m + 1) * m)
    );
    // Without any letter of the word in the text, it jumps by the whole word.
    assert_eq!(count(Method::Horspool, &text, &[b'x'; 10]), (None, n / m));
    // The hashes are different everywhere.
    assert_eq!(count(Method::RabinKarp, &text, &word), (None, 0));
}

#[test]
fn borders_match_the_paper() {
    // The example of Knuth, Morris and Pratt. The entry i here is their f(i + 2) - 1.
    let word = b"abcabcacab";
    assert_eq!(borders(word), [0, 0, 0, 1, 2, 3, 4, 0, 1, 2]);
}
