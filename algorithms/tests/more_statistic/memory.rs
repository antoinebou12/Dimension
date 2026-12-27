use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::markov::MarkovChain;
use algorithms::more_statistic::memory::*;

fn walk(chain: &MarkovChain, length: usize, random: &mut Pcg32) -> Vec<usize> {
    let mut state = 0;
    let mut step = || {
        state = chain.jump(state, random);
        state
    };
    (0..length).map(|_| step()).collect()
}

#[test]
fn a_long_walk_gives_its_chain_back() {
    let table = vec![0.7, 0.2, 0.1, 0.3, 0.4, 0.3, 0.2, 0.4, 0.4];
    let chain = MarkovChain::new(3, table).unwrap();
    let walk = walk(&chain, 200_000, &mut Pcg32::new(1));
    let learned = Counts::of_walk(3, &walk).chain(0.0).unwrap();
    for from in 0..3 {
        for (a, b) in learned.row(from).iter().zip(chain.row(from)) {
            assert!((a - b).abs() < 0.01, "{a} is not {b}");
        }
    }
}

#[test]
fn an_interval_catches_the_truth_as_often_as_it_says() {
    // Wilson's interval is not exact. On average over many chances, it is close to its level.
    let mut random = Pcg32::new(2);
    let mut caught = 0;
    let rounds = 20_000;
    for _ in 0..rounds {
        let truth = random.unit();
        let mut counts = Counts::new(1, 2);
        for _ in 0..25 {
            counts.add(0, usize::from(random.unit() < truth));
        }
        let share = counts.share(0, 1, 0.95).unwrap();
        assert!(0.0 <= share.low && share.low <= share.value);
        assert!(share.value <= share.high && share.high <= 1.0);
        caught += u32::from((share.low..=share.high).contains(&truth));
    }
    let share = f64::from(caught) / f64::from(rounds);
    assert!((share - 0.95).abs() < 0.01, "{share}");
    // Never seen in 10 tries: published as 0 to 0.2775 for Wilson's interval.
    let mut never = Counts::new(1, 2);
    (0..10).for_each(|_| never.add(0, 0));
    let share = never.share(0, 1, 0.95).unwrap();
    assert!(share.low == 0.0 && (share.high - 0.2775).abs() < 1e-4);
}

#[test]
fn the_test_agrees_with_a_table_done_by_hand() {
    // Rows with 90, 60, 104, 95 and so on: the example "neighborhood and occupation" of the
    // Wikipedia article on the chi-squared test, with the statistic 24.57 and 6 degrees.
    let table = [[90, 60, 104, 95], [30, 50, 51, 20], [30, 40, 45, 35]];
    let mut counts = Counts::new(3, 4);
    for (i, row) in table.into_iter().enumerate() {
        for (j, count) in row.into_iter().enumerate() {
            (0..count).for_each(|_| counts.add(i, j));
        }
    }
    let test = counts.independence();
    assert!((test.statistic - 24.57).abs() < 0.01, "{}", test.statistic);
    assert_eq!(test.degrees, 6.0);
    assert!(
        (test.p_value - 0.000_409_8).abs() < 1e-5,
        "{}",
        test.p_value
    );
}

#[test]
fn a_coin_fails_the_test_as_often_as_the_level_says() {
    let mut random = Pcg32::new(3);
    let rounds = 4000;
    let mut alarms = 0;
    for _ in 0..rounds {
        let coin: Vec<usize> = (0..300).map(|_| random.below(2) as usize).collect();
        alarms += u32::from(Counts::of_walk(2, &coin).independence().p_value < 0.05);
    }
    let share = f64::from(alarms) / f64::from(rounds);
    assert!((share - 0.05).abs() < 0.015, "{share}");

    // A person who changes sides 65 times out of 100 is found out almost every time.
    let nervous = MarkovChain::new(2, vec![0.35, 0.65, 0.65, 0.35]).unwrap();
    let found = (0..500).filter(|_| {
        let walk = walk(&nervous, 200, &mut random);
        Counts::of_walk(2, &walk).independence().p_value < 0.05
    });
    assert!(found.count() > 480);
}

#[test]
fn tables_with_too_little_in_them() {
    let empty = Counts::new(2, 2);
    assert_eq!(empty.share(0, 0, 0.95), None);
    assert_eq!(empty.chain(0.0).unwrap().row(1), [0.5, 0.5]);
    assert_eq!(empty.independence().p_value, 1.0);
    assert_eq!(empty.independence().degrees, 0.0);
    // Only one state was ever seen, so there is nothing to compare.
    let same = Counts::of_walk(2, &[1; 50]).independence();
    assert_eq!((same.p_value, same.statistic), (1.0, 0.0));
    assert_eq!(Counts::of_walk(2, &[]), empty);
    assert_eq!(Counts::new(2, 3).chain(1.0), None);
    assert_eq!(
        Counts::of_walk(2, &[0, 0]).chain(1.0).unwrap().row(0),
        [2.0 / 3.0, 1.0 / 3.0]
    );
}

#[test]
fn the_guesser_wins_against_habits_but_not_against_luck() {
    let mut random = Pcg32::new(4);
    let mut share = |next: &mut dyn FnMut(usize, &mut Pcg32) -> usize| {
        let mut guesser = Guesser::new(2, 5);
        let mut last = 0;
        let right = (0..20_000).filter(|_| {
            last = next(last, &mut random);
            guesser.tell(last)
        });
        right.count() as f64 / 20_000.0
    };
    let coin = share(&mut |_, random| random.below(2) as usize);
    assert!((coin - 0.5).abs() < 0.015, "{coin}");
    // Who changes sides with 65% can be guessed with 65%, and not better.
    let nervous = share(&mut |last, random| if random.unit() < 0.65 { 1 - last } else { last });
    assert!((0.61..0.66).contains(&nervous), "{nervous}");
    // Always left: the shortest memory is enough.
    assert!(share(&mut |_, _| 1) > 0.999);
}
