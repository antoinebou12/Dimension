use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::hidden_markov::*;
use algorithms::more_statistic::markov::MarkovChain;

/// Chances with the sum 1. Some of them are 0.
fn chances(count: usize, random: &mut Pcg32) -> Vec<f64> {
    let mut row: Vec<f64> = (0..count)
        .map(|_| (random.unit() - 0.15).max(0.0))
        .collect();
    row[random.below(count as u32) as usize] += 0.2;
    let sum: f64 = row.iter().sum();
    row.iter().map(|chance| chance / sum).collect()
}

fn random_model(states: usize, signs: usize, random: &mut Pcg32) -> HiddenMarkov {
    let start = chances(states, random);
    let chain = (0..states).flat_map(|_| chances(states, random)).collect();
    let shows = (0..states).flat_map(|_| chances(signs, random)).collect();
    HiddenMarkov::new(start, MarkovChain::new(states, chain).unwrap(), shows).unwrap()
}

/// The chance of one story together with the signs, straight from the definition.
fn chance_of(model: &HiddenMarkov, story: &[usize], seen: &[usize]) -> f64 {
    let mut chance = model.start()[story[0]];
    for (t, (&state, &sign)) in story.iter().zip(seen).enumerate() {
        if t > 0 {
            chance *= model.chain().row(story[t - 1])[state];
        }
        chance *= model.shows(state)[sign];
    }
    chance
}

/// All sequences of states with this length.
fn stories(states: usize, length: u32) -> impl Iterator<Item = Vec<usize>> {
    let digit = move |n: usize, t: u32| n / states.pow(t) % states;
    (0..states.pow(length)).map(move |n| (0..length).map(|t| digit(n, t)).collect())
}

#[test]
fn all_answers_agree_with_trying_every_story() {
    let mut random = Pcg32::new(1);
    let mut impossible = 0;
    for round in 0..200 {
        let (states, length) = (1 + round % 3, 1 + round % 6);
        let model = random_model(states, 3, &mut random);
        let seen: Vec<usize> = (0..length).map(|_| random.below(3) as usize).collect();
        let mut total = 0.0;
        let mut best = 0.0_f64;
        let mut by_state = vec![0.0; states * length];
        for story in stories(states, length as u32) {
            let chance = chance_of(&model, &story, &seen);
            total += chance;
            best = best.max(chance);
            for (t, &state) in story.iter().enumerate() {
                by_state[t * states + state] += chance;
            }
        }
        let Some(belief) = model.believe(&seen) else {
            assert_eq!(total, 0.0);
            assert_eq!(model.best_story(&seen), None);
            assert_eq!(model.learn(&seen), None);
            impossible += 1;
            continue;
        };
        assert!((belief.log_chance - total.ln()).abs() < 1e-10);
        for (value, sum) in belief.in_hindsight.iter().zip(&by_state) {
            assert!((value - sum / total).abs() < 1e-10);
        }
        // Without later signs, both kinds of belief are the same.
        let last = (length - 1) * states;
        assert!((belief.so_far[last] - belief.in_hindsight[last]).abs() < 1e-12);
        let (story, chance) = model.best_story(&seen).unwrap();
        assert!((chance - best.ln()).abs() < 1e-10);
        assert!((chance_of(&model, &story, &seen) - best).abs() <= 1e-12 * best);
    }
    assert!(impossible > 5 && impossible < 100, "{impossible}");
}

#[test]
fn what_one_knows_so_far_ignores_the_future() {
    let model = casino(0.05, 0.1, 0.5);
    let (_, seen) = model.run(80, &mut Pcg32::new(2));
    let all = model.believe(&seen).unwrap();
    for t in [1, 17, 80] {
        let part = model.believe(&seen[..t]).unwrap();
        assert_eq!(part.so_far, all.so_far[..2 * t]);
    }
}

#[test]
fn learning_never_makes_the_signs_less_likely() {
    let mut random = Pcg32::new(3);
    for _ in 0..20 {
        let truth = random_model(3, 4, &mut random);
        let (_, seen) = truth.run(60, &mut random);
        let mut model = random_model(3, 4, &mut random);
        let Some(mut before) = model.believe(&seen).map(|b| b.log_chance) else {
            continue;
        };
        for _ in 0..30 {
            model = model.learn(&seen).unwrap();
            let now = model.believe(&seen).unwrap().log_chance;
            assert!(now >= before - 1e-9, "{now} after {before}");
            before = now;
        }
    }
}

#[test]
fn it_finds_the_loaded_die_from_the_numbers_alone() {
    let truth = casino(0.05, 0.1, 0.5);
    let (hidden, seen) = truth.run(20_000, &mut Pcg32::new(4));
    // The start only says that one die likes sixes a bit more.
    let mut model = casino(0.2, 0.2, 0.25);
    for _ in 0..100 {
        model = model.learn(&seen).unwrap();
    }
    // Nothing explains these signs better than the learned model, not even the truth.
    let log_chance = |model: &HiddenMarkov| model.believe(&seen).unwrap().log_chance;
    assert!(log_chance(&model) > log_chance(&truth));
    let near = |value: f64, wanted: f64, off: f64| {
        assert!((value - wanted).abs() < off, "{value} is not {wanted}");
    };
    near(model.shows(1)[5], 0.5, 0.03);
    near(model.shows(0)[5], 1.0 / 6.0, 0.03);
    near(model.chain().row(0)[1], 0.05, 0.04);
    near(model.chain().row(1)[0], 0.1, 0.04);

    // Hindsight guesses the die more often than looking back, and both beat always saying "fair".
    let belief = truth.believe(&seen).unwrap();
    let right = |guess: &dyn Fn(usize) -> usize| {
        let hits = (0..seen.len()).filter(|&t| guess(t) == hidden[t]).count();
        hits as f64 / seen.len() as f64
    };
    let so_far = right(&|t| usize::from(belief.so_far[2 * t + 1] > 0.5));
    let hindsight = right(&|t| usize::from(belief.in_hindsight[2 * t + 1] > 0.5));
    let fair = right(&|_| 0);
    assert!(
        fair + 0.05 < so_far && so_far + 0.02 < hindsight,
        "{fair} {so_far} {hindsight}"
    );
}

#[test]
fn long_sequences_do_not_run_out_of_numbers() {
    let model = casino(0.05, 0.1, 0.5);
    let (_, seen) = model.run(100_000, &mut Pcg32::new(5));
    let belief = model.believe(&seen).unwrap();
    // The chance itself would be about 10 to the power of −75000.
    assert!(belief.log_chance.is_finite() && belief.log_chance < -150_000.0);
    for row in belief.in_hindsight.as_chunks::<2>().0 {
        assert!((row[0] + row[1] - 1.0).abs() < 1e-9);
    }
}

#[test]
fn wrong_tables_and_empty_sequences() {
    let chain = || MarkovChain::new(2, vec![0.5; 4]).unwrap();
    let new = |start: &[f64], shows: &[f64]| HiddenMarkov::new(start.into(), chain(), shows.into());
    assert_eq!(new(&[1.0], &[0.5; 4]), Err(HiddenError::Start));
    assert_eq!(new(&[0.5, 0.6], &[0.5; 4]), Err(HiddenError::Start));
    assert_eq!(new(&[0.5; 2], &[]), Err(HiddenError::Shape));
    assert_eq!(new(&[0.5; 2], &[0.5; 3]), Err(HiddenError::Shape));
    assert_eq!(
        new(&[0.5; 2], &[0.5, 0.5, f64::NAN, 1.0]),
        Err(HiddenError::Signs(1))
    );

    let model = new(&[0.5; 2], &[1.0, 0.0, 1.0, 0.0]).unwrap();
    assert_eq!(model.best_story(&[]), Some((vec![], 0.0)));
    assert_eq!(model.believe(&[]).unwrap().log_chance, 0.0);
    assert_eq!(model.learn(&[]), Some(model.clone()));
    assert!(model.believe(&[0, 1]).is_none() && model.best_story(&[0, 1]).is_none());
}
