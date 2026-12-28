use algorithms::more_statistic::Pcg32;
use algorithms::robots::models;
use algorithms::robots::xml::parse;

#[test]
fn reads_attributes_children_and_lines() {
    let text = "\u{feff}<?xml version='1.0'?>\n<!-- a <b> c -->\n<a x='1 &lt; 2' y=\"&#65;&#x42;'\">\n words <b/>\n\n<b><c z = '3'/></b ></a>\n<!-- end -->\n";
    let root = parse(text).unwrap();
    assert_eq!((root.name.as_str(), root.line), ("a", 3));
    assert_eq!(root.attribute("x"), Some("1 < 2"));
    assert_eq!(root.attribute("y"), Some("AB'"));
    assert_eq!(root.attribute("z"), None);
    let lines: Vec<_> = root.all("b").map(|b| b.line).collect();
    assert_eq!(lines, [4, 6]);
    let inner = root.children[1].first("c").unwrap();
    assert_eq!(inner.attribute("z"), Some("3"));
}

#[test]
fn mistakes_come_with_their_line() {
    for (text, line, part) in [
        ("", 1, "no element"),
        ("\n hello", 2, "inside of an element"),
        ("<a>\n<b>\n</a>", 2, "<b> is still open at </a> in line 3"),
        ("<a>\n<b/>", 1, "<a> is never closed"),
        ("<a/>\n<b/>", 2, "outside"),
        ("<a/>\n</a>", 2, "closes nothing"),
        ("<a>\n<b x=1/></a>", 2, "x= needs a \" next"),
        ("<a>\n<b x='1/>\n</a>", 2, "no closing quote"),
        ("<a>\n<b x='1' x='2'/></a>", 2, "twice"),
        ("<a>\n<b x='1'\n<c/></a>", 2, "<b has no closing >"),
        ("<a>\n<!-- b </a>", 2, "comment"),
        ("<a x='1 & 2'/>", 1, "&amp;"),
        ("<a x='&#xD800;'/>", 1, "&amp;"),
        ("<!DOCTYPE a><a/>", 1, "comments"),
        ("< a/>", 1, "name is missing"),
    ] {
        let problem = parse(text).unwrap_err();
        assert_eq!(problem.line, line, "{text}: {problem}");
        assert!(problem.text.contains(part), "{text}: {problem}");
    }
    let deep = "<a>".repeat(100_000);
    assert!(parse(&deep).is_err());
}

/// Cuts pieces out of a good file and mixes them. Nothing may panic.
#[test]
fn broken_files_never_panic() {
    let mut random = Pcg32::new(3);
    let good: Vec<char> = models::ARM.chars().collect();
    for _ in 0..2000 {
        let mut text = good.clone();
        for _ in 0..1 + random.below(3) {
            let from = random.below(text.len() as u32) as usize;
            let to = (from + random.below(60) as usize).min(text.len());
            let piece: Vec<_> = text.drain(from..to).collect();
            let at = random.below(text.len() as u32 + 1) as usize;
            if random.unit() < 0.5 {
                text.splice(at..at, piece);
            }
        }
        let text: String = text.into_iter().collect();
        if let Err(problems) = algorithms::robots::urdf::Robot::read(&text) {
            let last = text.lines().count().max(1);
            assert!(!problems.is_empty());
            assert!(
                problems.iter().all(|p| p.line >= 1 && p.line <= last),
                "{problems:?}"
            );
        }
    }
}
