use algorithms::optimization::landscape::Landscape;
use algorithms::optimization::nelder_mead::{Corner, Move, NelderMead, around};

fn height(landscape: Landscape) -> impl Fn([f64; 2]) -> f64 {
    move |place| landscape.at(place).value
}

/// Twice the area, without a sign.
fn area(corners: &[Corner<2>]) -> f64 {
    let [a, b, c] = [0, 1, 2].map(|i| corners[i].place);
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
}

#[test]
fn it_ends_in_a_known_valley() {
    // Not at round numbers: from (−4, 1), the triangle comes to lie across the pass like a mirror
    // image of itself, and gets flat there.
    let line = || (0..11).map(|i| 0.97 * f64::from(i) - 4.87);
    for landscape in [
        Landscape::Valley { narrow: 20.0 },
        Landscape::Banana,
        Landscape::Rosenbrock,
        Landscape::FourValleys,
        Landscape::Hills,
        Landscape::Pass,
    ] {
        let mut worst = 0;
        for start in line().flat_map(|y| line().map(move |x| [x, y])) {
            let mut search = NelderMead::new(height(landscape), around(start, 0.8));
            while search.size() > 1e-7 && search.evaluations() < 1000 {
                search.step();
            }
            let far = landscape.distance(search.corners()[0].place);
            assert!(far < 1e-5, "{landscape:?} {start:?}: {far}");
            worst = worst.max(search.evaluations());
        }
        assert!(worst < 500, "{landscape:?}: {worst}");
    }
}

#[test]
fn each_move_changes_the_area_by_its_factor() {
    let mut search = NelderMead::new(height(Landscape::Banana), around([-1.2, 1.0], 0.5));
    let mut seen = Vec::new();
    for _ in 0..60 {
        let asked = search.evaluations();
        let step = search.step();
        let factor = match step.change {
            Move::Reflect => 1.0,
            Move::Expand => 2.0,
            Move::ContractOutside | Move::ContractInside => 0.5,
            Move::Shrink => 0.25,
        };
        let ratio = area(search.corners()) / area(&step.before);
        assert!((ratio - factor).abs() < 1e-6, "{:?}: {ratio}", step.change);
        let cost = usize::from(step.second.is_some()) + 1;
        let shrunk = if step.change == Move::Shrink { 2 } else { 0 };
        assert_eq!(search.evaluations() - asked, cost + shrunk);
        // The lowest corner never gets higher, and the corners stay in order.
        assert!(search.corners()[0].height <= step.before[0].height);
        assert!(search.corners().is_sorted_by(|a, b| a.height <= b.height));
        if !seen.contains(&step.change) {
            seen.push(step.change);
        }
    }
    assert!(seen.len() >= 4, "{seen:?}");
}

#[test]
fn the_error_falls_by_about_the_same_part_in_each_step() {
    // Linear convergence, so equal numbers of steps give equal numbers of digits.
    let bowl = Landscape::Valley { narrow: 3.0 };
    let mut search = NelderMead::new(height(bowl), around([2.0, 1.5], 0.8));
    let mut digits = Vec::new();
    for _ in 0..4 {
        for _ in 0..25 {
            search.step();
        }
        digits.push(-bowl.distance(search.corners()[0].place).log10());
    }
    let gains: Vec<f64> = digits.windows(2).map(|d| d[1] - d[0]).collect();
    assert!(gains.iter().all(|g| (1.5..6.0).contains(g)), "{digits:?}");
}

#[test]
fn the_trap_holds_the_triangle_far_from_the_lowest_point() {
    // McKinnon, 1998: from these corners, every step is a contraction inside, and the corners are
    // powers of two numbers. They run into (0, 0), where the slope is 1.
    let root = 33_f64.sqrt();
    let [one, two] = [(1.0 + root) / 8.0, (1.0 - root) / 8.0];
    let corners = vec![[0.0, 0.0], [1.0, 1.0], [one, two]];
    let mut search = NelderMead::new(height(Landscape::Trap), corners);
    for n in 2..60 {
        let step = search.step();
        assert_eq!(step.change, Move::ContractInside, "{n}");
        assert_eq!(search.corners()[0].place, [0.0, 0.0]);
        let new = step.second.unwrap().place;
        assert!((new[0] - one.powi(n)).abs() < 1e-14 && (new[1] - two.powi(n)).abs() < 1e-14);
    }
    let stuck = search.corners()[0];
    assert!(search.size() < 1e-4 && stuck.height == 0.0);
    assert!((Landscape::Trap.distance(stuck.place) - 0.5).abs() < 1e-12);
    // A fresh triangle finds the lowest point.
    search.restart(0.5);
    while search.size() > 1e-8 {
        search.step();
    }
    assert!(Landscape::Trap.distance(search.corners()[0].place) < 1e-6);
    assert!((search.corners()[0].height + 0.25).abs() < 1e-12);
}

#[test]
fn more_unknowns_need_many_more_heights() {
    fn asked<const N: usize>() -> usize {
        let ground = |x: [f64; N]| x.iter().map(|v| (v - 1.0).powi(2)).sum::<f64>();
        let mut search = NelderMead::new(ground, around([0.0; N], 0.5));
        while search.corners()[0].height > 1e-6 && search.evaluations() < 100_000 {
            search.step();
        }
        search.evaluations()
    }
    let counts = [asked::<2>(), asked::<4>(), asked::<8>(), asked::<16>()];
    println!("{counts:?}");
    assert!(counts.windows(2).all(|c| c[1] > 2 * c[0]), "{counts:?}");
}

#[test]
fn places_without_a_height_are_avoided() {
    // The root does not exist on the left side.
    let ground = |[x, y]: [f64; 2]| x.sqrt() + 1.0 / x + y * y;
    let mut search = NelderMead::new(ground, around([4.0, 1.0], 3.0));
    while search.size() > 1e-8 {
        search.step();
    }
    // The slope 1 / (2 √x) − 1 / x² is zero at x = 4^(1/3).
    let [x, y] = search.corners()[0].place;
    assert!((x - 4_f64.cbrt()).abs() < 1e-6 && y.abs() < 1e-6);
}
