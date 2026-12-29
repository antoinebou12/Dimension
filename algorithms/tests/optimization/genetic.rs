use algorithms::optimization::genetic::{Backpack, Item, Mixing, Population, Rules, SteeringGa};
use algorithms::statistic::Pcg32;

fn backpack(count: usize, seed: u64) -> Backpack {
    let mut random = Pcg32::new(seed);
    let items: Vec<_> = (0..count)
        .map(|_| Item {
            weight: random.below(50),
            value: random.below(60),
        })
        .collect();
    let whole: u32 = items.iter().map(|item| item.weight).sum();
    Backpack::new(&items, 2 * whole / 5).unwrap()
}

#[test]
fn the_exact_choice_is_the_best_of_all() {
    for count in 0..12 {
        let pack = backpack(count, count as u64);
        let all = (0..1_u64 << count).map(|choice| pack.score(choice));
        assert_eq!(pack.score(pack.best()), all.fold(0.0, f64::max));
    }
    // A backpack that holds everything.
    let items = [Item {
        weight: 1,
        value: 1,
    }; 64];
    assert_eq!(Backpack::new(&items, u32::MAX).unwrap().best(), u64::MAX);
    assert_eq!(Backpack::new(&[items[0]; 65], 1), None);
}

#[test]
fn what_is_too_heavy_scores_below_everything_that_fits() {
    let item = |weight, value| Item { weight, value };
    let pack = Backpack::new(&[item(3, 5), item(4, 9), item(6, 100)], 7).unwrap();
    assert_eq!(pack.sums(0b011), (7, 14));
    assert_eq!(pack.score(0b011), 14.0);
    assert_eq!(pack.score(0), 0.0);
    assert_eq!(pack.score(0b101), -2.0);
    assert_eq!(pack.score(0b111), -6.0);
}

#[test]
fn it_often_finds_the_best_backpack() {
    let mut found = 0;
    for seed in 0..10 {
        let pack = backpack(18, 40 + seed);
        let score = |bits| pack.score(bits);
        let mut population = Population::new(80, 18, seed, score);
        for _ in 0..80 {
            population.next(&Rules::default(), score);
        }
        let (got, best) = (population.best().score, pack.score(pack.best()));
        assert!(got > 0.95 * best && got <= best);
        found += usize::from(got == best);
    }
    assert!(found >= 6, "{found}");
}

#[test]
fn a_birth_tells_where_each_bit_comes_from() {
    let pack = backpack(30, 1);
    let score = |bits| pack.score(bits);
    for mixing in [Mixing::OneCut, Mixing::TwoCuts, Mixing::Coins] {
        let rules = Rules {
            mixing,
            mixed: 0.8,
            mutation: 0.05,
            ..Rules::default()
        };
        let mut population = Population::new(60, 30, 2, score);
        assert!(population.members().iter().all(|m| m.birth.is_none()));
        for _ in 0..5 {
            let parents = population.members().to_vec();
            population.next(&rules, score);
            assert_eq!(population.members().len(), 60);
            for child in population.members() {
                let birth = child.birth.unwrap();
                let [a, b] = birth.parents.map(|parent| parents[parent].bits);
                for bit in 0..30 {
                    let one = |bits: u64| bits >> bit & 1;
                    let from = if one(birth.from_first) == 1 { a } else { b };
                    assert_eq!(one(child.bits), one(from) ^ one(birth.flipped));
                }
                assert_eq!(child.bits >> 30, 0);
                assert_eq!(child.score, score(child.bits));
                // How often the source changes along the bits that are used.
                let changes = (1..30)
                    .filter(|bit| {
                        (birth.from_first >> bit ^ birth.from_first >> (bit - 1)) & 1 == 1
                    })
                    .count();
                match mixing {
                    Mixing::OneCut => assert!(changes <= 1),
                    Mixing::TwoCuts => assert!(changes <= 2),
                    Mixing::Coins => {}
                }
            }
        }
    }
}

#[test]
fn the_best_answer_never_gets_lost() {
    let pack = backpack(40, 3);
    let score = |bits| pack.score(bits);
    let mut population = Population::new(30, 40, 1, score);
    let wild = Rules {
        mutation: 0.4,
        ..Rules::default()
    };
    for _ in 0..50 {
        let before = population.best().score;
        population.next(&wild, score);
        assert!(population.best().score >= before);
        let scores: Vec<_> = population.members().iter().map(|m| m.score).collect();
        assert!(scores.is_sorted_by(|a, b| a >= b));
    }
}

#[test]
fn without_mutation_everybody_becomes_the_same() {
    let pack = backpack(30, 8);
    let score = |bits| pack.score(bits);
    let run = |mutation| {
        let rules = Rules {
            mutation,
            ..Rules::default()
        };
        let mut population = Population::new(40, 30, 1, score);
        for _ in 0..100 {
            population.next(&rules, score);
        }
        let agreed = (0..30).filter(|&bit| [0.0, 1.0].contains(&population.share(bit)));
        (agreed.count(), population.best().score)
    };
    let (still, moving) = (run(0.0), run(0.03));
    assert_eq!(still.0, 30);
    assert!(moving.0 < 15 && moving.1 > still.1, "{still:?} {moving:?}");
}

#[test]
fn contests_prefer_better_parents() {
    let score = |bits: u64| bits as f64;
    let mean_parent = |rivals| {
        let rules = Rules {
            rivals,
            keep: 0,
            ..Rules::default()
        };
        let mut population = Population::new(1000, 40, 3, score);
        population.next(&rules, score);
        let parents = population.members().iter().map(|m| m.birth.unwrap());
        parents.map(|b| b.parents[0] as f64).sum::<f64>() / 1000.0
    };
    // The lowest of k random places among 1000 is at about 1000 / (k + 1).
    for rivals in [1, 2, 4, 9] {
        let expected = 1000.0 / f64::from(rivals + 1);
        assert!((mean_parent(rivals) - expected).abs() < 35.0, "{rivals}");
    }
}

#[test]
fn every_length_works() {
    for bits in [0, 1, 2, 63, 64] {
        let score = |bits: u64| f64::from(bits.count_ones());
        for mixing in [Mixing::OneCut, Mixing::TwoCuts, Mixing::Coins] {
            let rules = Rules {
                mixing,
                ..Rules::default()
            };
            let mut population = Population::new(1, bits, 1, score);
            let mut large = Population::new(20, bits, 1, score);
            for _ in 0..20 {
                population.next(&rules, score);
                large.next(&rules, score);
            }
            assert!(large.best().bits.count_ones() <= bits);
        }
    }
}

#[test]
fn steering_ga_improves_fitness_and_reaches_target() {
    let mut ga = SteeringGa::new(7);
    let initial = ga.agents[0].fitness;
    for _ in 0..45 {
        ga.step_generation();
    }
    assert!(ga.agents[0].fitness > initial);
    assert!(
        ga.reached_count() > 0,
        "at least one agent should reach target"
    );
    assert_eq!(ga.best_history.len(), 45);
    assert!(ga.mean_fitness().is_finite());
}
