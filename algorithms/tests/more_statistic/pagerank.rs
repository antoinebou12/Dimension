use algorithms::linear::solve_in_place;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::pagerank::*;

/// The definition: rank = (1 − d)/n + d · (what the links bring), as a system of equations.
fn exact(pages: usize, links: &[(u32, u32)], damping: f64) -> Vec<f64> {
    let mut a = vec![0.0; pages * pages];
    let mut ranks = vec![(1.0 - damping) / pages as f64; pages];
    for from in 0..pages {
        a[from * pages + from] += 1.0;
        let mut to: Vec<_> = links.iter().filter(|l| l.0 as usize == from).collect();
        let all: Vec<_> = (0..pages as u32).map(|page| (0, page)).collect();
        if to.is_empty() {
            to = all.iter().collect();
        }
        for link in &to {
            a[link.1 as usize * pages + from] -= damping / to.len() as f64;
        }
    }
    solve_in_place(&mut a, &mut ranks).unwrap();
    ranks
}

fn check(pages: usize, links: &[(u32, u32)], damping: f64) -> Vec<f64> {
    let web = Web::new(pages as u32, links).unwrap();
    let (ranks, _) = web.rank(damping, 1e-14, 10_000);
    assert!((ranks.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    for (rank, wanted) in ranks.iter().zip(exact(pages, links, damping)) {
        assert!((rank - wanted).abs() < 1e-12, "{rank} is not {wanted}");
    }
    ranks
}

#[test]
fn small_webs_match_the_exact_solution() {
    // Separate parts, and a page that nobody links to.
    check(5, &[(0, 1), (1, 0), (2, 3), (3, 2), (4, 2)], 0.85);
    // A dead end, a double link and a page that links to itself.
    check(4, &[(0, 1), (0, 2), (1, 2), (2, 2), (0, 1)], 0.5);
    assert_eq!(check(1, &[], 0.85), [1.0]);
    let same = check(3, &[], 0.85);
    assert!(same.iter().all(|rank| (rank - 1.0 / 3.0).abs() < 1e-12));
    let mut random = Pcg32::new(1);
    for _ in 0..50 {
        let pages = 2 + random.below(12);
        let count = random.below(3 * pages);
        let links: Vec<_> = (0..count)
            .map(|_| (random.below(pages), random.below(pages)))
            .collect();
        check(pages as usize, &links, 0.85);
    }
}

#[test]
fn links_keep_their_order_and_wrong_ones_are_an_error() {
    let web = Web::new(3, &[(2, 0), (0, 2), (2, 1), (0, 1)]).unwrap();
    assert_eq!((web.pages(), web.links()), (3, 4));
    assert_eq!(web.links_from(0), [2, 1]);
    assert!(web.links_from(1).is_empty());
    assert_eq!(web.links_from(2), [0, 1]);
    assert_eq!(Web::new(3, &[(0, 3)]), Err(UnknownPage(3)));
    assert!(Web::new(0, &[]).unwrap().rank(0.85, 0.0, 9).0.is_empty());
}

#[test]
fn every_round_brings_the_ranks_closer_by_the_damping_factor() {
    let web = Web::random(2000, 6, &mut Pcg32::new(2));
    let mut now = vec![0.0; 2000];
    now[7] = 1.0;
    let mut after = now.clone();
    let mut last = f64::INFINITY;
    for _ in 0..60 {
        let change = web.round(0.85, &now, &mut after);
        assert!(change <= 0.85 * last + 1e-14);
        last = change;
        std::mem::swap(&mut now, &mut after);
        assert!((now.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    }
}

#[test]
fn a_surfer_visits_pages_as_often_as_they_rank() {
    let web = Web::new(4, &[(0, 1), (1, 2), (2, 0), (3, 2), (1, 0)]).unwrap();
    let (ranks, _) = web.rank(0.85, 1e-12, 1000);
    let mut random = Pcg32::new(3);
    let mut visits = [0; 4];
    let mut page = 3;
    for _ in 0..100_000 {
        page = web.surf(page, 0.85, &mut random);
        visits[page as usize] += 1;
    }
    for (visits, rank) in visits.into_iter().zip(ranks) {
        assert!((f64::from(visits) / 100_000.0 - rank).abs() < 0.01);
    }
}
