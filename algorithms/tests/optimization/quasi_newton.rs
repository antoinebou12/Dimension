use algorithms::optimization::landscape::{HangingChain, Landscape};
use algorithms::optimization::newton::safe_newton;
use algorithms::optimization::quasi_newton::{
    Memory, Pair, Search, Trial, Wolfe, agreement, correct, line_search, two_loops,
};
use std::collections::VecDeque;

/// A landscape in the form that a search asks for.
fn ground(landscape: Landscape) -> impl FnMut(&[f64], &mut [f64]) -> f64 {
    move |x, slope| {
        let at = landscape.at([x[0], x[1]]);
        slope.copy_from_slice(&at.slope);
        at.value
    }
}

/// Distances to the closest valley after each step, and how often the search asked.
fn errors(landscape: Landscape, start: [f64; 2], memory: Memory, most: usize) -> (Vec<f64>, usize) {
    let mut search = Search::new(ground(landscape), start.to_vec(), memory);
    let mut errors = vec![landscape.distance(start)];
    while search.steepness() > 1e-9 && errors.len() <= most && search.step().is_some() {
        errors.push(landscape.distance([search.place()[0], search.place()[1]]));
    }
    (errors, search.evaluations())
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn times(table: &[f64], x: &[f64]) -> Vec<f64> {
    table.chunks_exact(x.len()).map(|row| dot(row, x)).collect()
}

/// A bowl with five unknowns whose curvature is not a diagonal table.
fn bowl() -> Vec<f64> {
    let entry = |i: usize, j: usize| {
        let near = 1.0 / (1.0 + i.abs_diff(j) as f64);
        if i == j { near + 2.0 * i as f64 } else { near }
    };
    (0..25).map(|k| entry(k / 5, k % 5)).collect()
}

#[test]
fn the_line_search_keeps_both_conditions() {
    // Different curves, all with the slope −1 at the start.
    let curves: [fn(f64) -> (f64, f64); 4] = [
        |t| (0.05 * t * t - t, 0.1 * t - 1.0),
        |t| {
            (
                -t / (t * t + 2.0) * 2.0,
                2.0 * (t * t - 2.0) / (t * t + 2.0).powi(2),
            )
        },
        |t| ((-t).exp() + 0.001 * t * t, 0.002 * t - (-t).exp()),
        |t| {
            (
                (3.0 * t).cos() / 3.0 - t + 0.1 * t * t,
                0.2 * t - 1.0 - (3.0 * t).sin(),
            )
        },
    ];
    for curve in curves {
        let (height, slope) = curve(0.0);
        let start = Trial {
            part: 0.0,
            height,
            slope,
        };
        for flatten in [0.9, 0.5, 0.1, 0.01] {
            for first in [1e-3, 0.1, 1.0, 50.0] {
                let rules = Wolfe {
                    fall: 1e-4,
                    flatten,
                };
                let trials = line_search(curve, start, first, rules);
                let end = trials.last().unwrap();
                assert!(rules.holds(&start, end), "{first} {flatten} {trials:?}");
                assert_eq!((end.height, end.slope), curve(end.part));
                assert!(trials.len() < 25, "{first} {flatten}: {}", trials.len());
            }
        }
    }
    // Uphill there is nothing to find, and a wall of no numbers is only too far.
    let up = Trial {
        part: 0.0,
        height: 0.0,
        slope: -1.0,
    };
    assert!(line_search(|t| (t, 1.0), up, 1.0, Wolfe::default()).is_empty());
    let wall = |t: f64| {
        (
            -t.ln_1p() - (2.0 - t).ln(),
            1.0 / (2.0 - t) - 1.0 / (1.0 + t),
        )
    };
    let (height, slope) = wall(0.0);
    let trials = line_search(
        wall,
        Trial {
            part: 0.0,
            height,
            slope,
        },
        8.0,
        Wolfe::default(),
    );
    assert!(trials[0].height.is_nan() && trials.last().unwrap().height < height);
}

#[test]
fn a_correction_explains_the_step_and_keeps_the_bowl_open() {
    let mut table = vec![2.0, 0.3, 0.3, 1.0];
    for (step, change) in [([1.0, 0.5], [3.0, -1.0]), ([0.1, -2.0], [0.2, -0.4])] {
        assert!(correct(&mut table, &step, &change));
        let explained = times(&table, &change);
        assert!(
            explained
                .iter()
                .zip(step)
                .all(|(a, b)| (a - b).abs() < 1e-12)
        );
        assert!((table[1] - table[2]).abs() < 1e-12);
        assert!(table[0] > 0.0 && table[0] * table[3] - table[1] * table[2] > 0.0);
    }
    let before = table.clone();
    assert!(!correct(&mut table, &[1.0, 0.0], &[-1.0, 5.0]) && table == before);
}

#[test]
fn n_exact_steps_learn_a_bowl_with_n_unknowns() {
    // Theorem 6.4 of Nocedal and Wright: with exact line searches, BFGS arrives after n steps, and
    // then its table is the inverse of the curvature.
    let curvature = bowl();
    let mut table: Vec<f64> = (0..25).map(|i| f64::from(u8::from(i % 6 == 0))).collect();
    let mut place = vec![3.0, -1.0, 2.0, 0.5, 4.0];
    for _ in 0..5 {
        let slope = times(&curvature, &place);
        let way: Vec<f64> = times(&table, &slope).iter().map(|v| -v).collect();
        let bent = times(&curvature, &way);
        let part = -dot(&slope, &way) / dot(&way, &bent);
        let scaled = |v: &[f64]| v.iter().map(|x| part * x).collect::<Vec<f64>>();
        let (step, change) = (scaled(&way), scaled(&bent));
        place.iter_mut().zip(&step).for_each(|(p, s)| *p += s);
        assert!(correct(&mut table, &step, &change));
    }
    assert!(place.iter().all(|x| x.abs() < 1e-10), "{place:?}");
    for i in 0..5 {
        let column: Vec<f64> = (0..5).map(|k| curvature[5 * k + i]).collect();
        for (j, v) in times(&table, &column).into_iter().enumerate() {
            assert!((v - f64::from(u8::from(i == j))).abs() < 1e-9);
        }
    }
}

#[test]
fn two_loops_give_the_same_direction_as_the_table() {
    let curvature = bowl();
    let steps = [
        [1.0, 0.2, 0.0, -0.4, 0.3],
        [0.1, 1.0, -0.3, 0.2, 0.0],
        [-0.5, 0.4, 0.8, 0.1, 0.9],
    ];
    let mut pairs = VecDeque::new();
    let mut table: Vec<f64> = (0..25)
        .map(|i| if i % 6 == 0 { 0.7 } else { 0.0 })
        .collect();
    for step in steps {
        let pair = Pair {
            step: step.to_vec(),
            change: times(&curvature, &step),
        };
        correct(&mut table, &pair.step, &pair.change);
        pairs.push_back(pair);
        let slope = [0.3, -1.0, 2.0, 0.6, -0.2];
        let (long, short) = (times(&table, &slope), two_loops(&pairs, 0.7, &slope));
        assert!(long.iter().zip(&short).all(|(a, b)| (a - b).abs() < 1e-12));
    }
}

#[test]
fn it_ends_in_a_known_valley_from_everywhere() {
    let line = || (0..11).map(|i| f64::from(i) - 5.0);
    for landscape in [
        Landscape::Valley { narrow: 100.0 },
        Landscape::Banana,
        Landscape::Rosenbrock,
        Landscape::FourValleys,
        Landscape::Hills,
    ] {
        for start in line().flat_map(|y| line().map(move |x| [x, y])) {
            for memory in [Memory::Table, Memory::Pairs(1), Memory::Pairs(5)] {
                let (errors, asked) = errors(landscape, start, memory, 400);
                let end = errors.last().unwrap();
                assert!(*end < 1e-6, "{landscape:?} {start:?} {memory:?}: {end}");
                assert!(asked < 400, "{landscape:?} {start:?} {memory:?}: {asked}");
            }
        }
    }
}

#[test]
fn each_digit_is_faster_than_the_one_before() {
    // Superlinear: the part of the error that a step leaves goes to 0. Order 2 would square it.
    for (landscape, start) in [
        (Landscape::Rosenbrock, [-1.2, 1.0]),
        (Landscape::Banana, [-1.2, 1.0]),
        (Landscape::FourValleys, [1.0, 0.6]),
    ] {
        let (errors, _) = errors(landscape, start, Memory::Table, 200);
        let last: Vec<f64> = errors.iter().copied().filter(|e| *e > 1e-10).collect();
        let left = last[last.len() - 1] / last[last.len() - 2];
        let before = last[last.len() - 3] / last[last.len() - 4];
        assert!(
            left < 0.1 && last[last.len() - 1] < 1e-5,
            "{left} {before} {errors:?}"
        );
    }
}

#[test]
fn rosenbrock_takes_about_as_long_as_in_the_book() {
    // Section 6.1 of Nocedal and Wright counts 5264 steps for steepest descent, 34 for BFGS and 21
    // for Newton until the slope is below 1e-5. Other line searches give other numbers.
    let steps = |memory| {
        let mut search = Search::new(ground(Landscape::Rosenbrock), vec![-1.2, 1.0], memory);
        let mut steps = 0;
        while search.steepness() > 1e-5 {
            search.step().unwrap();
            steps += 1;
        }
        steps
    };
    let newton = safe_newton(&|x| Landscape::Rosenbrock.at(x), [-1.2, 1.0], 100);
    let flat =
        |v: &algorithms::optimization::newton::Visit<2>| v.at.slope[0].hypot(v.at.slope[1]) <= 1e-5;
    let newton = newton.iter().position(flat).unwrap();
    let (learned, downhill) = (steps(Memory::Table), steps(Memory::Nothing));
    println!("downhill {downhill}, BFGS {learned}, Newton {newton}");
    assert!((15..=30).contains(&newton), "{newton}");
    assert!((25..=45).contains(&learned), "{learned}");
    assert!((1000..=20_000).contains(&downhill), "{downhill}");
}

const CHAIN: HangingChain = HangingChain {
    beads: 20,
    length: 1.2,
    stiffness: 40.0,
    weight: 1.0,
};

#[test]
fn a_chain_hangs_as_physics_demands() {
    let energy = |x: &[f64], slope: &mut [f64]| CHAIN.energy(x, slope);
    let mut ends = Vec::new();
    let mut asked = Vec::new();
    for memory in [Memory::Table, Memory::Pairs(5), Memory::Nothing] {
        let mut search = Search::new(energy, CHAIN.start(), memory);
        for _ in 0..20_000 {
            if search.steepness() < 1e-7 || search.step().is_none() {
                break;
            }
        }
        assert!(
            search.steepness() < 1e-6,
            "{memory:?} {}",
            search.steepness()
        );
        ends.push(search.place().to_vec());
        asked.push(search.evaluations());
    }
    println!("asked {asked:?}");
    assert!(asked[0] < 500 && asked[1] < 600 && asked[2] > 20 * asked[1]);
    let mut beads = vec![[0.0, 0.0]];
    beads.extend(ends[0].as_chunks::<2>().0);
    beads.push([1.0, 0.0]);
    // Each spring pulls sideways with the same force, and up with the weight below it.
    let pulls = CHAIN.pulls(&ends[0]);
    let forces: Vec<[f64; 2]> = beads
        .windows(2)
        .zip(&pulls)
        .map(|(p, pull)| {
            let way = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
            way.map(|w| pull * w / way[0].hypot(way[1]))
        })
        .collect();
    for (i, force) in forces.iter().enumerate() {
        assert!((force[0] - forces[0][0]).abs() < 1e-5);
        assert!(
            (force[1] - (i as f64 / 20.0 - 0.5)).abs() < 1e-5,
            "{i}: {force:?}"
        );
    }
    for end in &ends[1..] {
        assert!(end.iter().zip(&ends[0]).all(|(a, b)| (a - b).abs() < 1e-4));
    }
    let newton = safe_newton(
        &|x| CHAIN.at::<40>(x),
        CHAIN.start().try_into().unwrap(),
        100,
    );
    let last = newton.last().unwrap();
    println!("newton {}", newton.len() - 1);
    assert!(
        last.place
            .iter()
            .zip(&ends[0])
            .all(|(a, b)| (a - b).abs() < 1e-5)
    );
}

#[test]
fn the_curvature_of_the_chain_is_right() {
    let chain = HangingChain { beads: 3, ..CHAIN };
    let places = [0.2, -0.1, 0.45, -0.3, 0.8, 0.1];
    let at = chain.at::<6>(places);
    for j in 0..6 {
        let side = |sign: f64| {
            let mut other = places;
            other[j] += sign * 1e-6;
            chain.at::<6>(other)
        };
        let (more, less) = (side(1.0), side(-1.0));
        assert!(((more.value - less.value) / 2e-6 - at.slope[j]).abs() < 1e-6);
        for i in 0..6 {
            let bend = (more.slope[i] - less.slope[i]) / 2e-6;
            assert!((bend - at.curvature[i][j]).abs() < 1e-5, "{i} {j}");
        }
    }
}

#[test]
fn less_memory_costs_steps_and_saves_space() {
    let energy = |x: &[f64], slope: &mut [f64]| CHAIN.energy(x, slope);
    let run = |memory| {
        let mut search = Search::new(energy, CHAIN.start(), memory);
        while search.steepness() > 1e-6 && search.step().is_some() {}
        (search.evaluations(), search.remembered())
    };
    let (_, table) = run(Memory::Table);
    let (short, few) = run(Memory::Pairs(3));
    let (long, many) = run(Memory::Pairs(20));
    assert_eq!((table, few, many), (1600, 240, 1600));
    assert!(long <= short, "{long} {short}");
}

#[test]
fn agreement_is_the_range_over_all_directions() {
    let (learned, truth) = ([[0.5, 0.2], [0.2, 0.3]], [[3.0, -1.0], [-1.0, 4.0]]);
    let [low, high] = agreement(learned, truth).unwrap();
    // The learned curvature is the inverse of the table.
    let determinant = 0.5 * 0.3 - 0.2 * 0.2;
    let bowl = [0.3 / determinant, -0.2 / determinant, 0.5 / determinant];
    let parts = (0..20_000).map(|i| {
        let (y, x) = (std::f64::consts::PI * f64::from(i) / 2e4).sin_cos();
        let believed = bowl[0] * x * x + 2.0 * bowl[1] * x * y + bowl[2] * y * y;
        believed / (3.0 * x * x - 2.0 * x * y + 4.0 * y * y)
    });
    let (least, most) = parts.fold((f64::MAX, 0.0_f64), |(a, b), p| (a.min(p), b.max(p)));
    assert!((least - low).abs() < 1e-6 && (most - high).abs() < 1e-6);
    assert_eq!(agreement(learned, [[1.0, 0.0], [0.0, -1.0]]), None);
}
