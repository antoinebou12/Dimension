use algorithms::graphs::Graph;
use algorithms::graphs::communities::{karate_club, louvain, louvain_watched, modularity};
use algorithms::graphs::layout::Layout;
use algorithms::more_statistic::random::Pcg32;

/// The highest modularity, by trying all ways to split the places into groups.
fn slow(graph: &Graph) -> f64 {
    fn rest(graph: &Graph, groups: &mut Vec<usize>, used: usize, best: &mut f64) {
        if groups.len() == graph.len() {
            *best = best.max(modularity(graph, groups, 1.0));
            return;
        }
        for group in 0..=used {
            groups.push(group);
            rest(graph, groups, used.max(group + 1), best);
            groups.pop();
        }
    }
    let mut best = f64::NEG_INFINITY;
    rest(graph, &mut Vec::new(), 0, &mut best);
    best
}

#[test]
fn it_is_close_to_the_best_groups() {
    let mut random = Pcg32::new(14);
    let (mut ours, mut best) = (0.0, 0.0);
    for _ in 0..30 {
        let mut graph = Graph::new(8);
        for a in 0..8 {
            for b in a + 1..8 {
                if random.below(10) < if a / 4 == b / 4 { 6 } else { 2 } {
                    graph.add_both(a, b, 1.0);
                }
            }
        }
        let most = slow(&graph);
        let found = modularity(&graph, &louvain(&graph, 1.0), 1.0);
        assert!(found <= most + 1e-12);
        ours += found;
        best += most;
    }
    assert!(ours > 0.95 * best, "{ours} of {best}");
}

#[test]
fn the_karate_club_has_the_known_numbers() {
    let club = karate_club();
    let friends = |member: usize| club.links(member).len();
    assert_eq!((0..34).map(friends).sum::<usize>(), 2 * 78);
    assert_eq!(
        (friends(0), friends(33), friends(32), friends(11)),
        (16, 17, 12, 1)
    );
    // The best value that is possible is 0.4198.
    let groups = louvain(&club, 1.0);
    let found = modularity(&club, &groups, 1.0);
    println!("{found}");
    assert!((0.415..0.4199).contains(&found));
    // The teacher and the president end up in different groups.
    assert_ne!(groups[0], groups[33]);
}

#[test]
fn each_move_makes_it_better() {
    let club = karate_club();
    let mut before = modularity(&club, &(0..34).collect::<Vec<_>>(), 1.0);
    let mut moves = 0;
    louvain_watched(&club, 1.0, |groups| {
        let now = modularity(&club, groups, 1.0);
        assert!(now > before);
        (before, moves) = (now, moves + 1);
    });
    assert!(moves > 20);
}

#[test]
fn no_links_means_no_groups() {
    let alone = Graph::new(3);
    assert_eq!(louvain(&alone, 1.0), [0, 1, 2]);
    assert_eq!(modularity(&alone, &[0, 0, 0], 1.0), 0.0);
}

#[test]
fn friends_are_drawn_close_together() {
    let club = karate_club();
    let mut layout = Layout::new(34, &mut Pcg32::new(1));
    for _ in 0..300 {
        layout.step(&club);
    }
    let away = |a: usize, b: usize| {
        let (a, b) = (layout.spots[a], layout.spots[b]);
        (a[0] - b[0]).hypot(a[1] - b[1])
    };
    let (mut friends, mut others) = (Vec::new(), Vec::new());
    for a in 0..34 {
        for b in a + 1..34 {
            let known = club.links(a).iter().any(|link| link.to == b);
            if known { &mut friends } else { &mut others }.push(away(a, b));
        }
    }
    let mean = |all: &[f64]| all.iter().sum::<f64>() / all.len() as f64;
    assert!(1.5 * mean(&friends) < mean(&others));
    assert!(layout.spots.iter().flatten().all(|x| x.abs() < 3.0));
}
